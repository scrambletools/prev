//! A page that fingers edit: where they are in its paragraphs, and the knobs at a selection's ends.

use iced::advanced::layout::{self, Layout};
use iced::advanced::mouse;
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::{Operation, Tree, Widget, operation, tree};
use iced::advanced::{Clipboard, Shell};
use iced::{Color, Element, Event, Length, Point, Rectangle, Size, Theme, Vector, touch, window};

use super::leaf::{Find, Places, Spot};

const KNOB: f32 = 7.0;
const STEM: f32 = 2.0;
/// How near a knob a finger takes it.
const REACH: f32 = 22.0;

/// A paragraph's place and a byte of its text.
pub type End = (usize, usize);

#[derive(Debug, Clone, PartialEq)]
pub enum Touched {
    /// A finger went down here, in the window.
    Down(Point),
    /// It took the selection's first knob, or its last.
    Grabbed {
        first: bool,
    },
    Dragged(Spot),
    /// It left, after a drag or a hold, with the selection's first line here.
    Released(Option<Point>),
}

pub struct Ends<'a, Message> {
    content: Element<'a, Message>,
    selection: Option<[End; 2]>,
    holding: bool,
    color: Color,
    on_touch: Box<dyn Fn(Touched) -> Message + 'a>,
}

#[derive(Default)]
struct State {
    /// The lines the selection starts and ends at, in the window.
    lines: Option<[Rectangle; 2]>,
    /// The way from the finger to the middle of the line whose knob it has.
    grabbed: Option<Vector>,
}

fn knobs([first, last]: [Rectangle; 2]) -> [Point; 2] {
    [
        Point::new(first.x, first.y - KNOB + STEM),
        Point::new(last.x, last.y + last.height + KNOB - STEM),
    ]
}

/// The knob a finger at `at` takes.
fn taken(lines: [Rectangle; 2], at: Point) -> Option<usize> {
    let away = knobs(lines).map(|knob| knob.distance(at));
    let nearest = usize::from(away[1] <= away[0]);
    (away[nearest] <= REACH).then_some(nearest)
}

impl<'a, Message> Ends<'a, Message> {
    pub fn new(
        content: impl Into<Element<'a, Message>>,
        color: Color,
        on_touch: impl Fn(Touched) -> Message + 'a,
    ) -> Self {
        Self {
            content: content.into(),
            selection: None,
            holding: false,
            color,
            on_touch: Box::new(on_touch),
        }
    }

    pub fn selection(mut self, selection: Option<[End; 2]>) -> Self {
        self.selection = selection;
        self
    }

    /// A resting finger selects, until it leaves.
    pub fn holding(mut self, holding: bool) -> Self {
        self.holding = holding;
        self
    }

    fn places(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
    ) -> Option<[Rectangle; 2]> {
        let mut places = Places::new(self.selection?);
        self.content.as_widget_mut().operate(
            &mut tree.children[0],
            layout,
            renderer,
            &mut operation::black_box(&mut places),
        );
        places.found()
    }
}

enum Finger {
    Down,
    Moved,
    Left,
}

fn finger(event: &Event) -> Option<Finger> {
    use mouse::Button::Left;
    Some(match event {
        Event::Touch(touch::Event::FingerPressed { .. })
        | Event::Mouse(mouse::Event::ButtonPressed(Left)) => Finger::Down,
        Event::Touch(touch::Event::FingerMoved { .. })
        | Event::Mouse(mouse::Event::CursorMoved { .. }) => Finger::Moved,
        Event::Touch(touch::Event::FingerLifted { .. } | touch::Event::FingerLost { .. })
        | Event::Mouse(mouse::Event::ButtonReleased(Left)) => Finger::Left,
        _ => return None,
    })
}

impl<Message> Widget<Message, Theme, iced::Renderer> for Ends<'_, Message> {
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
        let bounds = layout.bounds();
        let at = cursor.land().position();
        let finger = finger(event);
        let state = tree.state.downcast_mut::<State>();
        match (&finger, at) {
            (Some(Finger::Down), Some(at)) if bounds.contains(at) => {
                if let Some(lines) = state.lines
                    && let Some(end) = taken(lines, at)
                {
                    state.grabbed = Some(lines[end].center() - at);
                    shell.publish((self.on_touch)(Touched::Grabbed { first: end == 0 }));
                    shell.capture_event();
                    return;
                }
                shell.publish((self.on_touch)(Touched::Down(at)));
            }
            (Some(Finger::Moved), Some(at)) => {
                if let Some(to_line) = state.grabbed {
                    let mut find = Find::near(at + to_line);
                    self.content.as_widget_mut().operate(
                        &mut tree.children[0],
                        layout,
                        renderer,
                        &mut operation::black_box(&mut find),
                    );
                    if let Some(spot) = find.found() {
                        shell.publish((self.on_touch)(Touched::Dragged(spot)));
                    }
                    shell.capture_event();
                    return;
                }
            }
            (Some(Finger::Left), _) => {
                let first_line = state.lines.map(|[first, _]| Point::new(first.x, first.y));
                if state.grabbed.take().is_some() {
                    shell.publish((self.on_touch)(Touched::Released(first_line)));
                    shell.capture_event();
                    return;
                }
                if self.holding {
                    shell.publish((self.on_touch)(Touched::Released(first_line)));
                }
            }
            _ => {}
        }
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
        if let Event::Window(window::Event::RedrawRequested(_)) = event {
            let lines = self.places(tree, layout, renderer);
            tree.state.downcast_mut::<State>().lines = lines;
        }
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
        use iced::advanced::Renderer as _;
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
        let Some(lines) = tree.state.downcast_ref::<State>().lines else {
            return;
        };
        renderer.with_layer(layout.bounds(), |renderer| {
            for (line, knob) in lines.into_iter().zip(knobs(lines)) {
                let stem = Rectangle {
                    x: line.x - STEM / 2.0,
                    width: STEM,
                    ..line
                };
                let knob = Rectangle::new(
                    knob - Vector::new(KNOB, KNOB),
                    Size::new(2.0 * KNOB, 2.0 * KNOB),
                );
                for (bounds, radius) in [(stem, 0.0), (knob, KNOB)] {
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds,
                            border: iced::border::rounded(radius),
                            ..renderer::Quad::default()
                        },
                        self.color,
                    );
                }
            }
        });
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

impl<'a, Message: 'a> From<Ends<'a, Message>> for Element<'a, Message> {
    fn from(ends: Ends<'a, Message>) -> Self {
        Element::new(ends)
    }
}
