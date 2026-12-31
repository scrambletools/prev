//! The interface's text in the user's language.
//!
//! Every string prev shows lives in `i18n/<language>/prev.ftl` at the top
//! of the repository, in Project Fluent's format. `i18n/en` is the source:
//! the `fl!` macro checks each key against it when prev is compiled, and
//! other languages fall back to it for keys they lack. Adding a language
//! is adding its folder; no code changes.

use std::sync::LazyLock;

use rust_embed::RustEmbed;
use scramble_system::words::{self, Language, Words};
pub use scramble_system::words::{lasting, right_to_left as is_right_to_left};

#[derive(RustEmbed)]
#[folder = "../../i18n/"]
struct Localizations;

/// The text in the language shown, which is the first the user asks for
/// that prev has, else English.
pub static LOADER: LazyLock<Words> = LazyLock::new(|| {
    let words = Words::new(&Localizations, "prev", "en");
    show(&words, None);
    words
});

/// The languages the user asks for, most wanted first: `PREV_LANG` (a
/// language tag such as `he` or `pt-BR`, for trying translations), then
/// the one chosen in Settings, then the system's.
fn show(words: &Words, chosen: Option<&str>) {
    // Tests compare English text, whatever the machine's language.
    let wanted = if cfg!(test) {
        Vec::new()
    } else {
        words::wanted("PREV_LANG", chosen)
    };
    let shown = words.show(&wanted);
    crate::ui::dir::set_right_to_left(shown.right_to_left);
    crate::ui::set_language(&shown.tag);
}

/// Shows the interface in the language tagged `tag` (such as `he`), or in
/// the system's language for `None` or a tag prev has no text for. Text
/// shown from then on is in that language.
pub fn set_language(tag: Option<&str>) {
    show(&LOADER, tag);
    // scramble-ui's components name their own buttons.
    crate::ui::labels::set(crate::ui::labels::Labels {
        close: crate::fl!("common-close"),
        more: crate::fl!("app-toolbar-more"),
        keep_toolbar_shown: crate::fl!("app-toolbar-keep-shown"),
        auto_hide_toolbar: crate::fl!("app-toolbar-auto-hide"),
    });
}

/// The languages prev has text for: each one's tag and its name in its
/// own language, such as ("he", "עברית"), sorted by tag.
pub fn languages() -> &'static [(String, String)] {
    static LANGUAGES: LazyLock<Vec<(String, String)>> = LazyLock::new(|| LOADER.languages());
    &LANGUAGES
}

/// The name of the language the system asks for, as prev would show it
/// when following the system.
pub fn system_language_name() -> String {
    LOADER.name_of(&words::system())
}

/// The language the interface is shown in.
pub fn language() -> Language {
    LOADER.shown()
}

/// Whether the interface's language is written right to left, so layouts
/// mirror.
pub fn right_to_left() -> bool {
    language().right_to_left
}

/// An image format's name as the interface shows it: its own name, which
/// stays the same in every language, except where it has a common word.
pub fn format_name(format: prev_image::ImageFormat) -> String {
    match format {
        prev_image::ImageFormat::Raw => crate::fl!("format-camera-raw"),
        other => other.name().to_owned(),
    }
}

/// Errors from prev's libraries, worded in the user's language. Their
/// `Display` stays English for logs; details they carry from PDFium or the
/// system stay as those give them.
pub trait Describe {
    fn describe(&self) -> String;
}

impl Describe for prev_pdf::engine::Error {
    fn describe(&self) -> String {
        use prev_pdf::engine::Error;
        match self {
            Error::Open(detail) => crate::fl!("error-pdf-open", detail = detail.as_str()),
            Error::Engine(detail) | Error::Write(detail) => detail.clone(),
            Error::PageOutOfRange(index) => {
                let page = index + 1;
                crate::fl!("error-pdf-page-out-of-range", page = page)
            }
            Error::PasswordProtected => crate::fl!("error-pdf-password-protected"),
            Error::NoPages => crate::fl!("error-pdf-no-pages"),
            Error::CropOutsidePage => crate::fl!("error-pdf-crop-outside"),
            Error::Closed => crate::fl!("error-pdf-closed"),
            Error::SavedUnreadable => crate::fl!("error-pdf-saved-unreadable"),
        }
    }
}

