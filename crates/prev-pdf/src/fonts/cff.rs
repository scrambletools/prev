//! Empties letters of compact fonts, which hold PostScript outlines.

use std::collections::{HashMap, HashSet};

use skrifa::GlyphId;
use skrifa::raw::FontData;
use skrifa::raw::tables::postscript::{Charset, Index};

use super::names;

const CHARSET: u16 = 15;
const ENCODING: u16 = 16;
const OUTLINES: u16 = 17;
const PRIVATE: u16 = 18;
const ROUTINES: u16 = 19;
/// Operators of two bytes have a 12 before them.
const REGISTRY: u16 = 12 << 8 | 30;
const PARTS: u16 = 12 << 8 | 36;
const PART_OF: u16 = 12 << 8 | 37;
/// Those whose operands are strings: the font's names and notices.
const STRINGS: [u16; 10] = [
    0,
    1,
    2,
    3,
    4,
    12 << 8,
    12 << 8 | 21,
    12 << 8 | 22,
    REGISTRY,
    12 << 8 | 38,
];

/// An outline that draws nothing.
const EMPTY: &[u8] = &[14];

struct Entry<'a> {
    operator: u16,
    operands: Vec<i32>,
    bytes: &'a [u8],
}

fn read_dict(data: &[u8]) -> Option<Vec<Entry<'_>>> {
    let mut entries = Vec::new();
    let (mut at, mut start) = (0, 0);
    let mut operands = Vec::new();
    while let Some(first) = data.get(at) {
        let first = *first;
        let next = |offset: usize| data.get(at + offset).map(|byte| i32::from(*byte));
        at += match first {
            0..=21 => {
                let long = first == 12;
                let operator = match long {
                    true => 12 << 8 | next(1)? as u16,
                    false => first.into(),
                };
                let end = at + if long { 2 } else { 1 };
                entries.push(Entry {
                    operator,
                    operands: std::mem::take(&mut operands),
                    bytes: &data[start..end],
                });
                start = end;
                end - at
            }
            28 => {
                operands.push((next(1)? << 8 | next(2)?) as i16 as i32);
                3
            }
            29 => {
                operands.push(next(1)? << 24 | next(2)? << 16 | next(3)? << 8 | next(4)?);
                5
            }
            // A broken number, which no offset is.
            30 => {
                operands.push(0);
                let digits = data[at + 1..].iter();
                2 + digits.take_while(|byte| **byte & 0xf != 0xf).count()
            }
            32..=246 => {
                operands.push(i32::from(first) - 139);
                1
            }
            247..=250 => {
                operands.push((i32::from(first) - 247) * 256 + next(1)? + 108);
                2
            }
            251..=254 => {
                operands.push(-(i32::from(first) - 251) * 256 - next(1)? - 108);
                2
            }
            _ => return None,
        };
    }
    Some(entries)
}

/// An entry whose operands always take the same room.
fn write_entry(operator: u16, operands: &[usize]) -> Vec<u8> {
    let mut entry = Vec::new();
    for operand in operands {
        entry.push(29);
        entry.extend((*operand as u32).to_be_bytes());
    }
    if operator > 0xff {
        entry.push(12);
    }
    entry.push(operator as u8);
    entry
}

fn write_index(items: &[&[u8]]) -> Vec<u8> {
    let mut index = (items.len() as u16).to_be_bytes().to_vec();
    if items.is_empty() {
        return index;
    }
    index.push(4);
    let mut at = 1_u32;
    index.extend(at.to_be_bytes());
    for item in items {
        at += item.len() as u32;
        index.extend(at.to_be_bytes());
    }
    index.extend(items.concat());
    index
}

fn read_index(data: &[u8]) -> Option<(Vec<&[u8]>, usize)> {
    let index = Index::new(data, false).ok()?;
    let items = (0..index.count() as usize).map(|at| index.get(at).ok());
    Some((items.collect::<Option<_>>()?, index.size_in_bytes().ok()?))
}

