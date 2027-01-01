//! The standard fonts as PDFium draws them, as font files an editor can type in.

use std::collections::{BTreeMap, HashMap, HashSet};

use skrifa::attribute::Style;
use skrifa::instance::{LocationRef, Size};
use skrifa::raw::{FileRef, TableProvider};
use skrifa::{FontRef, MetadataProvider, Tag};

use super::truetype::{Map, assemble, write_maps};
use super::{cff, names};
use crate::annotation::Font;
use crate::measure;
use crate::object::Pdf;
use crate::typeset::{standard_font, standard_name, standard_widths};

/// Where [`faces`] have their lines, in sizes: a line 1.2 sizes high has its baseline at 0.8, as on the page.
const ASCENT: i16 = 800;
const DESCENT: i16 = 400;

const TRUETYPE: u32 = 0x0001_0000;
const OPENTYPE: u32 = u32::from_be_bytes(*b"OTTO");

pub fn family(font: Font) -> &'static str {
    match font {
        Font::Helvetica => "prev page Helvetica",
        Font::Times => "prev page Times",
        Font::Courier => "prev page Courier",
    }
}

/// Every style of every standard font, or none where PDFium draws one with something else than its own.
pub fn faces() -> Option<Vec<Vec<u8>>> {
    let mut faces = Vec::new();
    for font in [Font::Helvetica, Font::Times, Font::Courier] {
        for (bold, italic) in [(false, false), (true, false), (false, true), (true, true)] {
            let name = standard_name(font, bold, italic);
            let data = measure::font_file(&Pdf::new().parse(&standard_font(name))).ok()?;
            let widths = standard_widths(name);
            let face = Face {
                family: family(font),
                bold,
                italic,
            };
            faces.push(match data.first() {
                Some(1) if data.get(1) == Some(&0) && data.get(2) == Some(&4) => {
                    face.wrapped(&data, &widths)?
                }
                _ => face.renamed(&data, &widths)?,
            });
        }
    }
    Some(faces)
}

fn shorts(values: &[i16]) -> Vec<u8> {
    values
        .iter()
        .flat_map(|value| value.to_be_bytes())
        .collect()
}

struct Face {
    family: &'static str,
    bold: bool,
    italic: bool,
}

impl Face {
    /// A bare compact font in an OpenType file, with the widths of its Windows codes.
    fn wrapped(&self, data: &[u8], widths: &[f32]) -> Option<Vec<u8>> {
        let font = cff::Font::of(data)?;
        let count = u16::try_from(font.glyphs()).ok()?;
        let named: HashMap<&[u8], u16> = (0..count)
            .filter_map(|glyph| Some((font.glyph_name(glyph.into())?, glyph)))
            .collect();
        let mut advances = vec![0_i16; count.into()];
        let mut glyphs = BTreeMap::new();
        for code in 0x20..=0xff_u8 {
            let name = match code {
                0xa0 => "space",
                0xad => "hyphen",
                _ => match names::windows(code) {
                    Some(name) => name,
                    None => continue,
                },
            };
            if let Some(glyph) = named.get(name.as_bytes()) {
                let width = (widths.get(usize::from(code))? * 1000.0).round() as i16;
                advances[usize::from(*glyph)] = width;
                glyphs
                    .entry(names::windows_character(code))
                    .or_insert(*glyph);
            }
        }
        glyphs.get(&'A'.into())?;
        let widest = advances.iter().copied().max()?;
        let slant = if self.italic { -12 } else { 0 };
        let style = i16::from(self.bold) | i16::from(self.italic) << 1;

        let mut head = shorts(&[1, 0, 1, 0, 0, 0, 0x5f0f, 0x3cf5, 0, 1000]);
        head.extend([0; 16]);
        head.extend(shorts(&[-300, -400, 1400, 1100, style, 8, 2, 0, 0]));
        let mut across = shorts(&[1, 0, ASCENT, -DESCENT, 0, widest, 0, 0, widest, 1]);
        across.extend([0; 14]);
        across.extend(count.to_be_bytes());
        let mut most = vec![0, 0, 0x50, 0];
        most.extend(count.to_be_bytes());
        let mut post = shorts(&[3, 0, slant, 0, -100, 50]);
        post.extend([0; 20]);

        let map = Map {
            platform: 3,
            encoding: 1,
            glyphs,
        };
        let kept: HashSet<u16> = (0..count).collect();
        let tables = BTreeMap::from([
            (*b"CFF ", data.to_vec()),
            (*b"OS/2", self.metrics(1000)),
            (*b"cmap", write_maps(&[map], &kept)),
            (*b"head", head),
            (*b"hhea", across),
            (
                *b"hmtx",
                advances
                    .iter()
                    .flat_map(|advance| shorts(&[*advance, 0]))
                    .collect(),
            ),
            (*b"maxp", most),
            (*b"name", self.names()),
            (*b"post", post),
        ]);
        Some(assemble(OPENTYPE, &tables))
    }

