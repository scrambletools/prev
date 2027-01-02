//! prev's interface: scramble-ui, the Material Design 3 components and
//! desktop integration shared by Scramble Tools apps, and prev's own
//! export dialog.

pub use scramble_ui::*;

pub mod export;
mod fingertip;
pub mod phone;

use iced::widget::{self, text_input};
use iced::{Element, Fill};

/// A text field with `label` above it, where it stays once the field has text.
pub fn labelled_field<'a, Message: Clone + 'a>(
    label: impl Into<String>,
    value: &'a str,
    backdrop: component::Backdrop,
    configure: impl FnOnce(text_input::TextInput<'a, Message>) -> text_input::TextInput<'a, Message>,
) -> Element<'a, Message> {
    let label = label.into();
    let field = component::text_field("", value, backdrop, configure);
    widget::column![
        styled(label.clone(), Type::BodySmall)
            .width(Fill)
            .align_x(widget::text::Alignment::from(dir::horizontal_start()))
            .style(style::on_surface_variant),
        spoken::spoken(spoken::Meaning::hint(label), field),
    ]
    .spacing(4)
    .into()
}

/// `page` with a notice along its bottom, where the page keeps its focus as the notice comes and goes.
pub fn noticed<'a, Message: Clone + 'a>(
    page: impl Into<Element<'a, Message>>,
    notice: Option<&'a str>,
    on_dismiss: Message,
) -> Element<'a, Message> {
    match notice {
        Some(notice) => component::snackbar(page, notice, on_dismiss),
        None => widget::stack![page.into(), widget::space()].into(),
    }
}

/// The open button a window's toolbar starts with.
pub fn open_file<'a, Message: Clone + 'a>(message: Message) -> Element<'a, Message> {
    component::tool(Icon::FolderOpen, crate::fl!("action-open"), Some(message))
}

/// The close button for a window without a toolbar, where the window
/// manager draws no title bar to close it from, such as on Hyprland or
/// niri.
pub fn close_window<'a, Message: Clone + 'a>(message: Message) -> Option<Element<'a, Message>> {
    (!desktop::draws_title_bars())
        .then(|| component::tool(Icon::Close, crate::fl!("menu-close"), Some(message)))
}

/// The full screen and close buttons a window's toolbar ends with where
/// the window manager draws no title bar to have them in.
pub fn window_buttons<'a, Message: Clone + 'a>(
    fullscreen: bool,
    toggle_fullscreen: Message,
    close: Message,
) -> Option<Element<'a, Message>> {
    let (glyph, label) = if fullscreen {
        (Icon::FullscreenExit, crate::fl!("menu-exit-full-screen"))
    } else {
        (Icon::Fullscreen, crate::fl!("menu-full-screen"))
    };
    Some(component::group([
        component::tool(glyph, label, Some(toggle_fullscreen)),
        close_window(close)?,
    ]))
}

/// The width of [`window_buttons`] in a toolbar.
pub const WINDOW_BUTTONS_WIDTH: f32 = component::TOOL_WIDTH * 2.0 + 4.0;
