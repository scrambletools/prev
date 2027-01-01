//! Selecting text with the mouse in an editor hardly larger than its text.
//!
//! iced's text editor follows a drag only while the pointer is inside it,
//! and a press must land inside it too. Around a single line that leaves
//! little room: a drag that strays below the line stops selecting, and one
//! begun just before the first letter goes to the page, which ends the
//! editing. Here a press close to the editor counts as one at its edge,
//! and a drag goes on wherever the pointer is.

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell, mouse, overlay, renderer};
use iced::{Element, Event, Length, Point, Rectangle, Size, Theme, Vector};

/// How far outside the editor a press still reaches it.
const REACH: f32 = 8.0;

const TALLEST: f32 = 1_000_000.0;

pub struct DragSelect<'a, Message> {
    editor: Element<'a, Message>,
    width: Option<f32>,
}

impl<Message> DragSelect<'_, Message> {
    /// Exactly this wide, however little room there is, and as tall as it needs.
    pub fn exactly(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }
}

/// `editor`, with room around it to select its text from.
pub fn drag_select<'a, Message>(
    editor: impl Into<Element<'a, Message>>,
) -> DragSelect<'a, Message> {
    DragSelect {
        editor: editor.into(),
        width: None,
    }
}

#[derive(Default)]
struct State {
    /// The mouse button went down on the editor and is still held.
    pressed: bool,
}

/// The point of `bounds` nearest to `point`, inside it.
fn nearest(bounds: Rectangle, point: Point) -> Point {
    let within = |at: f32, start: f32, length: f32| {
        // The far edge itself is outside.
        at.min(start + length - 1.0).max(start)
    };
    Point::new(
        within(point.x, bounds.x, bounds.width),
        within(point.y, bounds.y, bounds.height),
    )
}

/// `cursor` as the editor is to see it.
fn drawn_in(cursor: mouse::Cursor, bounds: Rectangle, pressed: bool) -> mouse::Cursor {
    match cursor.position() {
        Some(at) if pressed || bounds.expand(REACH).contains(at) => {
            mouse::Cursor::Available(nearest(bounds, at))
        }
        _ => cursor,
    }
}

impl<Message> Widget<Message, Theme, iced::Renderer> for DragSelect<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.editor)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&[&self.editor]);
    }

    fn size(&self) -> Size<Length> {
        self.editor.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let exact = self
            .width
            .map(|width| layout::Limits::new(Size::new(width, 0.0), Size::new(width, TALLEST)));
        let editor = self.editor.as_widget_mut().layout(
            &mut tree.children[0],
            renderer,
            exact.as_ref().unwrap_or(limits),
        );
        layout::Node::with_children(editor.size(), vec![editor])
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        if let Some(editor) = layout.children().next() {
            self.editor
                .as_widget_mut()
                .operate(&mut tree.children[0], editor, renderer, operation);
        }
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
        let Some(editor) = layout.children().next() else {
            return;
        };
        let state = tree.state.downcast_mut::<State>();
        let bounds = editor.bounds();
        let cursor = match event {
            // One that something beside the editor took is not for it.
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
                if !shell.is_event_captured() =>
            {
                let cursor = drawn_in(cursor, bounds, false);
                state.pressed = cursor.is_over(bounds);
                cursor
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) if state.pressed => {
                drawn_in(cursor, bounds, true)
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                state.pressed = false;
                cursor
            }
            _ => cursor,
        };
        self.editor.as_widget_mut().update(
            &mut tree.children[0],
            event,
            editor,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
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
        let Some(editor) = layout.children().next() else {
            return mouse::Interaction::default();
        };
        let pressed = tree.state.downcast_ref::<State>().pressed;
        self.editor.as_widget().mouse_interaction(
            &tree.children[0],
            editor,
            drawn_in(cursor, editor.bounds(), pressed),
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
        if let Some(editor) = layout.children().next() {
            self.editor.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                editor,
                cursor,
                viewport,
            );
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, iced::Renderer>> {
        self.editor.as_widget_mut().overlay(
            &mut tree.children[0],
            layout.children().next()?,
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a, Message: 'a> From<DragSelect<'a, Message>> for Element<'a, Message> {
    fn from(select: DragSelect<'a, Message>) -> Self {
        Element::new(select)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINE: Rectangle = Rectangle {
        x: 100.0,
        y: 50.0,
        width: 200.0,
        height: 24.0,
    };

    fn seen(x: f32, y: f32, pressed: bool) -> mouse::Cursor {
        drawn_in(mouse::Cursor::Available(Point::new(x, y)), LINE, pressed)
    }

    #[test]
    fn a_press_beside_the_text_reaches_it() {
        assert!(seen(95.0, 60.0, false).is_over(LINE));
        assert!(seen(150.0, 80.0, false).is_over(LINE));
        // Further off, it is for the page.
        assert!(!seen(80.0, 60.0, false).is_over(LINE));
    }

    #[test]
    fn a_drag_goes_on_outside_the_editor() {
        // Below the line, it follows along the line.
        assert_eq!(
            seen(180.0, 400.0, true).position(),
            Some(Point::new(180.0, 73.0))
        );
        // Past its ends, it reaches the first and last letters.
        assert_eq!(
            seen(-20.0, 60.0, true).position(),
            Some(Point::new(100.0, 60.0))
        );
        assert!(seen(900.0, 60.0, true).is_over(LINE));
    }
}