pub(super) struct Font<'a> {
    data: &'a [u8],
    name: &'a [u8],
    top: Vec<Entry<'a>>,
    strings: Vec<&'a [u8]>,
    routines: &'a [u8],
    outlines: Vec<&'a [u8]>,
    /// What each glyph goes by: the number of its name, or of its character
    /// in a font with many.
    pub ids: Vec<u16>,
    pub is_numbered: bool,
}

impl<'a> Font<'a> {
    pub fn of(data: &'a [u8]) -> Option<Self> {
        let names = usize::from(*data.get(2)?);
        let (_, length) = read_index(data.get(names..)?)?;
        let name = &data[names..names + length];
        let mut at = names + length;
        let (tops, length) = read_index(&data[at..])?;
        at += length;
        let (strings, length) = read_index(&data[at..])?;
        at += length;
        let (_, length) = read_index(&data[at..])?;
        let top = read_dict(tops.first()?)?;
        let mut font = Self {
            data,
            name,
            top,
            strings,
            routines: &data[at..at + length],
            outlines: Vec::new(),
            ids: Vec::new(),
            is_numbered: false,
        };
        font.outlines = read_index(data.get(font.offset(OUTLINES)?..)?)?.0;
        font.is_numbered = font.entry(REGISTRY).is_some();
        let charset = font.offset(CHARSET).unwrap_or(0);
        let count = font.outlines.len() as u32;
        let charset = Charset::new(FontData::new(data), charset, count).ok()?;
        let id = |glyph| charset.string_id(GlyphId::new(glyph)).ok();
        font.ids = (0..count)
            .map(|glyph| id(glyph).map_or(0, |id| id.to_u16()))
            .collect();
        Some(font)
    }

