//! What fingers do on the pages: scroll, fling, pinch, tap and hold.

use std::time::{Duration, Instant};

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell, mouse, overlay, renderer};
use iced::touch::{self, Finger};
use iced::{Element, Event, Length, Point, Rectangle, Size, Theme, Vector, window};

const SLOP: f32 = 8.0;
const HOLD: Duration = Duration::from_millis(450);
const DOUBLE_TAP: Duration = Duration::from_millis(300);
const DOUBLE_TAP_REACH: f32 = 30.0;
/// What is left of a fling's speed after a millisecond, as in iOS's own scrolling.
const KEPT_PER_MILLISECOND: f32 = 0.998;
const SLOWEST: f32 = 12.0;
const FASTEST: f32 = 6000.0;
const RECENT: Duration = Duration::from_millis(80);
const MOUSE: Finger = Finger(u64::MAX);

/// Positions are from the corner of the pages' view.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Gesture {
    Scroll(Vector),
    Pinch { factor: f32, around: Point },
    Tap(Point),
    DoubleTap(Point),
    HoldStart(Point),
    HoldMove(Point),
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
enum Doing {
    #[default]
    Nothing,
    Undecided,
    Scrolling,
    Pinching,
    Holding,
}

#[derive(Debug, Default)]
struct State {
    fingers: Vec<(Finger, Point)>,
    doing: Doing,
    start: Option<(Point, Instant)>,
    trail: Vec<(Point, Instant)>,
    fling: Option<(Vector, Instant)>,
    last_tap: Option<(Point, Instant)>,
}

impl State {
    fn pressed(&mut self, id: Finger, at: Point, now: Instant) {
        let flinging = self.fling.take().is_some();
        self.fingers.retain(|(finger, _)| *finger != id);
        self.fingers.push((id, at));
        self.trail.clear();
        if self.fingers.len() > 1 {
            self.doing = Doing::Pinching;
        } else {
            self.doing = if flinging {
                Doing::Scrolling
            } else {
                Doing::Undecided
            };
            self.start = Some((at, now));
            self.trail.push((at, now));
        }
    }

    fn moved(&mut self, id: Finger, at: Point, now: Instant) -> Vec<Gesture> {
        let Some(index) = self.fingers.iter().position(|(finger, _)| *finger == id) else {
            return Vec::new();
        };
        let before = self.fingers[index].1;
        match self.doing {
            Doing::Undecided => {
                let Some((start, _)) = self.start else {
                    return Vec::new();
                };
                if start.distance(at) < SLOP {
                    return Vec::new();
                }
                self.doing = Doing::Scrolling;
                self.fingers[index].1 = at;
                self.trail.push((at, now));
                Vec::new()
            }
            Doing::Scrolling => {
                self.fingers[index].1 = at;
                self.trail.push((at, now));
                self.trail
                    .retain(|(_, when)| now.saturating_duration_since(*when) <= RECENT);
                vec![Gesture::Scroll(before - at)]
            }
            Doing::Pinching if self.fingers.len() > 1 => {
                let (old_middle, old_spread) = self.spread();
                self.fingers[index].1 = at;
                let (middle, spread) = self.spread();
                let mut gestures = vec![Gesture::Scroll(old_middle - middle)];
                if old_spread > 1.0 && spread > 1.0 {
                    gestures.push(Gesture::Pinch {
                        factor: spread / old_spread,
                        around: middle,
                    });
                }
                gestures
            }
            Doing::Holding => {
                self.fingers[index].1 = at;
                vec![Gesture::HoldMove(at)]
            }
            _ => Vec::new(),
        }
    }

    fn lifted(&mut self, id: Finger, at: Point, now: Instant) -> Option<Gesture> {
        let known = self.fingers.len();
        self.fingers.retain(|(finger, _)| *finger != id);
        if self.fingers.len() == known {
            return None;
        }
        if let Some((_, left)) = self.fingers.first() {
            if self.fingers.len() == 1 {
                self.doing = Doing::Scrolling;
                self.trail = vec![(*left, now)];
            }
            return None;
        }
        match std::mem::take(&mut self.doing) {
            Doing::Undecided => {
                let again = self.last_tap.take().is_some_and(|(tapped, when)| {
                    now.saturating_duration_since(when) < DOUBLE_TAP
                        && tapped.distance(at) < DOUBLE_TAP_REACH
                });
                if again {
                    return Some(Gesture::DoubleTap(at));
                }
                self.last_tap = Some((at, now));
                Some(Gesture::Tap(at))
            }
            Doing::Scrolling => {
                self.fling = self.speed(now).map(|speed| (speed, now));
                None
            }
            _ => None,
        }
    }