    /// The system's font PDFium took, by the name and lines of this face and without kerning, as the page has none.
    fn renamed(&self, data: &[u8], widths: &[f32]) -> Option<Vec<u8>> {
        let as_wide = |font: &FontRef| {
            let glyphs = font.glyph_metrics(Size::new(1.0), LocationRef::default());
            (b'0'..=b'z').all(|code| {
                let glyph = font.charmap().map(code);
                let width = glyph.and_then(|glyph| glyphs.advance_width(glyph));
                width.is_some_and(|width| (width - widths[usize::from(code)]).abs() < 0.003)
            })
        };
        let in_style = |font: &FontRef| {
            let looks = font.attributes();
            self.italic == (looks.style != Style::Normal)
                && self.bold == (looks.weight.value() >= 600.0)
        };
        let fonts: Vec<FontRef> = FileRef::new(data).ok()?.fonts().flatten().collect();
        let font = match &fonts[..] {
            [font] => Some(font),
            all => all.iter().find(|font| in_style(font)),
        };
        let font = font.filter(|font| as_wide(font))?;
        let units = font.head().ok()?.units_per_em();
        let mut glyphs = BTreeMap::new();
        for code in 0x20..=0xff_u8 {
            let character = names::windows_character(code);
            if names::windows(code).is_some()
                && let Some(glyph) = font.charmap().map(character)
            {
                glyphs.insert(character, u16::try_from(glyph.to_u32()).ok()?);
            }
        }
        let count = font.maxp().ok()?.num_glyphs();
        let map = Map {
            platform: 3,
            encoding: 1,
            glyphs,
        };
        let scaled = |value: i16| (i32::from(value) * i32::from(units) / 1000) as i16;
        let mut across = font.table_data(Tag::new(b"hhea"))?.as_bytes().to_vec();
        across
            .get_mut(4..10)?
            .copy_from_slice(&shorts(&[scaled(ASCENT), -scaled(DESCENT), 0]));
        let mut tables = BTreeMap::from([
            (*b"OS/2", self.metrics(units)),
            (*b"cmap", write_maps(&[map], &(0..count).collect())),
            (*b"hhea", across),
            (*b"name", self.names()),
        ]);
        for tag in [
            b"CFF ", b"cvt ", b"fpgm", b"gasp", b"glyf", b"head", b"hmtx", b"loca", b"maxp",
            b"post", b"prep",
        ] {
            if let Some(table) = font.table_data(Tag::new(tag)) {
                tables.insert(*tag, table.as_bytes().to_vec());
            }
        }
        let kind = match tables.contains_key(b"CFF ") {
            true => OPENTYPE,
            false => TRUETYPE,
        };
        Some(assemble(kind, &tables))
    }

    fn metrics(&self, units: u16) -> Vec<u8> {
        let scaled = |value: i16| (i32::from(value) * i32::from(units) / 1000) as i16;
        // Regular has bit 6, bold bit 5, italic bit 0, and bit 7 takes the typographic heights.
        let chosen = 1 << 7
            | match (self.bold, self.italic) {
                (false, false) => 1 << 6,
                (bold, italic) => i16::from(bold) << 5 | i16::from(italic),
            };
        let weight = if self.bold { 700 } else { 400 };
        let (ascent, descent) = (scaled(ASCENT), scaled(DESCENT));
        let mut metrics = shorts(&[4, scaled(500), weight, 5, 0]);
        metrics.extend([0; 20 + 2 + 10 + 16 + 4]);
        metrics.extend(shorts(&[
            chosen, 0x20, 0x2122, ascent, -descent, 0, ascent, descent,
        ]));
        metrics.extend([0; 8]);
        metrics.extend(shorts(&[scaled(500), scaled(700), 0, 0x20, 1]));
        metrics
    }

    fn names(&self) -> Vec<u8> {
        let style = match (self.bold, self.italic) {
            (false, false) => "Regular",
            (true, false) => "Bold",
            (false, true) => "Italic",
            (true, true) => "Bold Italic",
        };
        let full = format!("{} {style}", self.family);
        let plain = full.replace(' ', "");
        let texts = [(1, self.family), (2, style), (4, &full), (6, &plain)];
        let mut listed = shorts(&[0, texts.len() as i16, 6 + 12 * texts.len() as i16]);
        let mut letters = Vec::new();
        for (id, text) in texts {
            let wide: Vec<u8> = text.encode_utf16().flat_map(u16::to_be_bytes).collect();
            let (long, at) = (wide.len() as i16, letters.len() as i16);
            listed.extend(shorts(&[3, 1, 0x409, id, long, at]));
            letters.extend(wide);
        }
        listed.extend(letters);
        listed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_standard_fonts_become_files() {
        let faces = faces().expect("every face");
        assert_eq!(faces.len(), 12);
        for data in faces {
            let font = FontRef::new(&data).unwrap();
            let glyphs = font.glyph_metrics(Size::new(1.0), LocationRef::default());
            for letter in ['A', 'g', ' ', 'é', '€', '\u{a0}'] {
                let glyph = font.charmap().map(letter).expect("a glyph");
                assert!(glyphs.advance_width(glyph).unwrap() > 0.1, "{letter}");
                let drawn = font.outline_glyphs().get(glyph).is_some();
                assert!(drawn, "{letter}");
            }
            let lines = font.metrics(Size::new(1.0), LocationRef::default());
            assert!((lines.ascent - 0.8).abs() < 0.001 && (lines.descent + 0.4).abs() < 0.001);
        }
    }

    #[test]
    fn a_systems_font_becomes_a_page_font() {
        let face = Face {
            family: "renamed",
            bold: true,
            italic: false,
        };
        let data = &faces().expect("every face")[1];
        let widths = standard_widths(standard_name(Font::Helvetica, true, false));
        let renamed = face.renamed(data, &widths).expect("a face");
        let font = FontRef::new(&renamed).unwrap();
        let glyph = font.charmap().map('g').expect("a glyph");
        assert!(font.outline_glyphs().get(glyph).is_some());
        assert!(face.renamed(data, &[0.1; 256]).is_none());
    }
}