impl Describe for crate::recognition::DownloadError {
    fn describe(&self) -> String {
        match self {
            Self::Network(detail) => {
                crate::fl!("settings-recognize-failed", detail = detail.as_str())
            }
            Self::Mismatch => crate::fl!("settings-recognize-mismatch"),
            Self::Save(detail) => {
                crate::fl!("settings-recognize-unsaved", detail = detail.as_str())
            }
            // Nothing waits for one that the user stopped.
            Self::Cancelled => String::new(),
        }
    }
}

impl Describe for prev_image::decode::DecodeError {
    fn describe(&self) -> String {
        use prev_image::decode::DecodeError;
        match self {
            DecodeError::Io(detail) => crate::fl!("error-image-read", detail = detail.as_str()),
            DecodeError::Invalid(detail) => {
                crate::fl!("error-image-invalid", detail = detail.as_str())
            }
            DecodeError::MissingLibrary(library) => {
                crate::fl!("error-image-missing-library", library = library.as_str())
            }
            DecodeError::Unsupported(format) => {
                crate::fl!("error-image-unsupported", format = format_name(*format))
            }
        }
    }
}

impl Describe for prev_image::encode::EncodeError {
    fn describe(&self) -> String {
        crate::fl!("error-image-encode", detail = self.0.as_str())
    }
}

impl Describe for prev_image::exif_edit::ExifError {
    fn describe(&self) -> String {
        crate::fl!("error-exif-malformed")
    }
}

impl Describe for prev_image::metadata::MetadataError {
    fn describe(&self) -> String {
        use prev_image::metadata::MetadataError;
        match self {
            MetadataError::RemoveLocation(error) => {
                crate::fl!("error-remove-location", error = error.describe())
            }
            MetadataError::LocationUnsupported => crate::fl!("error-location-unsupported"),
            MetadataError::XmpUnsupported => crate::fl!("error-xmp-unsupported"),
        }
    }
}

impl Describe for prev_store::settings::Failure {
    fn describe(&self) -> String {
        use prev_store::settings::Failure;
        match self {
            Failure::Io(error) => {
                crate::fl!("error-settings-read", detail = error.to_string())
            }
            Failure::Invalid(error) => {
                crate::fl!("error-settings-invalid", detail = error.to_string())
            }
        }
    }
}

/// Text for `key` from `i18n/<language>/prev.ftl`, with Fluent arguments:
/// `fl!("page-count", count = pages)`. Checked against the English file at
/// compile time.
#[macro_export]
macro_rules! fl {
    ($key:literal) => {{
        i18n_embed_fl::fl!($crate::i18n::LOADER, $key)
    }};
    ($key:literal, $($args:tt)*) => {{
        i18n_embed_fl::fl!($crate::i18n::LOADER, $key, $($args)*)
    }};
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    #[test]
    fn the_translations_fit() {
        assert_eq!(LOADER.problems(), Vec::<String>::new());
        for (tag, name) in languages() {
            let named = !name.is_empty() && (tag.starts_with("en") || name != "English");
            assert!(
                named,
                "{tag}: `language-name` names it in the Settings list"
            );
        }
    }

    /// Count messages render for every language, and pick the forms their
    /// plural rules give: in Russian, 1 and 21 differ (a count shown only
    /// from 2 up) and so do 2 and 5.
    #[test]
    fn counts_pick_their_plural_forms() {
        let words = Words::new(&Localizations, "prev", "en");
        let render = |language: &str, key: &str, count: i64| {
            assert_eq!(words.show(&[language.to_owned()]).tag, language);
            words.set_use_isolating(false);
            words.get_args(key, HashMap::from([("count", count)]))
        };
        for (language, _) in languages() {
            for key in ["pages-copy", "pages-copied", "pages-delete", "pdf-page-of"] {
                for count in [0, 1, 2, 5, 21] {
                    let text = render(language, key, count);
                    assert!(
                        !text.trim().is_empty() && !text.contains("No localization"),
                        "{language}: `{key}` with {count} gave {text:?}"
                    );
                }
            }
        }
        let russian = |count| render("ru", "pages-copied", count);
        assert_ne!(russian(1), russian(21));
        assert_ne!(russian(2), russian(5));
        assert_eq!(russian(2).replace('2', "3"), russian(3));
    }
}
