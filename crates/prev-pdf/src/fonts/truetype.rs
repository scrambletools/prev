//! Empties letters of TrueType and OpenType fonts.

use std::collections::{BTreeMap, HashSet};

use skrifa::raw::tables::post::DEFAULT_GLYPH_NAMES;

use super::cff;

fn u16_at(data: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(*data.get(at..)?.first_chunk()?))
}

fn u32_at(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(*data.get(at..)?.first_chunk()?))
}

/// Which glyph each code of a character map is.
pub(super) struct Map {
    pub platform: u16,
    pub encoding: u16,
    pub glyphs: BTreeMap<u32, u16>,
}

pub(super) struct Font<'a> {
    kind: u32,
    tables: BTreeMap<[u8; 4], &'a [u8]>,
    pub glyphs: u16,
}

/// Tables that are drawn with but do not name letters.
const KEPT: [&[u8; 4]; 8] = [
    b"cvt ", b"fpgm", b"prep", b"head", b"hhea", b"maxp", b"vhea", b"gasp",
];

impl<'a> Font<'a> {
    pub fn of(data: &'a [u8]) -> Option<Self> {
        let kind = u32_at(data, 0)?;
        if !matches!(kind, 0x0001_0000 | 0x7472_7565 | 0x4f54_544f) {
            return None;
        }
        let mut tables = BTreeMap::new();
        for entry in 0..usize::from(u16_at(data, 4)?) {
            let entry = 12 + entry * 16;
            let tag = *data.get(entry..)?.first_chunk::<4>()?;
            let (from, length) = (u32_at(data, entry + 8)?, u32_at(data, entry + 12)?);
            let from = from as usize;
            // Some say a last table is longer than the file.
            let to = from.checked_add(length as usize)?.min(data.len());
            tables.insert(tag, data.get(from..to)?);
        }
        let glyphs = u16_at(tables.get(b"maxp")?, 4)?;
        Some(Self {
            kind,
            tables,
            glyphs,
        })
    }