    fn lost(&mut self) {
        self.fingers.clear();
        self.trail.clear();
        self.doing = Doing::Nothing;
    }

    /// The middle of the first two fingers and how far apart they are.
    fn spread(&self) -> (Point, f32) {
        let (a, b) = (self.fingers[0].1, self.fingers[1].1);
        (
            Point::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0),
            a.distance(b),
        )
    }

    /// Pixels a second to go on scrolling by.
    fn speed(&self, now: Instant) -> Option<Vector> {
        let recent = |when: Instant| now.saturating_duration_since(when) <= RECENT;
        let (first, began) = *self.trail.iter().find(|(_, when)| recent(*when))?;
        let (last, ended) = *self.trail.last()?;
        let seconds = ended.saturating_duration_since(began).as_secs_f32();
        if seconds < 0.004 {
            return None;
        }
        let speed = (first - last) * (1.0 / seconds);
        let speed = Vector::new(
            speed.x.clamp(-FASTEST, FASTEST),
            speed.y.clamp(-FASTEST, FASTEST),
        );
        (speed.x.hypot(speed.y) > SLOWEST * 4.0).then_some(speed)
    }

    fn frame(&mut self, now: Instant) -> Option<Gesture> {
        if self.doing == Doing::Undecided
            && let Some((start, when)) = self.start
            && now.saturating_duration_since(when) >= HOLD
        {
            self.doing = Doing::Holding;
            return Some(Gesture::HoldStart(start));
        }
        let (speed, last) = self.fling?;
        let elapsed = now.saturating_duration_since(last).min(RECENT);
        let slower = speed * KEPT_PER_MILLISECOND.powf(elapsed.as_secs_f32() * 1000.0);
        self.fling = (slower.x.hypot(slower.y) > SLOWEST).then_some((slower, now));
        Some(Gesture::Scroll(speed * elapsed.as_secs_f32()))
    }

    fn hold_due(&self) -> Option<Instant> {
        (self.doing == Doing::Undecided)
            .then_some(self.start)
            .flatten()
            .map(|(_, when)| when + HOLD)
    }
}

pub struct Gestures<'a, Message> {
    content: Element<'a, Message>,
    on_gesture: Box<dyn Fn(Gesture) -> Message + 'a>,
}

impl<'a, Message> Gestures<'a, Message> {
    pub fn new(
        content: impl Into<Element<'a, Message>>,
        on_gesture: impl Fn(Gesture) -> Message + 'a,
    ) -> Self {
        Self {
            content: content.into(),
            on_gesture: Box::new(on_gesture),
        }
    }
}

/// A finger, or the mouse's button as one.
fn finger(event: &Event, cursor: mouse::Cursor) -> Option<touch::Event> {
    match event {
        Event::Touch(touch) => Some(*touch),
        Event::Mouse(mouse) => {
            let position = cursor.land().position()?;
            match mouse {
                mouse::Event::ButtonPressed(mouse::Button::Left) => {
                    Some(touch::Event::FingerPressed {
                        id: MOUSE,
                        position,
                    })
                }
                mouse::Event::CursorMoved { .. } => Some(touch::Event::FingerMoved {
                    id: MOUSE,
                    position,
                }),
                mouse::Event::ButtonReleased(mouse::Button::Left) => {
                    Some(touch::Event::FingerLifted {
                        id: MOUSE,
                        position,
                    })
                }
                _ => None,
            }
        }
        _ => None,
    }
}

