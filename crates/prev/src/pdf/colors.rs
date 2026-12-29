//! The colors PDF pages are shown in, the same in every window, and what
//! prev draws over the pages in them.

use std::sync::{PoisonError, RwLock};

use iced::{Color, Theme};
use prev_pdf::annotation::{Annotation, Rgb, TextRun};
use prev_pdf::page_colors::PageColors;
use prev_store::settings;

use crate::ui::Scheme;

static CHOSEN: RwLock<PageColors> = RwLock::new(PageColors::Original);

pub fn choose(colors: settings::PageColors) {
    *CHOSEN.write().unwrap_or_else(PoisonError::into_inner) = of(colors);
}

/// The colors a choice in the settings stands for.
pub fn of(colors: settings::PageColors) -> PageColors {
    match colors {
        settings::PageColors::Original => PageColors::Original,
        settings::PageColors::Paper => PageColors::Paper,
        settings::PageColors::Dark => PageColors::Dark,
    }
}

pub fn chosen() -> PageColors {
    *CHOSEN.read().unwrap_or_else(PoisonError::into_inner)
}

/// What an empty page looks like.
pub fn page(colors: PageColors) -> Color {
    shown(colors, Rgb::WHITE)
}

pub fn shown(colors: PageColors, color: Rgb) -> Color {
    let shown = colors.shown(color);
    Color::from_rgb(shown.red, shown.green, shown.blue)
}

/// The accent for what prev draws over a page, such as selected text. The
/// theme's own suits the window: in a dark theme it is pale, and a tint of
/// it cannot be seen on a white page.
pub fn accent(theme: &Theme, colors: PageColors) -> Color {
    accent_on(theme, page(colors))
}

/// The accent for drawing over `background`.
pub fn accent_on(theme: &Theme, background: Color) -> Color {
    let scheme = Scheme::of(theme);
    let dark = background.relative_luminance() < 0.2;
    if scheme.dark == dark {
        scheme.primary
    } else {
        // The primary of the same scheme in the other mode.
        scheme.inverse_primary
    }
}

/// The tint over selected text on `background`.
pub fn selection_on(theme: &Theme, background: Color) -> Color {
    crate::ui::faded(accent_on(theme, background), 0.35)
}

/// `annotation` in the colors the page will show it in. Highlights and
/// what is filled with a strong color keep theirs.
pub fn annotation(colors: PageColors, annotation: &Annotation) -> Annotation {
    let mut shown = annotation.clone();
    if colors.keeps(annotation) {
        return shown;
    }
    let style = &mut shown.style;
    for color in [&mut style.color, &mut style.fill].into_iter().flatten() {
        *color = colors.shown(*color);
    }
    style.text_color = colors.shown(style.text_color);
    shown
}

/// A text box's runs in the colors its text is shown in.
pub fn runs(colors: PageColors, runs: &[TextRun]) -> Vec<TextRun> {
    runs.iter()
        .cloned()
        .map(|mut run| {
            run.color = run.color.map(|color| colors.shown(color));
            run
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selected_text_shows_on_any_page_in_any_theme() {
        let accents = [
            Color::from_rgb8(0x1a, 0x73, 0xe8),
            Color::from_rgb8(0x75, 0x75, 0x75),
            Color::from_rgb8(0xf5, 0xe0, 0xdc),
            Color::from_rgb8(0xff, 0xff, 0xff),
            Color::from_rgb8(0x10, 0x10, 0x10),
        ];
        for accent in accents {
            for dark in [false, true] {
                let theme = crate::ui::scheme::theme("test".into(), accent, dark);
                for colors in [PageColors::Original, PageColors::Paper, PageColors::Dark] {
                    let page = page(colors);
                    let tint = selection_on(&theme, page);
                    let mixed = |over: f32, under: f32| under + (over - under) * tint.a;
                    let difference = [
                        mixed(tint.r, page.r) - page.r,
                        mixed(tint.g, page.g) - page.g,
                        mixed(tint.b, page.b) - page.b,
                    ]
                    .into_iter()
                    .fold(0.0, |most: f32, step| most.max(step.abs()));
                    assert!(
                        difference > 0.15,
                        "{difference} for {accent:?}, dark {dark}, {colors:?}"
                    );
                }
            }
        }
    }
}
