//! The tabs along the top of a window that has more than one: a press
//! shows a tab, a drag moves it along or, let go away from the strip,
//! gives it a window of its own, and the middle button closes it.

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Quad};
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell, overlay};
use iced::mouse::{self, Cursor};
use iced::widget::{container, space, text};
use iced::{
    Background, Center, Color, Element, Event, Fill, Length, Point, Rectangle, Size, Theme, Vector,
    border,
};
use prev::ui::{self, Icon, Type, component, icon, shape, style};

use super::TabId;

/// The strip's height, its line below included.
pub(super) const HEIGHT: f32 = 44.0;
pub(super) const TAB_HEIGHT: f32 = 36.0;
const TAB_WIDEST: f32 = 240.0;
/// Under this width a tab that is not in front shows its icon alone.
const TAB_NAMED: f32 = 72.0;
const GAP: f32 = 4.0;
const PADDING: f32 = 10.0;
const ICON: f32 = 18.0;
const CLOSE: f32 = 24.0;
/// How far a press moves before it drags the tab.
const DRAG_START: f32 = 6.0;
/// How far from the strip a tab let go gets a window of its own.
const TEAR_OFF: f32 = 48.0;

/// What the strip shows of a tab.
pub(super) struct Entry {
    pub(super) tab: TabId,
    pub(super) glyph: Icon,
    pub(super) name: String,
    /// Shown while the pointer rests on it.
    pub(super) about: String,
}

/// What the user does with the tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Gesture {
    Show(TabId),
    Close(TabId),
    /// Moves the tab to this place among the tabs.
    Move(TabId, usize),
    /// Gives the tab a window of its own.
    TearOff(TabId),
}

/// How wide each of `count` tabs is in a strip with `room` for them.
fn tab_width(room: f32, count: usize) -> f32 {
    let count = count.max(1) as f32;
    ((room - GAP * (count - 1.0)) / count).clamp(1.0, TAB_WIDEST)
}

/// The place among `count` tabs `width` wide that `x` in the strip is over.
fn place_at(x: f32, width: f32, count: usize) -> usize {
    ((x / (width + GAP)).max(0.0) as usize).min(count.saturating_sub(1))
}

/// Whether a tab let go at `position` leaves a strip at `bounds`.
fn torn_off(bounds: Rectangle, position: Point) -> bool {
    position.y < bounds.y - TEAR_OFF || position.y > bounds.y + bounds.height + TEAR_OFF
}

/// The tabs `entries`, with `front` in front, and `beside` next to it in a
/// split window, in a strip with `room` for them.
pub(super) fn strip<'a, Message: Clone + 'a>(
    entries: Vec<Entry>,
    front: TabId,
    beside: Option<TabId>,
    room: f32,
    on_event: impl Fn(Gesture) -> Message + 'a,
) -> Element<'a, Message> {
    let width = tab_width(room, entries.len());
    let tabs = entries.iter().map(|entry| entry.tab).collect();
    let cells = entries
        .into_iter()
        .map(|entry| {
            let in_front = entry.tab == front;
            cell(entry, in_front, width, &on_event)
        })
        .collect();
    Element::new(Strip {
        tabs,
        cells,
        front,
        beside,
        width,
        on_event: Box::new(on_event),
    })
}

fn cell<'a, Message: Clone + 'a>(
    entry: Entry,
    in_front: bool,
    width: f32,
    on_event: &impl Fn(Gesture) -> Message,
) -> Element<'a, Message> {
    let named = width >= TAB_NAMED;
    let glyph: Element<'a, Message> = if in_front {
        icon::filled(entry.glyph, ICON).into()
    } else {
        icon::icon(entry.glyph, ICON)
            .style(style::on_surface_variant)
            .into()
    };
    let content: Element<'a, Message> = if named {
        let room = (width - PADDING - ICON - 8.0 - CLOSE - 6.0).max(0.0);
        let name = ui::styled(shortened(&entry.name, room), Type::LabelLarge)
            .wrapping(text::Wrapping::None);
        let name = if in_front {
            name
        } else {
            name.style(style::on_surface_variant)
        };
        let close = ui::icon_button(Icon::Close)
            .size(ui::button::Size::ExtraSmall)
            .width(CLOSE)
            .height(CLOSE)
            .on_press(on_event(Gesture::Close(entry.tab)));
        iced::widget::row![
            glyph,
            space().width(8),
            container(name).width(Fill).clip(true),
            close,
        ]
        .align_y(Center)
        .padding(iced::Padding {
            top: 0.0,
            right: 6.0,
            bottom: 0.0,
            left: PADDING,
        })
        .height(TAB_HEIGHT)
        .width(width)
        .into()
    } else {
        container(glyph)
            .center_x(width)
            .center_y(TAB_HEIGHT)
            .clip(true)
            .into()
    };
    component::tip(content, entry.about)
}

