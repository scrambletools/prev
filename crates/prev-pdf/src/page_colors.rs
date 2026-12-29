//! The colors a page is shown in: its own, dark on warm paper, or light on
//! a dark page. Only for the screen; what is saved, printed or exported
//! never comes through here.
//!
//! Every color gets another that is as much lighter or darker than its
//! neighbors as it was, so what could be read still can. Areas that keep
//! their own colors, such as pictures, come from the page's display.

use std::sync::OnceLock;

use crate::annotation::{Annotation, Kind, Rgb, TextMarkup};
use crate::engine::Bitmap;

/// What the page looks like on the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PageColors {
    #[default]
    Original,
    /// Dark on warm paper.
    Paper,
    /// Light on dark.
    Dark,
}

/// What white and black become on paper.
const PAPER: [u8; 3] = [0xf6, 0xed, 0xda];
const INK: [u8; 3] = [0x2f, 0x27, 0x1d];
/// Above 1 colors between them come out darker, as the paper is darker
/// than white.
const PAPER_CURVE: f32 = 1.3;

/// How light white and black are on a dark page, from 0 to 1.
const DARK_PAGE: f32 = 0.24;
const DARK_INK: f32 = 0.93;
/// Above 1 colors between them come out lighter, or red and blue would be
/// hard to read on the dark page.
const DARK_CURVE: f32 = 1.75;

/// How colorful a color must be to count as strong. Pale tints are not:
/// they go with the page.
const STRONG: f32 = 0.07;

impl PageColors {
    /// What `color` becomes, where the page does not keep its own.
    pub fn shown(self, color: Rgb) -> Rgb {
        let byte = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
        let [red, green, blue] =
            self.shown_bytes([byte(color.red), byte(color.green), byte(color.blue)]);
        Rgb::from_rgb8(red, green, blue)
    }

    /// Whether `annotation` keeps its own colors, with what is under it: a
    /// highlight, or a box filled with a strong color.
    pub fn keeps(self, annotation: &Annotation) -> bool {
        let byte = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
        let style = &annotation.style;
        let filled = match &annotation.kind {
            Kind::Markup {
                style: TextMarkup::Highlight,
                ..
            } => style.color,
            Kind::Square | Kind::Circle | Kind::Polygon(_) | Kind::FreeText => style.fill,
            _ => None,
        };
        self == Self::Original
            || filled.is_some_and(|fill| {
                is_strong(
                    [byte(fill.red), byte(fill.green), byte(fill.blue)],
                    byte(style.opacity),
                )
            })
    }

    fn shown_bytes(self, color: [u8; 3]) -> [u8; 3] {
        match self {
            Self::Original => color,
            Self::Paper => {
                let tables = paper();
                [0, 1, 2].map(|channel| tables[channel][usize::from(color[channel])])
            }
            Self::Dark => dark().shown(color),
        }
    }

    /// Gives `bitmap` these colors, but for what is kept: `kept` has 255
    /// for a pixel that stays as it is, 0 for one that changes, and values
    /// between at the edges.
    pub fn apply(self, bitmap: &mut Bitmap, kept: Option<&[u8]>) {
        if self == Self::Original {
            return;
        }
        // Most pixels are the same as the one before them.
        let mut last = ([255; 3], self.shown_bytes([255; 3]));
        for (index, pixel) in bitmap.pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let kept = kept.map_or(0, |kept| kept[index]);
            if kept == 255 {
                continue;
            }
            let color = [pixel[0], pixel[1], pixel[2]];
            if color != last.0 {
                last = (color, self.shown_bytes(color));
            }
            for channel in 0..3 {
                pixel[channel] = match kept {
                    0 => last.1[channel],
                    _ => mix(last.1[channel], color[channel], f32::from(kept) / 255.0),
                };
            }
        }
    }
}

fn mix(from: u8, to: u8, part: f32) -> u8 {
    (f32::from(from) + (f32::from(to) - f32::from(from)) * part).round() as u8
}

/// Whether `color`, as opaque as `alpha` over white paper, is a strong one.
pub(crate) fn is_strong(color: [u8; 3], alpha: u8) -> bool {
    colorfulness(color.map(|value| mix(255, value, f32::from(alpha) / 255.0))) > STRONG
}

