//! The colors pages are shown in: their own, dark ink on warm paper, or
//! light ink on dark paper. Only what is drawn on screen changes; saving,
//! printing, exporting and copying use the page's own colors. Adapted from
//! Cove (AGPL-3.0-or-later), by AOE-234.

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use iced::Color;
use prev_pdf::annotation::Rgb;
use prev_pdf::engine::{Bitmap, Kept, KeptArea, PageDisplay, Result};
use prev_pdf::geometry::{PixelRect, Quad, Size};
use prev_pdf::text::TextLayout;
pub use prev_store::settings::PageColor;

pub const COLORS: [PageColor; 3] = [PageColor::Original, PageColor::Paper, PageColor::Dark];

static CHOSEN: AtomicU8 = AtomicU8::new(0);

/// Sets the color PDFs open in from now on.
pub fn choose(color: PageColor) {
    CHOSEN.store(color as u8, Ordering::Relaxed);
}

pub fn chosen() -> PageColor {
    COLORS[usize::from(CHOSEN.load(Ordering::Relaxed))]
}

pub fn label(color: PageColor) -> String {
    match color {
        PageColor::Original => crate::fl!("pdf-page-color-original"),
        PageColor::Paper => crate::fl!("pdf-page-color-paper"),
        PageColor::Dark => crate::fl!("pdf-page-color-dark"),
    }
}

/// What white and black become.
struct Tones {
    page: [u8; 3],
    ink: [u8; 3],
}

const PAPER: Tones = Tones {
    page: [244, 236, 216],
    ink: [46, 37, 28],
};
const DARK: Tones = Tones {
    page: [32, 33, 36],
    ink: [232, 234, 237],
};

impl Tones {
    /// `level` between the ink, at 0, and the page, at 255.
    fn at(&self, level: u8, channel: usize) -> u8 {
        let (ink, page) = (u32::from(self.ink[channel]), u32::from(self.page[channel]));
        let level = u32::from(level);
        ((ink * (255 - level) + page * level + 127) / 255) as u8
    }
}

/// `rgb` as it shows on a page in `color`.
fn shown(rgb: [u8; 3], color: PageColor) -> [u8; 3] {
    match color {
        PageColor::Original => rgb,
        PageColor::Paper => std::array::from_fn(|channel| PAPER.at(rgb[channel], channel)),
        PageColor::Dark => on_dark(rgb),
    }
}

/// Grays turn over into the dark tones. Colors keep their hue: those too
/// dark to read are lifted, and those near white, as the soft edges of
/// colored strokes, fade into the page.
fn on_dark([red, green, blue]: [u8; 3]) -> [u8; 3] {
    /// The brightness below which a color is lifted, and the darkest
    /// channel above which it fades, apart so that neither undoes the other.
    const MIDDLE: u32 = 113;
    /// How colorful a pixel is before none of the gray's tone is left in it.
    const GRAY: u32 = 14;
    const BLEND: u32 = 32;
    let low = u32::from(red.min(green).min(blue));
    let high = u32::from(red.max(green).max(blue));
    let gray = |channel| DARK.at(green, channel);
    if high - low <= GRAY {
        return std::array::from_fn(gray);
    }
    let brightness = (54 * u32::from(red) + 183 * u32::from(green) + 19 * u32::from(blue)) / 256;
    let muted = 165_u32.saturating_sub(high).min(MIDDLE.saturating_sub(low));
    let lift = MIDDLE
        .saturating_sub(brightness)
        .max((2 * muted).min(MIDDLE));
    let fade = low.saturating_sub(MIDDLE);
    let tint = (high - low - GRAY).min(BLEND);
    let rgb = [red, green, blue];
    std::array::from_fn(|channel| {
        let mut ink = u32::from(rgb[channel]);
        ink += (255 - ink) * lift / 175;
        ink = ink.saturating_sub((255 - u32::from(DARK.page[channel])) * fade / (255 - MIDDLE));
        ((ink * tint + u32::from(gray(channel)) * (BLEND - tint)) / BLEND) as u8
    })
}

/// The bare page.
pub fn page(color: PageColor) -> Color {
    let [red, green, blue] = shown([255; 3], color);
    Color::from_rgb8(red, green, blue)
}

/// `rgb` as it shows on the page, for annotations drawn over it.
pub fn ink(rgb: Rgb, color: PageColor) -> Rgb {
    if color == PageColor::Original {
        return rgb;
    }
    let byte = |channel: f32| (channel.clamp(0.0, 1.0) * 255.0).round() as u8;
    let [red, green, blue] = shown([byte(rgb.red), byte(rgb.green), byte(rgb.blue)], color);
    Rgb::from_rgb8(red, green, blue)
}

/// `source` drawn in `color`, for the screen alone.
pub fn on_screen(source: Arc<dyn PageDisplay>, color: PageColor) -> Arc<dyn PageDisplay> {
    if color == PageColor::Original {
        return source;
    }
    Arc::new(Recolored { source, color })
}

struct Recolored {
    source: Arc<dyn PageDisplay>,
    color: PageColor,
}

impl PageDisplay for Recolored {
    fn size(&self) -> Size {
        self.source.size()
    }

    fn render(&self, scale: f32, area: PixelRect) -> Result<Bitmap> {
        let mut bitmap = self.source.render(scale, area)?;
        recolor(
            &mut bitmap,
            area,
            scale,
            self.source.kept_areas(),
            self.color,
        );
        Ok(bitmap)
    }