/// `name` cut short to fit `room` pixels, its ending kept: the names of
/// documents that go together often differ there.
fn shortened(name: &str, room: f32) -> String {
    let width = |text: &str| ui::font::measure(text, Type::LabelLarge);
    if width(name) <= room {
        return name.to_owned();
    }
    let letters: Vec<char> = name.chars().collect();
    let cut = |kept: usize| {
        let end = kept / 3;
        let start: String = letters[..kept - end].iter().collect();
        let end: String = letters[letters.len() - end..].iter().collect();
        format!("{}…{}", start.trim_end(), end.trim_start())
    };
    // The most letters that fit, found by halving.
    let (mut low, mut high) = (0, letters.len().saturating_sub(1));
    while low < high {
        let middle = (low + high).div_ceil(2);
        if width(&cut(middle)) <= room {
            low = middle;
        } else {
            high = middle - 1;
        }
    }
    cut(low)
}

struct Strip<'a, Message> {
    tabs: Vec<TabId>,
    cells: Vec<Element<'a, Message>>,
    front: TabId,
    beside: Option<TabId>,
    width: f32,
    on_event: Box<dyn Fn(Gesture) -> Message + 'a>,
}

#[derive(Default)]
struct State {
    /// The tab pressed, and where the press was.
    pressed: Option<(TabId, Point)>,
    dragging: bool,
    hovered: Option<TabId>,
    /// Where the pointer last was: past the window's edge no cursor comes.
    pointer: Point,
}

impl<Message> Strip<'_, Message> {
    fn tab_at(&self, layout: Layout<'_>, cursor: Cursor) -> Option<TabId> {
        layout
            .children()
            .zip(&self.tabs)
            .find(|(cell, _)| cursor.is_over(cell.bounds()))
            .map(|(_, tab)| *tab)
    }
}

