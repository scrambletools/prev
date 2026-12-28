//! Shows one tab's content in a place that shows others at other times.
//! What a tab's widgets remember, such as how far they are scrolled and
//! where the caret is, stays while the tab is hidden, and goes with it to
//! another window.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell, overlay};
use iced::keyboard::{self, Modifiers};
use iced::mouse::{self, Cursor};
use iced::{Element, Event, Length, Rectangle, Size, Theme, Vector};

use super::TabId;

thread_local! {
    /// The widgets' state of each tab open, while the tab does not show.
    static HIDDEN: RefCell<BTreeMap<TabId, Option<Tree>>> = const { RefCell::new(BTreeMap::new()) };
    /// The modifier keys held, as the tabs that showed last heard.
    static HELD: Cell<Modifiers> = const { Cell::new(Modifiers::empty()) };
}

/// Keeps the state of `tab`'s widgets from now on, until it is closed.
pub(super) fn opened(tab: TabId) {
    HIDDEN.with_borrow_mut(|hidden| hidden.insert(tab, None));
}

/// Lets go of the state of `tab`'s widgets.
pub(super) fn closed(tab: TabId) {
    let gone = HIDDEN.with_borrow_mut(|hidden| hidden.remove(&tab));
    drop(gone);
}

fn hide(tab: TabId, state: Tree) {
    // Windows are taken down as prev quits, when nothing is kept any more.
    let _ = HIDDEN.try_with(|hidden| {
        if let Some(kept) = hidden.borrow_mut().get_mut(&tab) {
            *kept = Some(state);
        }
    });
}

fn show(tab: TabId) -> Option<Tree> {
    HIDDEN.with_borrow_mut(|hidden| hidden.get_mut(&tab).and_then(Option::take))
}

/// Whether `event` is Tab with Ctrl held.
fn switches(event: &Event) -> bool {
    matches!(
        event,
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: keyboard::Key::Named(keyboard::key::Named::Tab),
            modifiers,
            ..
        }) if modifiers.control()
    )
}

struct Keep<'a, Message> {
    tab: TabId,
    content: Element<'a, Message>,
}

/// `content`, which `tab` shows.
pub(super) fn keep<'a, Message: 'a>(
    tab: TabId,
    content: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    Element::new(Keep {
        tab,
        content: content.into(),
    })
}

struct State {
    tab: TabId,
    /// The content's own; always there but while the tabs change.
    content: Option<Tree>,
    /// The tab has just come back, and has not heard which keys are held.
    back: bool,
}

impl State {
    fn new<Message>(tab: TabId, content: &Element<'_, Message>) -> Self {
        let kept = show(tab);
        let back = kept.is_some();
        let tree = match kept {
            Some(mut tree) => {
                tree.diff(content);
                tree
            }
            None => Tree::new(content),
        };
        Self {
            tab,
            content: Some(tree),
            back,
        }
    }

    fn content(&mut self) -> &mut Tree {
        self.content.get_or_insert_with(Tree::empty)
    }
}

impl Drop for State {
    fn drop(&mut self) {
        if let Some(content) = self.content.take() {
            hide(self.tab, content);
        }
    }
}

impl<Message> Widget<Message, Theme, iced::Renderer> for Keep<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::new(self.tab, &self.content))
    }

    fn diff(&self, tree: &mut Tree) {
        let state = tree.state.downcast_mut::<State>();
        if state.tab == self.tab {
            state.content().diff(&self.content);
        } else {
            *state = State::new(self.tab, &self.content);
        }
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let state = tree.state.downcast_mut::<State>();
        self.content
            .as_widget_mut()
            .layout(state.content(), renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        let state = tree.state.downcast_mut::<State>();
        self.content
            .as_widget_mut()
            .operate(state.content(), layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        if let Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers)) = event {
            HELD.set(*modifiers);
        }
        let state = tree.state.downcast_mut::<State>();
        // Keys pressed or let go while the tab was hidden, such as the Ctrl
        // of Ctrl+Tab, went to another.
        if std::mem::take(&mut state.back) {
            let held = Event::Keyboard(keyboard::Event::ModifiersChanged(HELD.get()));
            self.content.as_widget_mut().update(
                state.content(),
                &held,
                layout,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
        }
        // An editor would indent with Ctrl+Tab, which goes between tabs.
        if switches(event) {
            return;
        }
        self.content.as_widget_mut().update(
            state.content(),
            event,
            layout,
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
        cursor: Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        let state = tree.state.downcast_ref::<State>();
        state
            .content
            .as_ref()
            .map_or_else(Default::default, |tree| {
                self.content
                    .as_widget()
                    .mouse_interaction(tree, layout, cursor, viewport, renderer)
            })
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: Cursor,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<State>();
        if let Some(tree) = &state.content {
            self.content
                .as_widget()
                .draw(tree, renderer, theme, style, layout, cursor, viewport);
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
        let state = tree.state.downcast_mut::<State>();
        self.content.as_widget_mut().overlay(
            state.content(),
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A widget that remembers a number.
    struct Number(u32);

    impl Widget<(), Theme, iced::Renderer> for Number {
        fn tag(&self) -> tree::Tag {
            tree::Tag::of::<u32>()
        }

        fn state(&self) -> tree::State {
            tree::State::new(self.0)
        }

        fn size(&self) -> Size<Length> {
            Size::new(Length::Shrink, Length::Shrink)
        }

        fn layout(
            &mut self,
            _tree: &mut Tree,
            _renderer: &iced::Renderer,
            _limits: &layout::Limits,
        ) -> layout::Node {
            layout::Node::new(Size::ZERO)
        }

        fn draw(
            &self,
            _tree: &Tree,
            _renderer: &mut iced::Renderer,
            _theme: &Theme,
            _style: &renderer::Style,
            _layout: Layout<'_>,
            _cursor: Cursor,
            _viewport: &Rectangle,
        ) {
        }
    }

    fn showing(tab: TabId, number: u32) -> Element<'static, ()> {
        keep(tab, Element::new(Number(number)))
    }

    fn number(tree: &mut Tree) -> &mut u32 {
        tree.state
            .downcast_mut::<State>()
            .content()
            .state
            .downcast_mut::<u32>()
    }

    #[test]
    fn a_hidden_tab_keeps_its_widgets_state() {
        let (first, second) = (TabId::new(), TabId::new());
        opened(first);
        opened(second);
        let mut window = Tree::new(showing(first, 1));
        *number(&mut window) = 10;
        window.diff(showing(second, 2));
        assert_eq!(*number(&mut window), 2, "the second tab starts anew");
        window.diff(showing(first, 1));
        assert_eq!(*number(&mut window), 10);
        window.diff(showing(first, 1));
        assert_eq!(*number(&mut window), 10, "while it goes on showing");
        // Its window closes, and another shows it.
        drop(window);
        let mut other = Tree::new(showing(first, 1));
        assert_eq!(*number(&mut other), 10);
        closed(first);
        drop(other);
        assert_eq!(
            *number(&mut Tree::new(showing(first, 1))),
            1,
            "a closed tab leaves nothing behind"
        );
    }
}