    /// The compact font in an OpenType one.
    pub fn compact(&self) -> Option<&'a [u8]> {
        self.tables.get(b"CFF ").copied()
    }

    pub fn maps(&self) -> Vec<Map> {
        let Some(table) = self.tables.get(b"cmap") else {
            return Vec::new();
        };
        let count = u16_at(table, 2).unwrap_or(0);
        let map = |entry: u16| {
            let entry = 4 + usize::from(entry) * 8;
            let from = u32_at(table, entry + 4)? as usize;
            Some(Map {
                platform: u16_at(table, entry)?,
                encoding: u16_at(table, entry + 2)?,
                glyphs: read_map(table.get(from..)?).unwrap_or_default(),
            })
        };
        (0..count).filter_map(map).collect()
    }

    /// The glyphs' names, in order.
    pub fn names(&self) -> Vec<Vec<u8>> {
        let read = || {
            let table = self.tables.get(b"post")?;
            if u32_at(table, 0)? != 0x0002_0000 {
                return None;
            }
            let count = usize::from(u16_at(table, 32)?);
            let mut strings = Vec::new();
            let mut rest = table.get(34 + count * 2..)?;
            while let Some((length, after)) = rest.split_first() {
                let Some((name, after)) = after.split_at_checked(usize::from(*length)) else {
                    break;
                };
                strings.push(name);
                rest = after;
            }
            let name = |glyph: usize| -> Option<Vec<u8>> {
                let index = usize::from(u16_at(table, 34 + glyph * 2)?);
                Some(match DEFAULT_GLYPH_NAMES.get(index) {
                    Some(name) => name.as_bytes().to_vec(),
                    None => strings.get(index - 258)?.to_vec(),
                })
            };
            Some(
                (0..count)
                    .map(|glyph| name(glyph).unwrap_or_default())
                    .collect(),
            )
        };
        read().unwrap_or_default()
    }

    fn outline(&self, glyph: u16) -> Option<&'a [u8]> {
        let (outlines, places) = (self.tables.get(b"glyf")?, self.tables.get(b"loca")?);
        let long = u16_at(self.tables.get(b"head")?, 50)? != 0;
        let place = |index: usize| match long {
            true => u32_at(places, index * 4).map(|at| at as usize),
            false => u16_at(places, index * 2).map(|at| usize::from(at) * 2),
        };
        let (from, to) = (place(glyph.into())?, place(usize::from(glyph) + 1)?);
        outlines.get(from..to.min(outlines.len()))
    }

    /// The glyphs that one is put together from.
    fn parts(&self, glyph: u16) -> Vec<u16> {
        let mut parts = Vec::new();
        let Some(outline) = self.outline(glyph) else {
            return parts;
        };
        if u16_at(outline, 0).is_none_or(|contours| contours < 0x8000) {
            return parts;
        }
        let mut at = 10;
        while let (Some(flags), Some(part)) = (u16_at(outline, at), u16_at(outline, at + 2)) {
            parts.push(part);
            at += if flags & 1 != 0 { 8 } else { 6 };
            at += match flags {
                _ if flags & 0x08 != 0 => 2,
                _ if flags & 0x40 != 0 => 4,
                _ if flags & 0x80 != 0 => 8,
                _ => 0,
            };
            if flags & 0x20 == 0 {
                break;
            }
        }
        parts
    }

    /// The font with only `kept` left in it. The others keep their numbers
    /// but are empty.
    pub fn trimmed(&self, kept: &HashSet<u16>) -> Option<Vec<u8>> {
        let mut kept = kept.clone();
        kept.insert(0);
        let mut waiting: Vec<u16> = kept.iter().copied().collect();
        while let Some(glyph) = waiting.pop() {
            for part in self.parts(glyph) {
                if kept.insert(part) {
                    waiting.push(part);
                }
            }
        }
        let mut tables: BTreeMap<[u8; 4], Vec<u8>> = BTreeMap::new();
        for tag in KEPT {
            if let Some(table) = self.tables.get(tag) {
                tables.insert(*tag, table.to_vec());
            }
        }
        if let Some(compact) = self.compact() {
            tables.insert(*b"CFF ", cff::Font::of(compact)?.trimmed(&kept)?);
        } else {
            let mut outlines = Vec::new();
            let mut places = vec![0; 4];
            for glyph in 0..self.glyphs {
                if kept.contains(&glyph) {
                    outlines.extend_from_slice(self.outline(glyph).unwrap_or_default());
                    outlines.resize(outlines.len().next_multiple_of(4), 0);
                }
                places.extend((outlines.len() as u32).to_be_bytes());
            }
            tables.insert(*b"glyf", outlines);
            tables.insert(*b"loca", places);
            // Its places are written in four bytes each.
            *tables.get_mut(b"head")?.get_mut(51)? = 1;
        }
        for (metrics, counted) in [(b"hmtx", b"hhea"), (b"vmtx", b"vhea")] {
            let (Some(table), Some(counted)) = (self.tables.get(metrics), self.tables.get(counted))
            else {
                continue;
            };
            let wide = u16_at(counted, 34)?;
            let mut table = table.to_vec();
            // The last width counts for all glyphs after it.
            let shared = (wide..self.glyphs).any(|glyph| kept.contains(&glyph));
            for glyph in (0..self.glyphs).filter(|glyph| !kept.contains(glyph)) {
                let (from, to) = match glyph < wide {
                    true => (usize::from(glyph) * 4, usize::from(glyph) * 4 + 4),
                    false => {
                        let from = usize::from(wide) * 2 + usize::from(glyph) * 2;
                        (from, from + 2)
                    }
                };
                let from = if shared && glyph + 1 == wide {
                    from + 2
                } else {
                    from
                };
                if let Some(entry) = table.get_mut(from..to) {
                    entry.fill(0);
                }
            }
            tables.insert(*metrics, table);
        }
        if self.tables.contains_key(b"cmap") {
            tables.insert(*b"cmap", write_maps(&self.maps(), &kept));
        }
        if let Some(post) = self.tables.get(b"post") {
            tables.insert(*b"post", self.write_names(post, &kept)?);
        }
        Some(assemble(self.kind, &tables))
    }

    fn write_names(&self, post: &[u8], kept: &HashSet<u16>) -> Option<Vec<u8>> {
        let mut table = post.get(..32)?.to_vec();
        let names = self.names();
        if names.is_empty() {
            // Without names, or with the standard ones.
            return Some(table);
        }
        table.extend((names.len() as u16).to_be_bytes());
        let mut strings = Vec::new();
        let mut count = 258_u16;
        for (glyph, name) in names.iter().enumerate() {
            let standard = DEFAULT_GLYPH_NAMES
                .iter()
                .position(|known| known.as_bytes() == name);
            let index = match standard {
                _ if !kept.contains(&(glyph as u16)) => 0,
                Some(standard) => standard as u16,
                None => {
                    strings.push(name.len() as u8);
                    strings.extend_from_slice(name);
                    count += 1;
                    count - 1
                }
            };
            table.extend(index.to_be_bytes());
        }
        table.extend(strings);
        Some(table)
    }
}