impl<Message> Widget<Message, Theme, iced::Renderer> for Strip<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn children(&self) -> Vec<Tree> {
        self.cells.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.cells);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fixed(TAB_HEIGHT))
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let size = Size::new(limits.max().width, TAB_HEIGHT);
        let room = layout::Limits::new(Size::ZERO, Size::new(self.width, TAB_HEIGHT));
        let cells = self
            .cells
            .iter_mut()
            .zip(&mut tree.children)
            .enumerate()
            .map(|(index, (cell, tree))| {
                cell.as_widget_mut()
                    .layout(tree, renderer, &room)
                    .move_to(Point::new(index as f32 * (self.width + GAP), 0.0))
            })
            .collect();
        layout::Node::with_children(size, cells)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.traverse(&mut |operation| {
            for ((cell, tree), layout) in self
                .cells
                .iter_mut()
                .zip(&mut tree.children)
                .zip(layout.children())
            {
                cell.as_widget_mut()
                    .operate(tree, layout, renderer, operation);
            }
        });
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
        for ((cell, tree), layout) in self
            .cells
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
        {
            cell.as_widget_mut().update(
                tree, event, layout, cursor, renderer, clipboard, shell, viewport,
            );
        }
        let state = tree.state.downcast_mut::<State>();
        let hovered = self.tab_at(layout, cursor);
        if hovered != state.hovered {
            state.hovered = hovered;
            shell.request_redraw();
        }
        // A tab's close button took the press.
        if shell.is_event_captured() {
            return;
        }
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let (Some(tab), Some(position)) = (hovered, cursor.position()) {
                    state.pressed = Some((tab, position));
                    state.pointer = position;
                    state.dragging = false;
                    if tab != self.front {
                        shell.publish((self.on_event)(Gesture::Show(tab)));
                    }
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Middle)) => {
                if let Some(tab) = hovered {
                    shell.publish((self.on_event)(Gesture::Close(tab)));
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                let Some((tab, from)) = state.pressed else {
                    return;
                };
                state.pointer = *position;
                state.dragging |= (position.x - from.x).hypot(position.y - from.y) >= DRAG_START;
                let bounds = layout.bounds();
                if state.dragging && !torn_off(bounds, *position) {
                    let place = place_at(position.x - bounds.x, self.width, self.tabs.len());
                    if self.tabs.get(place) != Some(&tab) {
                        shell.publish((self.on_event)(Gesture::Move(tab, place)));
                    }
                }
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                let Some((tab, _)) = state.pressed.take() else {
                    return;
                };
                if std::mem::take(&mut state.dragging) && torn_off(layout.bounds(), state.pointer) {
                    shell.publish((self.on_event)(Gesture::TearOff(tab)));
                }
                shell.capture_event();
                shell.request_redraw();
            }
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        if tree.state.downcast_ref::<State>().dragging {
            return mouse::Interaction::Grabbing;
        }
        self.cells
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
            .map(|((cell, tree), layout)| {
                cell.as_widget()
                    .mouse_interaction(tree, layout, cursor, viewport, renderer)
            })
            .max()
            .unwrap_or_default()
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
        use iced::advanced::Renderer as _;
        let scheme = ui::Scheme::of(theme);
        let state = tree.state.downcast_ref::<State>();
        for (((cell, tree), layout), tab) in self
            .cells
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
            .zip(&self.tabs)
        {
            let in_front = *tab == self.front;
            let fill = if in_front {
                Some(scheme.secondary_container)
            } else if self.beside == Some(*tab) {
                Some(Color {
                    a: 0.5,
                    ..scheme.secondary_container
                })
            } else if state.hovered == Some(*tab) {
                Some(Color {
                    a: 0.08,
                    ..scheme.on_surface
                })
            } else {
                None
            };
            if let Some(fill) = fill {
                renderer.fill_quad(
                    Quad {
                        bounds: layout.bounds(),
                        border: border::rounded(shape::MEDIUM),
                        ..Quad::default()
                    },
                    Background::Color(fill),
                );
            }
            let style = renderer::Style {
                text_color: if in_front {
                    scheme.on_secondary_container
                } else {
                    style.text_color
                },
            };
            cell.as_widget()
                .draw(tree, renderer, theme, &style, layout, cursor, viewport);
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
        overlay::from_children(
            &mut self.cells,
            tree,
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

    #[test]
    fn tabs_share_the_room() {
        assert_eq!(tab_width(900.0, 2), TAB_WIDEST);
        let width = tab_width(500.0, 5);
        assert!((width * 5.0 + GAP * 4.0 - 500.0).abs() < 0.01);
        assert!(tab_width(10.0, 50) >= 1.0);
    }

    #[test]
    fn a_dragged_tab_takes_the_place_under_the_pointer() {
        assert_eq!(place_at(-40.0, 100.0, 3), 0);
        assert_eq!(place_at(50.0, 100.0, 3), 0);
        assert_eq!(place_at(110.0, 100.0, 3), 1);
        assert_eq!(place_at(5000.0, 100.0, 3), 2);
    }

    #[test]
    fn a_tab_leaves_the_strip_only_well_above_or_below_it() {
        let strip = Rectangle::new(Point::new(0.0, 0.0), Size::new(600.0, HEIGHT));
        assert!(!torn_off(strip, Point::new(300.0, 20.0)));
        assert!(!torn_off(strip, Point::new(900.0, 60.0)));
        assert!(torn_off(strip, Point::new(300.0, 200.0)));
        assert!(torn_off(strip, Point::new(300.0, -80.0)));
    }

    #[test]
    fn long_names_keep_their_ending() {
        // The font prev draws in, as wide on every system.
        let mut fonts = iced::advanced::graphics::text::font_system()
            .write()
            .expect("the fonts");
        for font in ui::font::files() {
            fonts.load_font(font);
        }
        drop(fonts);
        let name = "Quarterly report for the northern region 2026-Q3.pdf";
        assert_eq!(shortened(name, 2000.0), name);
        let short = shortened(name, 120.0);
        assert!(
            short.starts_with("Quar") && short.ends_with(".pdf"),
            "{short}"
        );
        assert!(ui::font::measure(&short, Type::LabelLarge) <= 120.0);
        // Whatever the letters, and however little room.
        assert!(shortened("תוכנית עבודה שנתית.pdf", 60.0).contains('…'));
        assert_eq!(shortened(name, 0.0), "…");
    }
}