/// How far a color is from gray, at most about 0.32.
pub(crate) fn colorfulness(color: [u8; 3]) -> f32 {
    let [_, a, b] = to_lab(color.map(linear));
    a.hypot(b)
}

/// How light a color looks, from 0 to 1.
pub(crate) fn lightness(color: [u8; 3]) -> f32 {
    to_lab(color.map(linear))[0]
}

fn paper() -> &'static [[u8; 256]; 3] {
    static TABLES: OnceLock<[[u8; 256]; 3]> = OnceLock::new();
    TABLES.get_or_init(|| {
        [0, 1, 2].map(|channel| {
            std::array::from_fn(|value| {
                mix(
                    INK[channel],
                    PAPER[channel],
                    (value as f32 / 255.0).powf(PAPER_CURVE),
                )
            })
        })
    })
}

/// Colors on a dark page, worked out beforehand for some, with the others
/// between them.
struct Dark {
    grays: [u8; 256],
    grid: Vec<[f32; 3]>,
}

/// Steps of each channel in the grid.
const STEPS: usize = 32;

fn dark() -> &'static Dark {
    static DARK: OnceLock<Dark> = OnceLock::new();
    DARK.get_or_init(|| {
        let side = STEPS + 1;
        let value = |step: usize| step as f32 / STEPS as f32;
        Dark {
            grays: std::array::from_fn(|gray| on_dark([gray as f32 / 255.0; 3])[0].round() as u8),
            grid: (0..side * side * side)
                .map(|index| {
                    on_dark([
                        value(index / side / side),
                        value(index / side % side),
                        value(index % side),
                    ])
                })
                .collect(),
        }
    })
}

impl Dark {
    fn shown(&self, [red, green, blue]: [u8; 3]) -> [u8; 3] {
        if red == green && green == blue {
            return [self.grays[usize::from(red)]; 3];
        }
        let place = |value: u8| {
            let place = f32::from(value) / 255.0 * STEPS as f32;
            let step = (place as usize).min(STEPS - 1);
            (step, place - step as f32)
        };
        let places = [place(red), place(green), place(blue)];
        let mut sum = [0.0; 3];
        for corner in 0..8 {
            let mut index = 0;
            let mut weight = 1.0;
            for (channel, (step, part)) in places.into_iter().enumerate() {
                let far = corner >> channel & 1;
                index = index * (STEPS + 1) + step + far;
                weight *= if far == 1 { part } else { 1.0 - part };
            }
            for (sum, value) in sum.iter_mut().zip(self.grid[index]) {
                *sum += value * weight;
            }
        }
        sum.map(|value| value.round() as u8)
    }
}

/// `color`, from 0 to 1, on a dark page, from 0 to 255: as light as it was
/// dark, of the same hue.
fn on_dark(color: [f32; 3]) -> [f32; 3] {
    let [light, a, b] = to_lab(color.map(to_linear));
    let light = DARK_INK - (DARK_INK - DARK_PAGE) * light.clamp(0.0, 1.0).powf(DARK_CURVE);
    // As colorful as the screen can show at that lightness.
    let (mut low, mut high) = (0.0, 1.0);
    let fits = |part: f32| {
        from_lab([light, a * part, b * part])
            .iter()
            .all(|value| (-0.0005..=1.0005).contains(value))
    };
    if fits(high) {
        low = high;
    }
    while high - low > 0.01 {
        let middle = (low + high) / 2.0;
        if fits(middle) {
            low = middle;
        } else {
            high = middle;
        }
    }
    from_lab([light, a * low, b * low]).map(|value| from_linear(value) * 255.0)
}

fn linear(value: u8) -> f32 {
    to_linear(f32::from(value) / 255.0)
}

