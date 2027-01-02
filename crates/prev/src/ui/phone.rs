//! The bars of a window on a phone or tablet, which fingers reach.

use iced::widget::{column, container, row, scrollable, space, text, text_input};
use iced::{Center, Element, Fill, Padding, Right, Size};

use super::button;
pub use super::fingertip::Fingertip;
use super::touch::{Gesture, Gestures, Through};
use super::{Icon, Type, component, icon, spoken, style, styled};
use crate::ui::mobile::{Enter, Field};

pub const BAR: f32 = 56.0;
/// From this width a screen has room for a panel beside the page.
pub const WIDE: f32 = 700.0;
const REACH: f32 = 44.0;
/// Insets at the bottom higher than this are the keyboard.
const KEYBOARD: f32 = 100.0;

pub fn has_keyboard(insets: Padding) -> bool {
    insets.bottom > KEYBOARD
}

pub fn tool<'a, Message: Clone + 'a>(
    glyph: Icon,
    label: String,
    message: impl Into<Option<Message>>,
) -> Element<'a, Message> {
    button::icon_button(glyph)
        .named(label)
        .width(REACH)
        .height(REACH)
        .on_press_maybe(message.into())
        .into()
}

pub fn title<'a, Message: 'a>(name: impl text::IntoFragment<'a>) -> Element<'a, Message> {
    let name = styled(name, Type::TitleMedium).wrapping(text::Wrapping::None);
    container(spoken::heading(name))
        .width(Fill)
        .clip(true)
        .into()
}

/// The bar at the top, below the clock.
pub fn top<'a, Message: 'a>(
    content: impl IntoIterator<Item = Element<'a, Message>>,
    insets: Padding,
) -> Element<'a, Message> {
    bar(
        row(content).spacing(4).align_y(Center).into(),
        BAR + insets.top,
        Padding {
            bottom: 0.0,
            ..insets
        },
    )
}

/// A bar at the bottom, above the keyboard. Its tools scroll across when they are too many.
pub fn bottom<'a, Message: 'a>(
    tools: impl Into<Element<'a, Message>>,
    end: Option<Element<'a, Message>>,
    insets: Padding,
    ignored: impl Fn(Gesture) -> Message + 'a,
) -> Element<'a, Message> {
    let tools = scrollable(container(tools).height(BAR).align_y(Center))
        .direction(scrollable::Direction::Horizontal(
            scrollable::Scrollbar::hidden(),
        ))
        .width(Fill);
    let tools = Gestures::new(tools, ignored).through(Through::Everything);
    bar(
        row![tools].push(end).align_y(Center).into(),
        BAR + insets.bottom,
        Padding { top: 0.0, ..insets },
    )
}

/// A bar at the bottom to type in, as wide as it can be beside its tools.
pub fn field_bar<'a, Message: 'a>(
    field: impl Into<Element<'a, Message>>,
    tools: impl Into<Element<'a, Message>>,
    insets: Padding,
) -> Element<'a, Message> {
    bar(
        row![Field::new(field).enter(Enter::Done), tools.into()]
            .align_y(Center)
            .into(),
        BAR + insets.bottom,
        Padding { top: 0.0, ..insets },
    )
}

fn bar<'a, Message: 'a>(
    content: Element<'a, Message>,
    height: f32,
    insets: Padding,
) -> Element<'a, Message> {
    let bar = container(content)
        .width(Fill)
        .height(height)
        .padding(Padding {
            right: 8.0 + insets.right,
            left: 8.0 + insets.left,
            ..insets
        })
        .align_y(Center)
        .style(style::chrome);
    Fingertip::new(iced::widget::opaque(bar)).into()
}

/// What a search does in a document.
#[derive(Debug, Clone)]
pub enum Find {
    Typed(String),
    Next,
    Previous,
    Close,
}