    fn text(&self) -> Result<TextLayout> {
        self.source.text()
    }

    fn search(&self, needle: &str) -> Result<Vec<Quad>> {
        self.source.search(needle)
    }
}

/// Recolors what `area` of the page shows at `scale`, but for the areas in
/// `kept`. Text on warm paper shows through highlights and colored boxes as
/// it does on white, so there only pictures keep their colors.
fn recolor(bitmap: &mut Bitmap, area: PixelRect, scale: f32, kept: &[KeptArea], color: PageColor) {
    let width = bitmap.width as usize;
    let areas: Vec<_> = kept
        .iter()
        .filter(|kept| color == PageColor::Dark || kept.kind == Kept::Picture)
        .filter_map(|kept| {
            let pixel = |point: f32, origin: i32, length: u32| {
                (point * scale - origin as f32).clamp(0.0, length as f32)
            };
            let left = pixel(kept.rect.x0, area.x, bitmap.width).floor() as usize;
            let right = pixel(kept.rect.x1, area.x, bitmap.width).ceil() as usize;
            let top = pixel(kept.rect.y0, area.y, bitmap.height).floor() as usize;
            let bottom = pixel(kept.rect.y1, area.y, bitmap.height).ceil() as usize;
            (left < right && top < bottom).then_some((left..right, top..bottom, kept.kind))
        })
        .collect();
    let mut row_kept: Vec<Option<Kept>> = vec![None; width];
    // Neighbors are mostly the same.
    let mut last = ([255; 3], shown([255; 3], color));
    for (y, row) in bitmap.pixels.chunks_exact_mut(width * 4).enumerate() {
        row_kept.fill(None);
        for (columns, rows, kind) in &areas {
            if rows.contains(&y) {
                for kept in &mut row_kept[columns.clone()] {
                    *kept = (*kept).max(Some(*kind));
                }
            }
        }
        for (pixel, kept) in row.as_chunks_mut::<4>().0.iter_mut().zip(&row_kept) {
            let rgb = [pixel[0], pixel[1], pixel[2]];
            let keeps = match kept {
                None => false,
                // Its rounded ends leave bare page inside its bounds.
                Some(Kept::Highlight) => rgb.iter().any(|channel| *channel <= 236),
                Some(Kept::Fill | Kept::Picture) => true,
            };
            if keeps {
                continue;
            }
            if last.0 != rgb {
                last = (rgb, shown(rgb, color));
            }
            pixel[..3].copy_from_slice(&last.1);
        }
    }
}

#[cfg(test)]
mod tests {
    use prev_pdf::geometry::Rect;

    use super::*;

    fn luminance(rgb: [u8; 3]) -> f32 {
        let [red, green, blue] = rgb.map(|channel| {
            let channel = f32::from(channel) / 255.0;
            if channel <= 0.04045 {
                channel / 12.92
            } else {
                ((channel + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * red + 0.7152 * green + 0.0722 * blue
    }

    fn contrast(a: [u8; 3], b: [u8; 3]) -> f32 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn text_and_links_stand_out_on_every_page() {
        for color in [PageColor::Paper, PageColor::Dark] {
            let page = shown([255; 3], color);
            assert!(contrast(shown([0; 3], color), page) > 11.0, "{color:?}");
            for link in [[0, 0, 255], [0, 0, 128], [200, 0, 0], [0, 90, 0]] {
                let link = shown(link, color);
                assert!(contrast(link, page) > 4.0, "{color:?} {link:?}");
            }
        }
        assert_eq!(shown([255; 3], PageColor::Dark), DARK.page);
        assert_eq!(shown([0; 3], PageColor::Dark), DARK.ink);
        let [red, green, blue] = shown([200, 0, 0], PageColor::Dark);
        assert!(red > green && red > blue, "red stays red");
    }

    #[test]
    fn kept_areas_stay_as_they_were_in_every_tile() {
        let kept = |x0, x1, kind| KeptArea {
            rect: Rect::new(x0, 0.0, x1, 10.0),
            kind,
        };
        let kept = [
            kept(1.0, 2.0, Kept::Picture),
            kept(3.0, 5.0, Kept::Highlight),
            kept(6.0, 7.0, Kept::Fill),
        ];
        // Ten white pixels, but for a yellow one in the highlight.
        let mut pixels = vec![255; 40];
        pixels[3 * 4 + 2] = 0;
        let look = |color| {
            let mut bitmap = Bitmap {
                width: 10,
                height: 1,
                pixels: pixels.clone(),
            };
            let area = PixelRect {
                x: 0,
                y: 5,
                width: 10,
                height: 1,
            };
            recolor(&mut bitmap, area, 1.0, &kept, color);
            let changed: Vec<usize> = (0..10)
                .filter(|x| bitmap.pixels[x * 4..x * 4 + 4] != pixels[x * 4..x * 4 + 4])
                .collect();
            changed
        };
        assert_eq!(look(PageColor::Original), Vec::<usize>::new());
        assert_eq!(look(PageColor::Dark), [0, 2, 4, 5, 7, 8, 9]);
        assert_eq!(look(PageColor::Paper), [0, 2, 3, 4, 5, 6, 7, 8, 9]);
    }
}
