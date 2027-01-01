//! The toolbar's export button, a menu to export or print, in every
//! window; and the export dialog of the image and Markdown windows: the
//! format, the JPEG quality and, where it applies, the size, before the
//! save dialog. It looks like the PDF window's export dialog.

use crate::{column, row};
use iced::widget::{container, space};
use iced::{Center, Element, Fill};

use super::button::{Kind, Size as ButtonSize};
use super::dropdown::{self, Entry};
use super::{Icon, Type, component, phone, style};
use crate::image::editor;

/// The export button: a menu of `export` and `print`, lit in the tonal
/// button's colors as the window's main action, open while `open` and
/// asking to open or close with `on_toggle`. While neither can be done,
/// the button is dimmed.
pub fn menu<'a, Message: Clone + 'a>(
    tip: String,
    export: Option<Message>,
    print: Option<Message>,
    open: bool,
    on_toggle: impl Fn(bool) -> Message + Send + Sync + 'static,
) -> Element<'a, Message> {
    let mut items = Vec::new();
    if let Some(export) = export {
        items.push(Entry::item(crate::fl!("export-menu-export"), export).icon(Icon::FileExport));
    }
    if let Some(print) = print {
        items.push(Entry::item(crate::fl!("export-menu-print"), print).icon(Icon::Print));
    }
    if items.is_empty() {
        return component::tip(super::icon_button(Icon::FileExport).kind(Kind::Tonal), tip);
    }
    dropdown::icon_menu(Icon::FileExport, items)
        .size(ButtonSize::Small)
        .selected(true)
        .tip(tip)
        .open(open, on_toggle)
        .into()
}

/// Sizes to pick from: (choice id, scale), the one chosen, and a note
/// under them, such as the size in pixels.
pub struct Sizes<'a> {
    pub options: &'static [(&'static str, f32)],
    pub chosen: &'a str,
    pub note: String,
}

/// What the dialog shows and the messages its choices send.
pub struct Dialog<'a, Message> {
    pub format: &'a str,
    pub quality: &'a str,
    pub sizes: Option<Sizes<'a>>,
    pub on_format: fn(&'static str) -> Message,
    pub on_quality: fn(&'static str) -> Message,
    pub on_size: fn(&'static str) -> Message,
    pub on_cancel: Message,
    pub on_choose: Message,
    /// The screen and what the system covers of it, on a phone or tablet.
    pub screen: Option<(iced::Size, iced::Padding)>,
}

/// `page` with the export dialog over it.
pub fn dialog<'a, Message: Clone + 'a>(
    page: Element<'a, Message>,
    dialog: Dialog<'a, Message>,
) -> Element<'a, Message> {
    let options = |options: Vec<(&'static str, String)>,
                   chosen: &str,
                   message: fn(&'static str) -> Message| {
        component::connected(
            options
                .into_iter()
                .map(|(id, label)| {
                    super::button(Kind::Tonal, label)
                        .size(ButtonSize::ExtraSmall)
                        .selected(chosen == id)
                        .on_press(message(id))
                })
                .collect(),
        )
    };
    // The formats in two rows, the common ones first.
    let formats: Vec<(&'static str, String)> = editor::EXPORT_FORMATS
        .iter()
        .map(|(id, name, _)| (*id, (*name).to_owned()))
        .collect();
    let (common, other) = formats.split_at(formats.len().min(5));
    let mut body = column![
        super::styled(crate::fl!("export-title"), Type::HeadlineSmall),
        component::section(crate::fl!("export-format")),
        options(common.to_vec(), dialog.format, dialog.on_format),
        options(other.to_vec(), dialog.format, dialog.on_format),
    ]
    .spacing(12)
    .width(dialog.screen.map_or(440.0, |(room, insets)| {
        phone::dialog_width(440.0, room.width - insets.left - insets.right)
    }));
    if dialog.format == "jpeg" {
        body = body.push(component::section(crate::fl!("export-quality")));
        body = body.push(options(
            editor::JPEG_QUALITIES
                .iter()
                .map(|(id, _)| (*id, editor::quality_label(id)))
                .collect(),
            dialog.quality,
            dialog.on_quality,
        ));
    }
    if let Some(sizes) = dialog.sizes {
        body = body.push(component::section(crate::fl!("export-size")));
        body = body.push(options(
            sizes
                .options
                .iter()
                .map(|(id, scale)| (*id, editor::size_label(*scale)))
                .collect(),
            sizes.chosen,
            dialog.on_size,
        ));
        body = body.push(super::aligned(
            super::styled(sizes.note, Type::BodySmall).style(style::on_surface_variant),
        ));
    }
    body = body.push(
        row![
            space::horizontal(),
            super::button(Kind::Text, crate::fl!("common-cancel")).on_press(dialog.on_cancel),
            super::button(Kind::Filled, crate::fl!("export-choose")).on_press(dialog.on_choose),
        ]
        .spacing(8)
        .align_y(Center),
    );
    if let Some((_, insets)) = dialog.screen {
        return phone::dialog(page, body, insets);
    }
    let card = container(body).padding(24).style(style::dialog);
    iced::widget::stack![
        page,
        iced::widget::opaque(
            container(super::enter::grow(card))
                .center(Fill)
                .style(style::scrim)
        )
    ]
    .into()
}
