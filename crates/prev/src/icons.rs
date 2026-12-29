//! Icons scramble-ui does not have, from prev's own small font of them,
//! and menus under them that look like scramble-ui's.

use iced::advanced::text::LineHeight;
use iced::widget::{Text, text};
use iced::{Element, Font};

use crate::ui::button::{self, Kind};
use crate::ui::dropdown::{self, Entry};
use crate::ui::{component, popover};

/// Built by `scripts/build-fonts.py`.
pub const FONT_FILE: &[u8] = include_bytes!("../assets/fonts/PrevIcons.ttf");
const FONT: Font = Font::with_name("prev Icons");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Eraser,
    Contrast,
}

impl Icon {
    fn codepoint(self) -> char {
        match self {
            Icon::Eraser => '\u{e6d0}',
            Icon::Contrast => '\u{eb37}',
        }
    }
}

fn icon<'a>(icon: Icon, size: f32) -> Text<'a> {
    text(icon.codepoint())
        .font(FONT)
        .size(size)
        .line_height(LineHeight::Absolute(size.into()))
        .center()
}

/// A round button that opens a menu of `entries`, named by its tooltip.
pub fn menu<'a, Message: Clone + 'a>(
    glyph: Icon,
    label: String,
    selected: bool,
    open: bool,
    toggle: impl Fn(bool) -> Message,
    entries: Vec<Entry<Message>>,
) -> Element<'a, Message> {
    let size = button::Size::Small;
    let room = component::TOOL_WIDTH;
    let button = button::custom(
        Kind::Standard,
        iced::widget::container(icon(glyph, size.icon())).center(room),
    )
    .unpadded()
    .width(room)
    .height(room)
    .selected(selected || open)
    .on_press(toggle(!open));
    let anchor = if open {
        button.into()
    } else {
        component::tip(button, label)
    };
    popover::popover(
        anchor,
        open.then(|| dropdown::surface(entries, 0.0)),
        toggle(false),
    )
    .close_on_choice()
    .into()
}