    fn entry(&self, operator: u16) -> Option<&Entry<'a>> {
        self.top.iter().find(|entry| entry.operator == operator)
    }

    fn offset(&self, operator: u16) -> Option<usize> {
        usize::try_from(*self.entry(operator)?.operands.last()?).ok()
    }

    pub fn glyphs(&self) -> usize {
        self.outlines.len()
    }

    /// The glyph's name in a font that has names.
    pub fn glyph_name(&self, glyph: usize) -> Option<&[u8]> {
        let id = *self.ids.get(glyph)?;
        match usize::from(id).checked_sub(391) {
            Some(own) => self.strings.get(own).copied(),
            None => names::string(id).map(str::as_bytes),
        }
    }

    /// The names of the font's own codes, and which it has written out.
    fn codes(&self) -> Option<Vec<(u8, usize)>> {
        let at = self.offset(ENCODING).filter(|at| *at > 1)?;
        let format = *self.data.get(at)?;
        let count = usize::from(*self.data.get(at + 1)?);
        let mut codes = Vec::new();
        let mut end = at + 2;
        if format & 0x7f == 0 {
            let all = self.data.get(end..end + count)?;
            codes.extend(
                all.iter()
                    .enumerate()
                    .map(|(glyph, code)| (*code, glyph + 1)),
            );
            end += count;
        } else {
            let mut glyph = 1;
            for range in self.data.get(end..end + count * 2)?.as_chunks::<2>().0 {
                for code in range[0]..=range[0].saturating_add(range[1]) {
                    codes.push((code, glyph));
                    glyph += 1;
                }
            }
            end += count * 2;
        }
        if format & 0x80 != 0 {
            let more = usize::from(*self.data.get(end)?) * 3;
            for [code, high, low] in self.data.get(end + 1..end + 1 + more)?.as_chunks::<3>().0 {
                let id = u16::from_be_bytes([*high, *low]);
                if let Some(glyph) = self.ids.iter().position(|own| *own == id) {
                    codes.push((*code, glyph));
                }
            }
        }
        Some(codes)
    }

    /// The glyph each code is when nothing else says.
    pub fn encoding(&self) -> HashMap<u8, usize> {
        if let Some(codes) = self.codes() {
            return codes.into_iter().collect();
        }
        let named: HashMap<&[u8], usize> = (0..self.glyphs())
            .filter_map(|glyph| Some((self.glyph_name(glyph)?, glyph)))
            .collect();
        let glyph = |code| Some((code, *named.get(names::standard(code)?.as_bytes())?));
        (0..=255).filter_map(glyph).collect()
    }

    /// A private dictionary with its own routines after it.
    fn private(&self, entry: &Entry) -> Option<(usize, Vec<u8>)> {
        let [size, from] = entry.operands[..] else {
            return None;
        };
        let (size, from) = (usize::try_from(size).ok()?, usize::try_from(from).ok()?);
        let dict = read_dict(self.data.get(from..from.checked_add(size)?)?)?;
        let mut out = Vec::new();
        let mut routines: &[u8] = &[];
        for entry in &dict {
            if entry.operator == ROUTINES {
                let at = from + usize::try_from(*entry.operands.last()?).ok()?;
                let rest = self.data.get(at..)?;
                routines = &rest[..read_index(rest)?.1];
            } else {
                out.extend_from_slice(entry.bytes);
            }
        }
        if !routines.is_empty() {
            let at = out.len() + 6;
            out.extend(write_entry(ROUTINES, &[at]));
        }
        let length = out.len();
        out.extend_from_slice(routines);
        Some((length, out))
    }

    /// The font with only `kept` left in it. The others keep their numbers
    /// but are empty and have no name. Routines that several outlines share
    /// stay.
    pub fn trimmed(&self, kept: &HashSet<u16>) -> Option<Vec<u8>> {
        let is_kept = |glyph: usize| glyph == 0 || kept.contains(&(glyph as u16));
        let outlines: Vec<&[u8]> = self
            .outlines
            .iter()
            .enumerate()
            .map(|(glyph, outline)| if is_kept(glyph) { *outline } else { EMPTY })
            .collect();
        let mut charset = vec![0];
        for (glyph, id) in self.ids.iter().enumerate().skip(1) {
            let id = if is_kept(glyph) { *id } else { 0 };
            charset.extend(id.to_be_bytes());
        }
        let encoding = self.codes().map(|codes| {
            let count = (self.glyphs() - 1).min(255);
            let mut first = vec![0_u8; count];
            let mut more = Vec::new();
            for (code, glyph) in codes.into_iter().filter(|(_, glyph)| is_kept(*glyph)) {
                match glyph.checked_sub(1).and_then(|glyph| first.get_mut(glyph)) {
                    Some(own) if *own == 0 => *own = code,
                    _ => {
                        more.push(code);
                        more.extend(self.ids.get(glyph).copied().unwrap_or(0).to_be_bytes());
                    }
                }
            }
            let mut encoding = vec![if more.is_empty() { 0 } else { 0x80 }, count as u8];
            encoding.extend(first);
            if !more.is_empty() {
                encoding.push((more.len() / 3) as u8);
                encoding.extend(more);
            }
            encoding
        });

        // The font's parts, each with settings of its own.
        let mut parts = Vec::new();
        let mut needed = HashSet::new();
        let mut need = |entries: &[Entry]| {
            for entry in entries {
                if STRINGS.contains(&entry.operator) {
                    needed.extend(entry.operands.iter().copied());
                }
            }
        };
        need(&self.top);
        if let Some(at) = self.offset(PARTS) {
            for part in read_index(self.data.get(at..)?)?.0 {
                let part = read_dict(part)?;
                need(&part);
                parts.push(part);
            }
        }
        if !self.is_numbered {
            let ids = self.ids.iter().enumerate();
            needed.extend(
                ids.filter(|(glyph, _)| is_kept(*glyph))
                    .map(|(_, id)| i32::from(*id)),
            );
        }
        let strings: Vec<&[u8]> = self
            .strings
            .iter()
            .enumerate()
            .map(|(at, string)| match needed.contains(&(at as i32 + 391)) {
                true => *string,
                false => &[],
            })
            .collect();

        // Everything the top dictionary points at, once it is known how
        // long that is.
        let mut top_length = 0;
        for entry in &self.top {
            top_length += match entry.operator {
                CHARSET => 0,
                ENCODING if encoding.is_some() => 6,
                OUTLINES => 6,
                PRIVATE => 11,
                PARTS | PART_OF => 7,
                _ => entry.bytes.len(),
            };
        }
        // The character set is always written out.
        top_length += 6;
        let mut out = self.data.get(..usize::from(*self.data.get(2)?))?.to_vec();
        out.extend_from_slice(self.name);
        // Its index: how many, the size of offsets, two of them.
        let top_at = out.len() + 11;
        out.resize(top_at + top_length, 0);
        out.extend(write_index(&strings));
        out.extend_from_slice(self.routines);
        let mut place = |bytes: &[u8]| {
            let at = out.len();
            out.extend_from_slice(bytes);
            at
        };
        let mut top = Vec::new();
        for entry in &self.top {
            match entry.operator {
                CHARSET => {}
                ENCODING if encoding.is_some() => {
                    top.extend(write_entry(ENCODING, &[place(encoding.as_ref()?)]));
                }
                OUTLINES => top.extend(write_entry(OUTLINES, &[place(&write_index(&outlines))])),
                PRIVATE => {
                    let (length, private) = self.private(entry)?;
                    top.extend(write_entry(PRIVATE, &[length, place(&private)]));
                }
                PART_OF => {
                    let from = self.offset(PART_OF)?;
                    let table = self.data.get(from..)?;
                    let length = match table.first()? {
                        0 => 1 + self.glyphs(),
                        3 => {
                            let ranges = u16::from_be_bytes([*table.get(1)?, *table.get(2)?]);
                            5 + usize::from(ranges) * 3
                        }
                        _ => return None,
                    };
                    top.extend(write_entry(PART_OF, &[place(table.get(..length)?)]));
                }
                PARTS => {
                    let mut dicts = Vec::new();
                    for part in &parts {
                        let mut dict = Vec::new();
                        for entry in part {
                            if entry.operator == PRIVATE {
                                let (length, private) = self.private(entry)?;
                                dict.extend(write_entry(PRIVATE, &[length, place(&private)]));
                            } else {
                                dict.extend_from_slice(entry.bytes);
                            }
                        }
                        dicts.push(dict);
                    }
                    let dicts: Vec<&[u8]> = dicts.iter().map(Vec::as_slice).collect();
                    top.extend(write_entry(PARTS, &[place(&write_index(&dicts))]));
                }
                _ => top.extend_from_slice(entry.bytes),
            }
        }
        top.extend(write_entry(CHARSET, &[place(&charset)]));
        if top.len() != top_length {
            return None;
        }
        let index = write_index(&[&top]);
        out[top_at - 11..top_at + top_length].copy_from_slice(&index);
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OUTLINE: [&[u8]; 4] = [&[14], &[139, 21, 14], &[140, 21, 14], &[141, 21, 14]];

    /// Glyphs `A`, `Qown` and `B`, as codes 65, 81 and 66.
    fn named() -> Vec<u8> {
        let head = [&[1, 0, 4, 4][..], &write_index(&[b"Font"])].concat();
        let strings = write_index(&[b"Qown", b"Family"]);
        let private = [&[139, 20][..], &write_entry(ROUTINES, &[8])].concat();
        let private = [&private[..], &write_index(&[&[11]])].concat();
        let (charset, encoding) = ([0, 0, 34, 1, 135, 0, 35], [0, 3, 65, 81, 66]);
        let outlines = write_index(&OUTLINE);
        // Notice how long it is before it is known where things are.
        let top = |at: [usize; 4]| {
            [
                write_entry(3, &[392]),
                write_entry(CHARSET, &[at[0]]),
                write_entry(ENCODING, &[at[1]]),
                write_entry(OUTLINES, &[at[2]]),
                write_entry(PRIVATE, &[8, at[3]]),
            ]
            .concat()
        };
        let start = head.len() + write_index(&[&top([0; 4])]).len() + strings.len() + 2;
        let first = start + charset.len();
        let second = first + encoding.len();
        let top = top([start, first, second, second + outlines.len()]);
        let top = write_index(&[&top]);
        [
            &head[..],
            &top,
            &strings,
            &[0, 0],
            &charset,
            &encoding,
            &outlines,
            &private,
        ]
        .concat()
    }

    /// Characters 5, 7 and 9 in two parts.
    fn numbered() -> Vec<u8> {
        let head = [&[1, 0, 4, 4][..], &write_index(&[b"Font"])].concat();
        let strings = write_index(&[b"Adobe", b"Identity"]);
        let charset = [0, 0, 5, 0, 7, 0, 9];
        let part_of = [3, 0, 2, 0, 0, 0, 0, 2, 1, 0, 4];
        let outlines = write_index(&OUTLINE);
        let private = [139, 20];
        let parts = |at: usize| {
            let part = write_entry(PRIVATE, &[2, at]);
            write_index(&[&part, &part])
        };
        let top = |at: [usize; 4]| {
            [
                write_entry(REGISTRY, &[391, 392, 0]),
                write_entry(CHARSET, &[at[0]]),
                write_entry(PART_OF, &[at[1]]),
                write_entry(OUTLINES, &[at[2]]),
                write_entry(PARTS, &[at[3]]),
            ]
            .concat()
        };
        let start = head.len() + write_index(&[&top([0; 4])]).len() + strings.len() + 2;
        let first = start + charset.len();
        let second = first + part_of.len();
        let third = second + outlines.len();
        let top = write_index(&[&top([start, first, second, third])]);
        let parts = parts(third + parts(0).len());
        let bodies = [&charset[..], &part_of, &outlines, &parts, &private].concat();
        [&head[..], &top, &strings, &[0, 0], &bodies].concat()
    }

    #[test]
    fn letters_lose_their_outline_and_name() {
        let data = named();
        let font = Font::of(&data).unwrap();
        assert_eq!(font.glyph_name(2), Some(&b"Qown"[..]));
        assert_eq!(font.encoding(), HashMap::from([(65, 1), (81, 2), (66, 3)]));
        let trimmed = font.trimmed(&HashSet::from([1, 3])).unwrap();
        assert!(find(&data, b"Qown") && !find(&trimmed, b"Qown"));
        assert!(find(&trimmed, b"Family"));
        let small = Font::of(&trimmed).unwrap();
        assert_eq!(small.outlines, [OUTLINE[0], OUTLINE[1], EMPTY, OUTLINE[3]]);
        assert_eq!(small.ids, [0, 34, 0, 35]);
        let codes = small.encoding();
        assert_eq!(
            (codes.get(&65), codes.get(&81), codes.get(&66)),
            (Some(&1), None, Some(&3))
        );
        // The routines are still where the letters look for them.
        let (length, private) = small.private(small.entry(PRIVATE).unwrap()).unwrap();
        assert_eq!(read_index(&private[length..]).unwrap().0, [&[11]]);
        // Once more, there is nothing left to take out.
        assert_eq!(small.trimmed(&HashSet::from([1, 3])).unwrap(), trimmed);
    }

    #[test]
    fn fonts_with_many_letters_keep_their_parts() {
        let data = numbered();
        let font = Font::of(&data).unwrap();
        assert!(font.is_numbered);
        assert_eq!(font.ids, [0, 5, 7, 9]);
        let trimmed = font.trimmed(&HashSet::from([3])).unwrap();
        let small = Font::of(&trimmed).unwrap();
        assert_eq!(small.ids, [0, 0, 0, 9]);
        assert_eq!(small.outlines, [OUTLINE[0], EMPTY, EMPTY, OUTLINE[3]]);
        let part_of = small.offset(PART_OF).unwrap();
        assert_eq!(trimmed[part_of..][..11], [3, 0, 2, 0, 0, 0, 0, 2, 1, 0, 4]);
        let parts = read_index(&trimmed[small.offset(PARTS).unwrap()..])
            .unwrap()
            .0;
        assert_eq!(parts.len(), 2);
        for part in parts {
            let part = read_dict(part).unwrap();
            assert_eq!(small.private(&part[0]).unwrap().1, [139, 20]);
        }
    }

    #[test]
    fn broken_fonts_are_refused() {
        for data in [named(), numbered()] {
            for length in 0..data.len() {
                if let Some(font) = Font::of(&data[..length]) {
                    let _ = font.trimmed(&HashSet::from([1]));
                    font.encoding();
                }
            }
        }
    }

    fn find(data: &[u8], what: &[u8]) -> bool {
        data.windows(what.len()).any(|at| at == what)
    }
}