fn to_linear(value: f32) -> f32 {
    if value <= 0.040_45 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

fn from_linear(value: f32) -> f32 {
    let value = value.clamp(0.0, 1.0);
    if value <= 0.003_130_8 {
        value * 12.92
    } else {
        1.055 * value.powf(1.0 / 2.4) - 0.055
    }
}

/// Oklab, whose lightness is as people see it:
/// <https://bottosson.github.io/posts/oklab/>.
fn to_lab([red, green, blue]: [f32; 3]) -> [f32; 3] {
    let l = (0.412_221_46 * red + 0.536_332_55 * green + 0.051_445_995 * blue).cbrt();
    let m = (0.211_903_5 * red + 0.680_699_5 * green + 0.107_396_96 * blue).cbrt();
    let s = (0.088_302_46 * red + 0.281_718_85 * green + 0.629_978_7 * blue).cbrt();
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

fn from_lab([light, a, b]: [f32; 3]) -> [f32; 3] {
    let l = (light + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let m = (light - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let s = (light - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    [
        4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
        -1.268_438 * l + 2.609_757_4 * m - 0.341_319_4 * s,
        -0.004_196_086 * l - 0.703_418_6 * m + 1.707_614_7 * s,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How well one color reads on another, from 1 to 21.
    fn contrast(one: [u8; 3], other: [u8; 3]) -> f32 {
        let light = |color: [u8; 3]| {
            let [red, green, blue] = color.map(linear);
            0.2126 * red + 0.7152 * green + 0.0722 * blue + 0.05
        };
        let (one, other) = (light(one), light(other));
        one.max(other) / one.min(other)
    }

    #[test]
    fn what_reads_on_white_reads_on_every_page() {
        for colors in [PageColors::Paper, PageColors::Dark] {
            let page = colors.shown_bytes([255; 3]);
            assert!(contrast(colors.shown_bytes([0; 3]), page) > 11.0);
            for index in 0..512 {
                let color = [index >> 6, index >> 3 & 7, index & 7].map(|part| (part * 36) as u8);
                if contrast(color, [255; 3]) >= 4.5 {
                    let found = contrast(colors.shown_bytes(color), page);
                    assert!(found > 4.0, "{color:?} on {colors:?}: {found}");
                }
            }
        }
    }

    #[test]
    fn a_dark_page_is_dark_and_paper_is_warm() {
        let [red, green, blue] = PageColors::Dark.shown_bytes([255; 3]);
        assert!(red < 48 && red == green && green == blue);
        let [red, green, blue] = PageColors::Paper.shown_bytes([255; 3]);
        assert!(red > green && green > blue && blue > 200);
    }

    #[test]
    fn colors_keep_their_hue() {
        for color in [[200, 30, 30], [30, 60, 200], [20, 120, 40]] {
            for colors in [PageColors::Paper, PageColors::Dark] {
                let shown = colors.shown_bytes(color);
                let largest = |color: [u8; 3]| (0..3).max_by_key(|&channel| color[channel]);
                assert_eq!(largest(shown), largest(color), "{color:?} is {shown:?}");
            }
        }
    }

    #[test]
    fn kept_pixels_stay() {
        let pixels = vec![255, 255, 255, 255, 0, 90, 200, 255, 0, 0, 0, 255];
        let mut bitmap = Bitmap {
            width: 3,
            height: 1,
            pixels: pixels.clone(),
        };
        PageColors::Dark.apply(&mut bitmap, Some(&[0, 255, 0]));
        assert!(bitmap.pixels[0] < 48);
        assert_eq!(bitmap.pixels[4..8], pixels[4..8]);
        assert!(bitmap.pixels[8] > 200);
        bitmap.pixels.clone_from(&pixels);
        PageColors::Original.apply(&mut bitmap, None);
        assert_eq!(bitmap.pixels, pixels);
    }

    #[test]
    fn tints_are_not_strong() {
        for strong in [[0x21, 0x63, 0x3f], [0xff, 0xee, 0x00], [0, 0x33, 0x66]] {
            assert!(is_strong(strong, 255), "{strong:?}");
        }
        for pale in [[0xe3, 0xf2, 0xfd], [0xf5, 0xf0, 0xe0], [0; 3], [128; 3]] {
            assert!(!is_strong(pale, 255), "{pale:?}");
        }
        assert!(!is_strong([255, 0, 0], 20));
    }
}