impl<Message> Widget<Message, Theme, iced::Renderer> for Gestures<'_, Message> {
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
        let inside = |point: Point| Point::new(point.x - bounds.x, point.y - bounds.y);
        let now = Instant::now();
        if let Some(touch) = finger(event, cursor) {
            let gestures = match touch {
                touch::Event::FingerPressed { id, position } => {
                    if !bounds.contains(position) {
                        return;
                    }
                    state.pressed(id, inside(position), now);
                    Vec::new()
                }
                touch::Event::FingerMoved { id, position } => {
                    state.moved(id, inside(position), now)
                }
                touch::Event::FingerLifted { id, position } => state
                    .lifted(id, inside(position), now)
                    .into_iter()
                    .collect(),
                touch::Event::FingerLost { .. } => {
                    state.lost();
                    Vec::new()
                }
            };
            for gesture in gestures {
                shell.publish((self.on_gesture)(gesture));
            }
            if let Some(due) = state.hold_due() {
                shell.request_redraw_at(window::RedrawRequest::At(due));
            }
            if state.fling.is_some() {
                shell.request_redraw();
            }
            return;
        }
        if let Event::Window(window::Event::RedrawRequested(_)) = event {
            if let Some(gesture) = state.frame(now) {
                shell.publish((self.on_gesture)(gesture));
            }
            if state.fling.is_some() {
                shell.request_redraw();
            } else if let Some(due) = state.hold_due() {
                shell.request_redraw_at(window::RedrawRequest::At(due));
            }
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

impl<'a, Message: 'a> From<Gestures<'a, Message>> for Element<'a, Message> {
    fn from(gestures: Gestures<'a, Message>) -> Self {
        Element::new(gestures)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: Finger = Finger(1);
    const B: Finger = Finger(2);

    fn after(start: Instant, milliseconds: u64) -> Instant {
        start + Duration::from_millis(milliseconds)
    }

    #[test]
    fn a_quick_touch_is_a_tap_and_two_are_a_double_tap() {
        let start = Instant::now();
        let mut state = State::default();
        let at = Point::new(50.0, 60.0);
        state.pressed(A, at, start);
        assert_eq!(
            state.lifted(A, at, after(start, 40)),
            Some(Gesture::Tap(at))
        );
        state.pressed(A, at, after(start, 120));
        assert_eq!(
            state.lifted(A, at, after(start, 160)),
            Some(Gesture::DoubleTap(at))
        );
    }

    #[test]
    fn a_drag_scrolls_against_the_finger_and_flings_on() {
        let start = Instant::now();
        let mut state = State::default();
        state.pressed(A, Point::new(0.0, 300.0), start);
        let mut scrolled = 0.0;
        for step in 1..=10 {
            let at = Point::new(0.0, 300.0 - 20.0 * step as f32);
            for gesture in state.moved(A, at, after(start, 10 * step)) {
                let Gesture::Scroll(by) = gesture else {
                    panic!("{gesture:?}");
                };
                scrolled += by.y;
            }
        }
        assert_eq!(scrolled, 180.0);
        assert_eq!(
            state.lifted(A, Point::new(0.0, 100.0), after(start, 101)),
            None
        );
        let mut now = after(start, 101);
        let mut flung = 0.0;
        while state.fling.is_some() {
            now += Duration::from_millis(8);
            if let Some(Gesture::Scroll(by)) = state.frame(now) {
                flung += by.y;
            }
        }
        assert!((900.0..1100.0).contains(&flung), "{flung}");
    }

    #[test]
    fn resting_before_lifting_does_not_fling() {
        let start = Instant::now();
        let mut state = State::default();
        state.pressed(A, Point::ORIGIN, start);
        state.moved(A, Point::new(0.0, 50.0), after(start, 20));
        state.moved(A, Point::new(0.0, 90.0), after(start, 40));
        state.lifted(A, Point::new(0.0, 90.0), after(start, 400));
        assert!(state.fling.is_none());
    }

    #[test]
    fn two_fingers_zoom_around_their_middle() {
        let start = Instant::now();
        let mut state = State::default();
        state.pressed(A, Point::new(100.0, 100.0), start);
        state.pressed(B, Point::new(200.0, 100.0), start);
        let gestures = state.moved(B, Point::new(300.0, 100.0), after(start, 10));
        assert_eq!(
            gestures[1],
            Gesture::Pinch {
                factor: 2.0,
                around: Point::new(200.0, 100.0)
            }
        );
        state.lifted(B, Point::new(300.0, 100.0), after(start, 20));
        assert_eq!(
            state.lifted(A, Point::new(100.0, 100.0), after(start, 30)),
            None
        );
    }

    #[test]
    fn a_still_finger_holds() {
        let start = Instant::now();
        let mut state = State::default();
        let at = Point::new(10.0, 10.0);
        state.pressed(A, at, start);
        assert_eq!(state.frame(after(start, 100)), None);
        assert_eq!(state.frame(after(start, 460)), Some(Gesture::HoldStart(at)));
        let to = Point::new(40.0, 10.0);
        assert_eq!(
            state.moved(A, to, after(start, 500)),
            vec![Gesture::HoldMove(to)]
        );
        assert_eq!(state.lifted(A, to, after(start, 520)), None);
    }
}
