//! How the settings say prev looks.

use iced::Color;
use prev_store::settings::{Appearance, Settings};

use crate::filetype::FileKind;
use crate::ui::{self, Icon, following};

/// The color picked in the settings, or prev's blue.
pub fn chosen_accent(settings: &Settings) -> Color {
    settings
        .accent_color
        .as_deref()
        .and_then(ui::appearance::hex_to_color)
        .unwrap_or(ui::scheme::DEFAULT_SEED)
}

pub fn shown_appearance(appearance: Appearance) -> ui::appearance::Appearance {
    match appearance {
        Appearance::System => ui::appearance::Appearance::System,
        Appearance::Light => ui::appearance::Appearance::Light,
        Appearance::Dark => ui::appearance::Appearance::Dark,
    }
}

pub fn wanted_look(settings: &Settings) -> following::Wanted {
    following::Wanted {
        appearance: shown_appearance(settings.appearance),
        system_accent: settings.system_accent,
        accent: chosen_accent(settings),
        animations: settings.animations,
    }
}

/// The icon that stands for a kind of file.
pub fn kind_icon(kind: FileKind) -> Icon {
    match kind {
        FileKind::Pdf => Icon::PictureAsPdf,
        FileKind::Image(_) | FileKind::Svg => Icon::Image,
        FileKind::Markdown | FileKind::Text => Icon::Draft,
    }
}
