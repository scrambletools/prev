//! The colors PDF pages are shown in, the same in every window, and what
//! prev draws over the pages in them.

use std::sync::{PoisonError, RwLock};

use iced::Color;
use prev_pdf::annotation::{Annotation, Rgb, TextRun};
use prev_pdf::page_colors::PageColors;
use prev_store::settings;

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
