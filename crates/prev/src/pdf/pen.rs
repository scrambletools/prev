//! One finger that works on the page with a tool, while two still scroll and pinch what is below.

use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer};
use iced::touch::{self, Finger};
use iced::{Element, Event, Length, Point, Rectangle, Size, Theme, Vector};

/// How far a finger moves before it draws, which leaves time for a second one to land.
const SLOP: f32 = 4.0;
const MOUSE: Finger = Finger(u64::MAX);

/// Positions are from the corner of the view.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Stroke {
    /// A finger that went nowhere.
    Tap(Point),
    Down(Point),
    Move(Point),
    Up(Point),
    /// A second finger came, and both scroll.
    Lost,
}

#[derive(Debug, Clone, Copy)]
struct Held {
    finger: Finger,
    start: Point,
    last: Point,
    drawing: bool,
}

#[derive(Debug, Default)]
struct State {
    held: Option<Held>,
    below: Vec<Finger>,
}

pub struct Pen<'a, Message> {
    content: Element<'a, Message>,
    takes: Box<dyn Fn(Point) -> bool + 'a>,
    on_stroke: Box<dyn Fn(Stroke) -> Message + 'a>,
}

impl<'a, Message> Pen<'a, Message> {
    /// `takes` says whether a finger landing at a point works there rather than scrolls.
    pub fn new(
        content: impl Into<Element<'a, Message>>,
        takes: impl Fn(Point) -> bool + 'a,
        on_stroke: impl Fn(Stroke) -> Message + 'a,
    ) -> Self {
        Self {
            content: content.into(),
            takes: Box::new(takes),
            on_stroke: Box::new(on_stroke),
        }
    }
}

enum Doing {
    Pressed,
    Moved,
    Lifted,
    Lost,
}

fn finger(event: &Event) -> Option<(Finger, Doing)> {
    Some(match event {
        Event::Touch(touch) => match touch {
            touch::Event::FingerPressed { id, .. } => (*id, Doing::Pressed),
            touch::Event::FingerMoved { id, .. } => (*id, Doing::Moved),
            touch::Event::FingerLifted { id, .. } => (*id, Doing::Lifted),
            touch::Event::FingerLost { id, .. } => (*id, Doing::Lost),
        },
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => (MOUSE, Doing::Pressed),
        Event::Mouse(mouse::Event::CursorMoved { .. }) => (MOUSE, Doing::Moved),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => (MOUSE, Doing::Lifted),
        _ => return None,
    })
}

fn pressed(finger: Finger, position: Point) -> Event {
    if finger == MOUSE {
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
    } else {
        Event::Touch(touch::Event::FingerPressed {
            id: finger,
            position,
        })
    }
}

impl State {
    /// What a finger does here, and whether it stops here.
    fn act(
        &mut self,
        finger: Finger,
        doing: Doing,
        at: Point,
        takes: impl FnOnce(Point) -> bool,
    ) -> (Vec<Stroke>, bool) {
        let own = self.held.filter(|held| held.finger == finger);
        match (doing, own) {
            (Doing::Pressed, _) => {
                if self.held.is_none() && self.below.is_empty() && takes(at) {
                    self.held = Some(Held {
                        finger,
                        start: at,
                        last: at,
                        drawing: false,
                    });
                    return (Vec::new(), true);
                }
                self.below.push(finger);
                (Vec::new(), false)
            }
            (Doing::Moved, Some(mut held)) => {
                let mut strokes = Vec::new();
                held.last = at;
                if !held.drawing && held.start.distance(at) >= SLOP {
                    held.drawing = true;
                    strokes.push(Stroke::Down(held.start));
                }
                if held.drawing {
                    strokes.push(Stroke::Move(at));
                }
                self.held = Some(held);
                (strokes, true)
            }
            (Doing::Lifted, Some(held)) => {
                self.held = None;
                let stroke = if held.drawing {
                    Stroke::Up(at)
                } else {
                    Stroke::Tap(held.start)
                };
                (vec![stroke], true)
            }
            (Doing::Lost, Some(held)) => {
                self.held = None;
                (
                    held.drawing.then_some(Stroke::Lost).into_iter().collect(),
                    true,
                )
            }
            (Doing::Lifted | Doing::Lost, None) => {
                self.below.retain(|below| *below != finger);
                (Vec::new(), false)
            }
            (Doing::Moved, None) => (Vec::new(), false),
        }
    }
}

impl<Message> Widget<Message, Theme, iced::Renderer> for Pen<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        let bounds = layout.bounds();
        let inner = &mut tree.children[0];
        let content = self.content.as_widget_mut();
        if let Some((finger, doing)) = finger(event) {
            let over = cursor.is_over(bounds);
            let at = cursor.land().position();
            if matches!(doing, Doing::Pressed) && over {
                // Both fingers go below, the first as if it only landed now.
                if let Some(held) = state.held.take() {
                    if held.drawing {
                        shell.publish((self.on_stroke)(Stroke::Lost));
                    }
                    let position = held.last + Vector::new(bounds.x, bounds.y);
                    state.below.push(held.finger);
                    let mut messages = Vec::new();
                    let mut own = Shell::new(&mut messages);
                    content.update(
                        inner,
                        &pressed(held.finger, position),
                        layout,
                        mouse::Cursor::Available(position),
                        renderer,
                        clipboard,
                        &mut own,
                        viewport,
                    );
                    shell.merge(own, |message| message);
                }
            }
            if over || !matches!(doing, Doing::Pressed) {
                let fallback = state.held.map(|held| held.last).unwrap_or_default();
                let at = at.map_or(fallback, |at| at - Vector::new(bounds.x, bounds.y));
                let (strokes, stops) = state.act(finger, doing, at, &self.takes);
                for stroke in strokes {
                    shell.publish((self.on_stroke)(stroke));
                }
                if stops {
                    shell.capture_event();
                    shell.request_redraw();
                    return;
                }
            }
        }
        content.update(
            inner, event, layout, cursor, renderer, clipboard, shell, viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, iced::Renderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a, Message: 'a> From<Pen<'a, Message>> for Element<'a, Message> {
    fn from(pen: Pen<'a, Message>) -> Self {
        Element::new(pen)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: Finger = Finger(1);

    #[test]
    fn a_tap_and_a_line_each_begin_where_the_finger_landed() {
        let (from, to) = (Point::new(10.0, 10.0), Point::new(40.0, 10.0));
        let mut state = State::default();
        assert!(state.act(A, Doing::Pressed, from, |_| true).1);
        let tap = state
            .act(A, Doing::Lifted, Point::new(11.0, 10.0), |_| true)
            .0;
        assert_eq!(tap, [Stroke::Tap(from)]);

        state.act(A, Doing::Pressed, from, |_| true);
        let line = state.act(A, Doing::Moved, to, |_| true).0;
        assert_eq!(line, [Stroke::Down(from), Stroke::Move(to)]);
        assert_eq!(
            state.act(A, Doing::Lifted, to, |_| true).0,
            [Stroke::Up(to)]
        );
    }

    #[test]
    fn a_finger_that_is_not_taken_goes_below() {
        let mut state = State::default();
        let at = Point::ORIGIN;
        assert!(!state.act(A, Doing::Pressed, at, |_| false).1);
        assert!(!state.act(Finger(2), Doing::Pressed, at, |_| true).1);
        assert!(!state.act(A, Doing::Moved, at, |_| true).1);
        state.act(A, Doing::Lifted, at, |_| true);
        state.act(Finger(2), Doing::Lifted, at, |_| true);
        assert!(state.act(A, Doing::Pressed, at, |_| true).1);
    }
}