pub fn search<'a, Message: Clone + 'a>(
    id: iced::widget::Id,
    query: &'a str,
    found: String,
    find: impl Fn(Find) -> Message + Copy + 'a,
) -> Vec<Element<'a, Message>> {
    let input = text_input(crate::i18n::lasting(crate::fl!("pdf-search")), query)
        .id(id)
        .on_input(move |query| find(Find::Typed(query)))
        .on_submit(find(Find::Next));
    let count = container(styled(found, Type::LabelMedium).style(style::on_surface_variant))
        .padding([0, 8]);
    let field = component::search_bar(input, vec![count.into()], Fill);
    vec![
        Field::new(field).enter(Enter::Search).into(),
        tool(
            Icon::ExpandLess,
            crate::fl!("menu-find-previous"),
            find(Find::Previous),
        ),
        tool(
            Icon::ExpandMore,
            crate::fl!("menu-find-next"),
            find(Find::Next),
        ),
        tool(Icon::Close, crate::fl!("common-close"), find(Find::Close)),
    ]
}

/// What the document has beside or over it, which a finger scrolls and taps.
pub fn list<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    on_gesture: impl Fn(Gesture) -> Message + 'a,
) -> Element<'a, Message> {
    Gestures::new(content, on_gesture)
        .through(Through::Everything)
        .into()
}

/// A dialog over the whole screen, clear of its bars and the keyboard.
pub fn dialog<'a, Message: 'a>(
    base: impl Into<Element<'a, Message>>,
    body: impl Into<Element<'a, Message>>,
    insets: Padding,
) -> Element<'a, Message> {
    let card =
        container(component::scroll(container(body).padding(DIALOG_ROOM))).style(style::dialog);
    let card = container(super::enter::grow(Fingertip::new(card)))
        .center(Fill)
        .padding(Padding {
            top: insets.top + DIALOG_EDGE,
            right: insets.right + DIALOG_EDGE,
            bottom: insets.bottom + DIALOG_EDGE,
            left: insets.left + DIALOG_EDGE,
        })
        .style(style::scrim);
    iced::widget::stack![base.into(), iced::widget::opaque(card)].into()
}

const DIALOG_ROOM: f32 = 20.0;
const DIALOG_EDGE: f32 = 12.0;

/// How wide a dialog's content is on a screen this wide.
pub fn dialog_width(wanted: f32, screen: f32) -> f32 {
    wanted.min(screen - 2.0 * (DIALOG_ROOM + DIALOG_EDGE))
}

pub fn nothing<'a, Message: 'a>() -> Element<'a, Message> {
    space().into()
}

/// A question over the page, clear of the sides of a small `screen` and of what the system covers.
pub fn ask<'a, Message: Clone + 'a>(
    base: impl Into<Element<'a, Message>>,
    screen: Option<(Size, Padding)>,
    glyph: Icon,
    headline: String,
    supporting: String,
    actions: Vec<Element<'a, Message>>,
) -> Element<'a, Message> {
    let Some((room, insets)) = screen else {
        return component::dialog(base, Some(glyph), headline, supporting, actions);
    };
    let headline = styled(headline, Type::HeadlineSmall).center();
    let body = column![
        container(icon::icon(glyph, 24).style(style::on_surface_variant)).center_x(Fill),
        spoken::heading(container(headline).center_x(Fill)),
        super::aligned(styled(supporting, Type::BodyMedium).style(style::on_surface_variant)),
        container(row(actions).spacing(8).wrap().align_x(Right)).align_right(Fill),
    ]
    .spacing(16)
    .width(dialog_width(400.0, room.width - insets.left - insets.right));
    dialog(base, body, insets)
}

/// Says that the edits are not in the file, and what can be done.
pub fn not_saved<'a, Message: Clone + 'a>(
    why: &'a str,
    discard: Message,
    save_copy: Message,
) -> Element<'a, Message> {
    // An iPhone asks nothing: the copy goes to prev's folder in Files.
    let save = if cfg!(target_os = "ios") {
        crate::fl!("phone-save-copy-files")
    } else {
        crate::fl!("phone-save-copy")
    };
    container(
        column![
            styled(why, Type::BodyMedium).style(style::error_text),
            row![
                button::button(button::Kind::Text, crate::fl!("phone-discard"))
                    .height(48.0)
                    .on_press(discard),
                button::button(button::Kind::Filled, save)
                    .height(48.0)
                    .on_press(save_copy),
            ]
            .spacing(8),
        ]
        .spacing(8),
    )
    .width(Fill)
    .padding(16)
    .style(style::chrome)
    .into()
}