fn read_map(table: &[u8]) -> Option<BTreeMap<u32, u16>> {
    let mut glyphs = BTreeMap::new();
    let mut put = |code: u32, glyph: u16| {
        if glyph != 0 {
            glyphs.insert(code, glyph);
        }
    };
    match u16_at(table, 0)? {
        0 => {
            for (code, glyph) in table.get(6..262)?.iter().enumerate() {
                put(code as u32, (*glyph).into());
            }
        }
        4 => {
            let twice = usize::from(u16_at(table, 6)?);
            for segment in 0..twice / 2 {
                let at = 14 + segment * 2;
                let end = u16_at(table, at)?;
                let start = u16_at(table, at + 2 + twice)?;
                let delta = u16_at(table, at + 2 + twice * 2)?;
                let place = at + 2 + twice * 3;
                let offset = usize::from(u16_at(table, place)?);
                for code in start..=end {
                    let glyph = match offset {
                        0 => code.wrapping_add(delta),
                        _ => {
                            let at = place + offset + usize::from(code - start) * 2;
                            match u16_at(table, at) {
                                None | Some(0) => 0,
                                Some(glyph) => glyph.wrapping_add(delta),
                            }
                        }
                    };
                    if code != 0xffff {
                        put(code.into(), glyph);
                    }
                }
            }
        }
        6 => {
            let first = u16_at(table, 6)?;
            for offset in 0..u16_at(table, 8)? {
                let glyph = u16_at(table, 10 + usize::from(offset) * 2)?;
                put(u32::from(first) + u32::from(offset), glyph);
            }
        }
        12 => {
            for group in 0..u32_at(table, 12)?.min(0xffff) as usize {
                let at = 16 + group * 12;
                let (first, last) = (u32_at(table, at)?, u32_at(table, at + 4)?);
                let glyph = u32_at(table, at + 8)?;
                for offset in 0..=last.checked_sub(first)?.min(0xffff) {
                    put(first + offset, (glyph + offset) as u16);
                }
            }
        }
        _ => return None,
    }
    Some(glyphs)
}

pub(super) fn write_maps(maps: &[Map], kept: &HashSet<u16>) -> Vec<u8> {
    let mut table = Vec::from([0, 0]);
    table.extend((maps.len() as u16).to_be_bytes());
    let mut bodies = Vec::new();
    for map in maps {
        table.extend(map.platform.to_be_bytes());
        table.extend(map.encoding.to_be_bytes());
        let at = 4 + maps.len() * 8 + bodies.len();
        table.extend((at as u32).to_be_bytes());
        // Runs of codes whose glyphs are in a row too.
        let mut runs: Vec<(u32, u32, u16)> = Vec::new();
        for (code, glyph) in map.glyphs.iter().filter(|(_, glyph)| kept.contains(glyph)) {
            match runs.last_mut() {
                Some((first, last, from))
                    if *last + 1 == *code
                        && u32::from(*from) + code - *first == (*glyph).into() =>
                {
                    *last = *code;
                }
                _ => runs.push((*code, *code, *glyph)),
            }
        }
        if runs.last().is_some_and(|(_, last, _)| *last >= 0xffff) {
            bodies.extend([0, 12, 0, 0]);
            bodies.extend((16 + runs.len() as u32 * 12).to_be_bytes());
            bodies.extend([0; 4]);
            bodies.extend((runs.len() as u32).to_be_bytes());
            for (first, last, glyph) in runs {
                bodies.extend([first, last, glyph.into()].map(u32::to_be_bytes).concat());
            }
            continue;
        }
        runs.push((0xffff, 0xffff, 0));
        let count = runs.len() as u16;
        let power = count.ilog2() as u16;
        let search = 2 << power;
        let head = [
            4,
            16 + count * 8,
            0,
            count * 2,
            search,
            power,
            count * 2 - search,
        ];
        bodies.extend(head.map(u16::to_be_bytes).concat());
        let mut column = |value: &dyn Fn(&(u32, u32, u16)) -> u16| {
            bodies.extend(runs.iter().flat_map(|run| value(run).to_be_bytes()));
        };
        column(&|run| run.1 as u16);
        let (ends, rest) = (bodies.len(), [0; 2]);
        bodies.splice(ends..ends, rest);
        let mut column = |value: &dyn Fn(&(u32, u32, u16)) -> u16| {
            bodies.extend(runs.iter().flat_map(|run| value(run).to_be_bytes()));
        };
        column(&|run| run.0 as u16);
        column(&|run| run.2.wrapping_sub(run.0 as u16));
        column(&|_| 0);
    }
    table.extend(bodies);
    table
}

pub(super) fn assemble(kind: u32, tables: &BTreeMap<[u8; 4], Vec<u8>>) -> Vec<u8> {
    let sum = |data: &[u8]| {
        data.chunks(4).fold(0_u32, |sum, part| {
            let mut word = [0; 4];
            word[..part.len()].copy_from_slice(part);
            sum.wrapping_add(u32::from_be_bytes(word))
        })
    };
    let count = tables.len() as u16;
    let power = count.max(1).ilog2() as u16;
    let search = 16 << power;
    let mut font = kind.to_be_bytes().to_vec();
    font.extend(
        [count, search, power, count * 16 - search]
            .map(u16::to_be_bytes)
            .concat(),
    );
    let mut bodies = Vec::new();
    for (tag, data) in tables {
        let at = 12 + tables.len() * 16 + bodies.len();
        font.extend(tag);
        font.extend(
            [sum(data), at as u32, data.len() as u32]
                .map(u32::to_be_bytes)
                .concat(),
        );
        bodies.extend_from_slice(data);
        bodies.resize(bodies.len().next_multiple_of(4), 0);
    }
    font.extend(bodies);
    font
}
