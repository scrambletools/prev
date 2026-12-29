//! Takes what is under redaction marks out of a page's content: letters,
//! pixels of images and drawings that are covered whole.
//!
//! How wide a removed letter was tells which one it was, so nothing that
//! says where one began or ended may stay either. Text that lost letters is
//! placed anew, each piece by itself, and `tidy` drops what only led up to
//! what is gone. The room between the letters left on either side of a mark
//! can still be seen, as on paper.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use crate::appearance::add_image;
use crate::content::{Edits, Operand, Operation, Operations};
use crate::engine::{Bitmap, Error, Result};
use crate::fonts;
use crate::measure;
use crate::object::{Object, Pdf, packed};
use crate::redact::{Area, Matrix, Resources, resource};
use crate::tidy::{matrix, precise, tidy};

/// Forms nested deeper than this cannot be drawn either.
const DEPTH: usize = 24;

/// What is taken out besides text.
#[derive(Debug, Clone, Copy)]
pub(crate) struct What {
    pub images: bool,
    pub drawings: bool,
}

/// How the bytes of a text are split into codes.
#[derive(Debug, Clone, PartialEq)]
enum Codes {
    One,
    Two,
    /// Ranges of codes of a number of bytes, each byte in its own range.
    Ranges(Vec<(Vec<u8>, Vec<u8>)>),
}

impl Codes {
    /// How many bytes the first code takes.
    fn length(&self, bytes: &[u8]) -> usize {
        let length = match self {
            Self::One => 1,
            Self::Two => 2,
            Self::Ranges(ranges) => {
                let fits = |(low, high): &&(Vec<u8>, Vec<u8>)| {
                    bytes.len() >= low.len()
                        && bytes
                            .iter()
                            .zip(low.iter().zip(high))
                            .all(|(byte, (low, high))| (low..=high).contains(&byte))
                };
                let mut fitting: Vec<usize> = ranges
                    .iter()
                    .filter(fits)
                    .map(|(low, _)| low.len())
                    .collect();
                fitting.sort_unstable();
                // No code at all takes as much as the shortest that is.
                let shortest = || ranges.iter().map(|(low, _)| low.len()).min();
                fitting.first().copied().or_else(shortest).unwrap_or(1)
            }
        };
        length.clamp(1, bytes.len().max(1))
    }

    /// Those of a font with many letters.
    fn of(font: &Object) -> Self {
        let Some(encoding) = font.get("Encoding") else {
            return Self::Two;
        };
        if encoding.is_stream() {
            return Self::embedded(&encoding, 0);
        }
        Self::named(&encoding.name().unwrap_or_default())
    }

    fn named(name: &[u8]) -> Self {
        let has = |part: &str| name.windows(part.len()).any(|at| at == part.as_bytes());
        // The first bytes of codes of two; others stand alone.
        let mixed = |firsts: &[(u8, u8)]| {
            let mut ranges = Vec::new();
            let mut from = 0_u16;
            for (low, high) in firsts {
                if u16::from(*low) > from {
                    ranges.push((vec![from as u8], vec![low - 1]));
                }
                ranges.push((vec![*low, 0], vec![*high, 0xff]));
                from = u16::from(*high) + 1;
            }
            if from <= 0xff {
                ranges.push((vec![from as u8], vec![0xff]));
            }
            Self::Ranges(ranges)
        };
        if has("RKSJ") {
            mixed(&[(0x81, 0x9f), (0xe0, 0xfc)])
        } else if has("UTF16") {
            Self::Ranges(vec![
                (vec![0xd8, 0, 0xdc, 0], vec![0xdb, 0xff, 0xdf, 0xff]),
                (vec![0, 0], vec![0xd7, 0xff]),
                (vec![0xe0, 0], vec![0xff, 0xff]),
            ])
        } else if has("UTF32") {
            Self::Ranges(vec![(vec![0; 4], vec![0xff; 4])])
        } else if has("CNS-EUC") {
            Self::Ranges(vec![
                (vec![0x8e, 0xa1, 0xa1, 0xa1], vec![0x8e, 0xa7, 0xfe, 0xfe]),
                (vec![0], vec![0x80]),
                (vec![0xa1, 0xa1], vec![0xfe, 0xfe]),
            ])
        } else if has("EUC")
            || has("GBpc")
            || has("GBK")
            || has("B5")
            || has("ETen")
            || has("HKscs")
            || has("KSC") && !name.starts_with(b"KSC-")
            || has("GBK2K")
        {
            mixed(&[(0x81, 0xfe)])
        } else {
            Self::Two
        }
    }

    fn embedded(map: &Object, depth: usize) -> Self {
        let data = map.stream().unwrap_or_default();
        let mut ranges = Vec::new();
        for operation in Operations::new(&data) {
            if operation.operator == b"endcodespacerange" {
                let texts: Vec<&Vec<u8>> = operation
                    .operands
                    .iter()
                    .filter_map(|operand| match operand {
                        Operand::Text(text) => Some(text),
                        _ => None,
                    })
                    .collect();
                for [low, high] in texts.as_chunks::<2>().0 {
                    if low.len() == high.len() && !low.is_empty() {
                        ranges.push(((*low).clone(), (*high).clone()));
                    }
                }
            }
        }
        if !ranges.is_empty() {
            return Self::Ranges(ranges);
        }
        match map.get("UseCMap") {
            Some(base) if base.is_stream() && depth < 4 => Self::embedded(&base, depth + 1),
            Some(base) => Self::named(&base.name().unwrap_or_default()),
            None => Self::Two,
        }
    }
}

/// A font, as far as it takes to know where its letters are, for text of
/// size 1.
pub(crate) struct Font {
    object: Object,
    codes: Codes,
    /// How far each code moves on, across and up.
    advances: HashMap<Vec<u8>, (f64, f64)>,
    /// That of codes the font does not name; none when PDFium must say.
    missing: Option<f64>,
    /// How far letters reach below and above the baseline.
    low: f64,
    high: f64,
    vertical: bool,
    /// The codes that show nothing.
    blank: HashSet<Vec<u8>>,
}

impl Font {
    pub fn of(object: &Object) -> Self {
        let kind = object.get("Subtype").and_then(|kind| kind.name());
        let mut font = Self {
            object: object.clone(),
            codes: Codes::One,
            advances: HashMap::new(),
            missing: None,
            low: -0.2,
            high: 0.75,
            vertical: false,
            blank: HashSet::new(),
        };
        match kind.as_deref() {
            Some(b"Type0") => font.read_composite(),
            Some(b"Type3") => font.read_drawn(),
            _ => font.read_widths(0.001),
        }
        font.read_blanks();
        font
    }

    /// Finds the font's spaces.
    fn read_blanks(&mut self) {
        let letters = self
            .object
            .get("ToUnicode")
            .and_then(|map| map.stream().ok())
            .map(|map| read_letters(&map))
            .unwrap_or_default();
        if self.codes == Codes::One && !letters.contains_key(&b" "[..]) {
            self.blank.insert(b" ".to_vec());
        }
        let blank = letters.into_iter().filter(|(_, text)| {
            let mut units = text.as_chunks::<2>().0.iter();
            !text.is_empty() && units.all(|unit| matches!(unit, [0, 0x20 | 0xa0]))
        });
        self.blank.extend(blank.map(|(code, _)| code));
    }

    /// The widths a simple font gives; without any, PDFium knows them.
    fn read_widths(&mut self, unit: f64) {
        let object = &self.object;
        let Some(widths) = object.get("Widths").filter(|widths| widths.len() > 0) else {
            return;
        };
        let first = object.get("FirstChar").and_then(|first| first.int());
        let first = first.unwrap_or(0).max(0) as usize;
        for (offset, width) in widths.all_numbers().into_iter().enumerate() {
            if let Ok(code) = u8::try_from(first + offset) {
                self.advances.insert(vec![code], (width * unit, 0.0));
            }
        }
        let missing = object
            .get("FontDescriptor")
            .and_then(|descriptor| descriptor.get("MissingWidth")?.real());
        self.missing = Some(missing.unwrap_or(0.0) * unit);
    }

    /// A font whose letters are drawings.
    fn read_drawn(&mut self) {
        let matrix: [f64; 6] = self
            .object
            .get("FontMatrix")
            .and_then(|matrix| matrix.numbers())
            .unwrap_or([0.001, 0.0, 0.0, 0.001, 0.0, 0.0]);
        self.read_widths(matrix[0]);
        self.missing.get_or_insert(0.0);
        let bounds: Option<[f64; 4]> = self.object.get("FontBBox").and_then(|all| all.numbers());
        let (low, high) = match bounds {
            Some([_, low, _, high]) if low != high => (low, high),
            // No bounds given: look for them in the letters' own `d1`.
            _ => {
                let letters = self
                    .object
                    .get("CharProcs")
                    .map(|letters| letters.entries());
                let (mut low, mut high) = (0.0_f64, 0.0_f64);
                for (_, letter) in letters.unwrap_or_default() {
                    let data = letter.stream().unwrap_or_default();
                    let first = Operations::new(&data).next();
                    match first.filter(|first| first.operator == b"d1") {
                        Some(first) => {
                            if let Some([_, _, _, bottom, _, top]) = first.numbers() {
                                low = low.min(bottom.min(top));
                                high = high.max(bottom.max(top));
                            }
                        }
                        None => high = high.max(0.75 / matrix[3].abs().max(1e-9)),
                    }
                }
                (low, high)
            }
        };
        let (low, high) = (low * matrix[3], high * matrix[3]);
        (self.low, self.high) = (low.min(high), low.max(high));
    }

    /// A font with many letters, which a character map gives numbers.
    fn read_composite(&mut self) {
        self.codes = Codes::of(&self.object);
        let name = self
            .object
            .get("Encoding")
            .and_then(|encoding| encoding.name().or_else(|| encoding.get("CMapName")?.name()));
        let name = name.unwrap_or_default();
        let mode = self
            .object
            .get("Encoding")
            .and_then(|map| map.get("WMode")?.int());
        self.vertical = name.ends_with(b"-V") || mode == Some(1);
        // Only here are the codes the numbers that have widths.
        if name != b"Identity-H" || self.codes != Codes::Two {
            return;
        }
        let Some(font) = self
            .object
            .get("DescendantFonts")
            .and_then(|fonts| fonts.at(0))
        else {
            return;
        };
        let default = font.get("DW").and_then(|width| width.real());
        self.missing = Some(default.unwrap_or(1000.0) / 1000.0);
        let items = font
            .get("W")
            .map(|widths| widths.items())
            .unwrap_or_default();
        let mut index = 0;
        let mut put = |code: i64, width: f64| {
            if let Ok(code) = u16::try_from(code) {
                self.advances
                    .insert(code.to_be_bytes().to_vec(), (width / 1000.0, 0.0));
            }
        };
        while let (Some(first), Some(next)) = (items.get(index), items.get(index + 1)) {
            let first = i64::from(first.int().unwrap_or(0));
            if next.is_array() {
                for (offset, width) in next.all_numbers().into_iter().enumerate() {
                    put(first + offset as i64, width);
                }
                index += 2;
            } else {
                let last = i64::from(next.int().unwrap_or(0)).min(first + 0xffff);
                let width = items.get(index + 2).and_then(|width| width.real());
                for code in first..=last {
                    put(code, width.unwrap_or(1000.0));
                }
                index += 3;
            }
        }
    }

    pub fn split<'a>(&self, mut text: &'a [u8]) -> Vec<&'a [u8]> {
        let mut codes = Vec::new();
        while !text.is_empty() {
            let (code, rest) = text.split_at(self.codes.length(text));
            codes.push(code);
            text = rest;
        }
        codes
    }

    /// Finds out how far the codes of `texts` move on where the font itself
    /// does not say.
    fn learn(&mut self, texts: &[&[u8]]) {
        if self.missing.is_some() {
            return;
        }
        let mut unknown: Vec<Vec<u8>> = texts
            .iter()
            .flat_map(|text| self.split(text))
            .filter(|code| !self.advances.contains_key(*code))
            .map(<[u8]>::to_vec)
            .collect();
        unknown.sort();
        unknown.dedup();
        if unknown.is_empty() {
            return;
        }
        let found = measure::advances(&self.object, &unknown);
        // A letter of a font that cannot be measured is as wide as high.
        let guess = match self.vertical {
            true => (0.0, -1.0),
            false => (1.0, 0.0),
        };
        let found = found.unwrap_or_else(|_| vec![guess; unknown.len()]);
        self.advances.extend(unknown.into_iter().zip(found));
    }

    fn advance(&self, code: &[u8]) -> (f64, f64) {
        let known = self.advances.get(code).copied();
        known.unwrap_or((self.missing.unwrap_or(0.0), 0.0))
    }

    /// The room a letter takes, from where it is put.
    fn room(&self, (across, up): (f64, f64)) -> Area {
        if self.vertical {
            return Area::of([-0.5, up.min(-0.05), 0.5, 0.0]);
        }
        let across = match across.abs() < 0.05 {
            true => 0.05,
            false => across,
        };
        Area::of([0.0, self.low, across, self.high])
    }
}

/// The letters a `/ToUnicode` map gives codes, in UTF-16.
pub(crate) fn read_letters(map: &[u8]) -> HashMap<Vec<u8>, Vec<u8>> {
    // More than any font has.
    const MOST: usize = 1 << 17;
    let mut letters = HashMap::new();
    let number = |code: &[u8]| {
        let known = code.len() <= 4;
        known.then(|| {
            code.iter()
                .fold(0_u32, |all, byte| all << 8 | u32::from(*byte))
        })
    };
    for operation in Operations::new(map) {
        match (operation.operator.as_slice(), &operation.operands[..]) {
            (b"endbfchar", pairs) => {
                for pair in pairs.as_chunks::<2>().0 {
                    if let [Operand::Text(code), Operand::Text(text)] = pair {
                        letters.insert(code.clone(), text.clone());
                    }
                }
            }
            (b"endbfrange", ranges) => {
                for range in ranges.as_chunks::<3>().0 {
                    let [Operand::Text(low), Operand::Text(high), to] = range else {
                        continue;
                    };
                    let (Some(first), Some(last)) = (number(low), number(high)) else {
                        continue;
                    };
                    for (offset, code) in (first..=last).enumerate() {
                        if letters.len() > MOST {
                            return letters;
                        }
                        let text = match to {
                            Operand::Text(text) => {
                                let mut text = text.clone();
                                let mut carry = offset;
                                for byte in text.iter_mut().rev() {
                                    carry += usize::from(*byte);
                                    *byte = carry as u8;
                                    carry >>= 8;
                                }
                                text
                            }
                            Operand::Array(texts) => match texts.get(offset) {
                                Some(Operand::Text(text)) => text.clone(),
                                _ => break,
                            },
                            _ => break,
                        };
                        let code = code.to_be_bytes()[4 - low.len()..].to_vec();
                        letters.insert(code, text);
                    }
                }
            }
            _ => {}
        }
    }
    letters
}

/// A letter on the page.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Letter {
    pub area: Area,
    /// Whether its line goes up or down the page.
    pub upright: bool,
}

/// What erasing did.
#[derive(Default)]
pub(crate) struct Erased {
    /// The new content and resources, when something was taken out.
    pub changed: Option<(Vec<u8>, Object)>,
    /// The letters taken out, and those left that are not spaces.
    pub removed: Vec<Letter>,
    pub kept: Vec<Letter>,
    /// The codes taken out, by font.
    pub taken: fonts::Codes,
}

/// The part of the graphics state that says where things are.
#[derive(Clone)]
struct State {
    matrix: Matrix,
    /// The font's place among those looked at.
    font: Option<usize>,
    size: f64,
    letter_gap: f64,
    word_gap: f64,
    stretch: f64,
    leading: f64,
    rise: f64,
}

struct Eraser<'a> {
    pdf: &'a Pdf,
    marks: &'a [Area],
    what: What,
    fonts: Vec<Font>,
    /// The forms being read, against loops.
    inside: Vec<i32>,
    removed: Vec<Letter>,
    kept: Vec<Letter>,
    taken: fonts::Codes,
    /// Where the last letter taken out ended, until another one is kept.
    after: Option<(f64, f64)>,
}

/// Text in the middle of being shown.
struct Shown {
    /// What shows the letters that are left, and where they start; `None`
    /// when none are.
    left: Option<(String, Matrix)>,
    /// Whether any were taken out.
    removed: bool,
    /// Whether what comes next must be placed anew.
    moved: bool,
}

/// Changes to a text object, made only when it loses letters.
#[derive(Default)]
struct Placing {
    edits: Vec<(Range<usize>, Vec<u8>)>,
    removed: bool,
    /// Whether the next text is not where the last one ended.
    moved: bool,
}

impl Placing {
    fn finish(&mut self, edits: &mut Edits) {
        let done = std::mem::take(self);
        if done.removed {
            for (range, with) in done.edits {
                edits.replace(range, with);
            }
        }
    }
}

/// Takes what is under `marks`, which are in the content's coordinates, out
/// of `content`. What it draws instead goes into a copy of `resources`.
pub(crate) fn erase(
    pdf: &Pdf,
    content: &[u8],
    resources: &Object,
    marks: &[Area],
    what: What,
) -> Result<Erased> {
    let mut eraser = Eraser {
        pdf,
        marks,
        what,
        fonts: Vec::new(),
        inside: Vec::new(),
        removed: Vec::new(),
        kept: Vec::new(),
        taken: fonts::Codes::new(),
        after: None,
    };
    let state = State {
        matrix: Matrix::IDENTITY,
        font: None,
        size: 0.0,
        letter_gap: 0.0,
        word_gap: 0.0,
        stretch: 1.0,
        leading: 0.0,
        rise: 0.0,
    };
    let changed = eraser.rewrite(content, resources, state)?;
    Ok(Erased {
        changed: changed.map(|(content, resources, _)| (content, resources)),
        removed: eraser.removed,
        kept: eraser.kept,
        taken: eraser.taken,
    })
}

/// Whether a mark takes in enough of a letter to remove it. A sliver does
/// not count, or a mark on one line would eat the next.
fn is_hit(marks: &[Area], letter: Area) -> bool {
    marks.iter().any(|mark| {
        let both = mark.and(letter);
        let enough =
            |shared: f64, letter: f64, mark: f64| shared > 0.0 && shared > 0.1 * letter.min(mark);
        enough(both.x1 - both.x0, letter.x1 - letter.x0, mark.x1 - mark.x0)
            && enough(both.y1 - both.y0, letter.y1 - letter.y0, mark.y1 - mark.y0)
    })
}

fn written(value: f64) -> String {
    let text = format!("{value:.4}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" {
        "0".into()
    } else {
        text.into()
    }
}

/// The bytes as content has them, readable when they are letters.
pub(crate) fn shown(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return String::new();
    }
    if bytes
        .iter()
        .all(|byte| matches!(byte, b' '..=b'~') && !b"()\\".contains(byte))
    {
        return format!("({})", String::from_utf8_lossy(bytes));
    }
    let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    format!("<{hex}>")
}

/// What takes the place of an image.
enum Instead {
    Nothing,
    Image(Object),
}

impl Eraser<'_> {
    fn touches(&self, area: Area) -> bool {
        self.marks.iter().any(|mark| {
            let both = mark.and(area);
            both.x0 < both.x1 && both.y0 < both.y1
        })
    }

    fn covers(&self, area: Area) -> bool {
        self.marks.iter().any(|mark| mark.covers(area))
    }

    fn font(&mut self, object: Object) -> usize {
        let known = self
            .fonts
            .iter()
            .position(|font| font.object.is_same(&object));
        known.unwrap_or_else(|| {
            self.fonts.push(Font::of(&object));
            self.fonts.len() - 1
        })
    }

    /// The new content and resources, and whether anything is still drawn.
    fn rewrite(
        &mut self,
        content: &[u8],
        resources: &Object,
        mut state: State,
    ) -> Result<Option<(Vec<u8>, Object, bool)>> {
        let mut edits = Edits::default();
        let mut own: Option<Resources> = None;
        // The drawings that go, or that others stand in for.
        let mut replaced = Vec::new();
        let mut saved = Vec::new();
        let (mut line, mut at) = (Matrix::IDENTITY, Matrix::IDENTITY);
        // The path being made: where it starts in the content, its points,
        // and whether it clips.
        let mut path_start = None;
        // Its shapes: where each is in the content, and its first point.
        let mut shapes: Vec<(Range<usize>, usize)> = Vec::new();
        let mut path: Vec<(f64, f64)> = Vec::new();
        let mut clips = false;
        let mut placing = Placing::default();
        // Each font and image is looked up once by its name.
        let mut fonts: HashMap<Vec<u8>, usize> = HashMap::new();

        for operation in Operations::new(content) {
            let mut number = |index: usize| match operation.operands.get(index) {
                Some(Operand::Number(value)) => *value,
                _ => 0.0,
            };
            let operator = operation.operator.as_slice();
            let mut replacement = None;
            match operator {
                b"q" => saved.push(state.clone()),
                b"Q" => {
                    if let Some(before) = saved.pop() {
                        state = before;
                    }
                }
                b"cm" => {
                    if let Some(matrix) = operation.numbers() {
                        state.matrix = Matrix(matrix).then(state.matrix);
                    }
                }
                b"BT" | b"ET" => {
                    placing.finish(&mut edits);
                    placing.moved = true;
                    (line, at) = (Matrix::IDENTITY, Matrix::IDENTITY);
                }
                b"Tf" => {
                    state.size = number(1);
                    if let Some(Operand::Name(name)) = operation.operands.first() {
                        let place = match fonts.get(name) {
                            Some(place) => *place,
                            None => {
                                // As every reader draws one that is not there.
                                let font = resource(resources, "Font", name).unwrap_or_else(|| {
                                    self.pdf
                                        .parse("<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>")
                                });
                                let place = self.font(font);
                                fonts.insert(name.clone(), place);
                                place
                            }
                        };
                        state.font = Some(place);
                    }
                }
                b"gs" => {
                    let set = operation
                        .name()
                        .and_then(|name| resource(resources, "ExtGState", name))
                        .and_then(|set| set.get("Font"));
                    if let Some(set) = set
                        && let (Some(font), Some(size)) = (set.at(0), set.at(1))
                    {
                        state.font = Some(self.font(font));
                        state.size = size.real().unwrap_or(0.0);
                    }
                }
                b"Tc" => state.letter_gap = number(0),
                b"Tw" => state.word_gap = number(0),
                b"Tz" => state.stretch = number(0) / 100.0,
                b"TL" => state.leading = number(0),
                b"Ts" => state.rise = number(0),
                b"Td" | b"TD" => {
                    let mut instead = Vec::new();
                    if operator == b"TD" {
                        state.leading = -number(1);
                        instead = format!(" {} TL", precise(state.leading)).into_bytes();
                    }
                    placing.edits.push((operation.range.clone(), instead));
                    placing.moved = true;
                    line = Matrix([1.0, 0.0, 0.0, 1.0, number(0), number(1)]).then(line);
                    at = line;
                }
                b"Tm" => {
                    if let Some(matrix) = operation.numbers() {
                        line = Matrix(matrix);
                        at = line;
                        placing.edits.push((operation.range.clone(), Vec::new()));
                        placing.moved = true;
                    }
                }
                b"T*" => {
                    placing.edits.push((operation.range.clone(), Vec::new()));
                    placing.moved = true;
                    line = Matrix([1.0, 0.0, 0.0, 1.0, 0.0, -state.leading]).then(line);
                    at = line;
                }
                b"Tj" | b"TJ" | b"'" | b"\"" => {
                    if operator == b"\"" {
                        (state.word_gap, state.letter_gap) = (number(0), number(1));
                    }
                    let begins_line = matches!(operator, b"'" | b"\"");
                    if begins_line {
                        line = Matrix([1.0, 0.0, 0.0, 1.0, 0.0, -state.leading]).then(line);
                        at = line;
                    }
                    let start = at;
                    let shown = self.show(&operation, &state, &mut at);
                    // The operator before can end right where this one starts.
                    let mut out = String::from(" ");
                    if operator == b"\"" {
                        out += &format!(
                            "{} Tw {} Tc ",
                            precise(state.word_gap),
                            precise(state.letter_gap)
                        );
                    }
                    placing.removed |= shown.removed;
                    placing.moved |= begins_line;
                    let mut out = out.into_bytes();
                    if let Some((left, from)) = &shown.left {
                        // The first letters can be gone, and the rest start later.
                        let from = if shown.removed { *from } else { start };
                        if placing.moved || from != start {
                            out.extend(format!("{} Tm ", matrix(from)).bytes());
                        }
                        match (shown.removed, operation.ranges.last()) {
                            (false, Some(text)) => {
                                out.extend_from_slice(&content[text.clone()]);
                                let array =
                                    matches!(operation.operands.last(), Some(Operand::Array(_)));
                                out.extend_from_slice(if array { b" TJ" } else { b" Tj" });
                            }
                            _ => out.extend(left.bytes()),
                        }
                    }
                    placing.moved = shown.moved || shown.left.is_none();
                    placing.edits.push((operation.range.clone(), out));
                }
                b"m" | b"l" | b"c" | b"v" | b"y" | b"re" | b"h" | b"W" | b"W*" => {
                    path_start.get_or_insert(operation.range.start);
                    match (operator, shapes.last_mut()) {
                        (b"W" | b"W*", _) => {}
                        (b"m" | b"re", _) | (_, None) => {
                            shapes.push((operation.range.clone(), path.len()));
                        }
                        (_, Some((range, _))) => range.end = operation.range.end,
                    }
                    match operator {
                        b"re" => {
                            if let Some([x, y, width, height]) = operation.numbers() {
                                let corners = Area::of([x, y, x + width, y + height]).corners();
                                path.extend(corners.map(|corner| state.matrix.point(corner)));
                            }
                        }
                        b"W" | b"W*" => clips = true,
                        b"h" => {}
                        _ => {
                            let values: Vec<f64> =
                                (0..operation.operands.len()).map(&mut number).collect();
                            let points = values.as_chunks::<2>().0;
                            path.extend(points.iter().map(|[x, y]| state.matrix.point((*x, *y))));
                        }
                    }
                }
                b"S" | b"s" | b"f" | b"F" | b"f*" | b"B" | b"B*" | b"b" | b"b*" | b"n" => {
                    let start = path_start.take().unwrap_or(operation.range.start);
                    let covered = self.what.drawings
                        && operator != b"n"
                        && !path.is_empty()
                        && self.covers(Area::around(&path));
                    if covered {
                        match clips {
                            // The clip still counts for what follows.
                            true => replacement = Some("n".into()),
                            false => edits.replace(start..operation.range.end, Vec::new()),
                        }
                    } else if self.what.drawings {
                        // Of several shapes, such as letters drawn as
                        // outlines or the gaps an underline leaves for them,
                        // those under a mark go. The box hides the change.
                        let mut ends: Vec<usize> =
                            shapes.iter().skip(1).map(|(_, from)| *from).collect();
                        ends.push(path.len());
                        let under: Vec<Range<usize>> = shapes
                            .iter()
                            .zip(ends)
                            .filter(|((_, from), to)| {
                                from < to && self.covers(Area::around(&path[*from..*to]))
                            })
                            .map(|((range, _), _)| range.clone())
                            .collect();
                        if under.len() < shapes.len() {
                            for range in under {
                                edits.replace(range, Vec::new());
                            }
                        }
                    }
                    shapes.clear();
                    path.clear();
                    clips = false;
                }
                b"BI" if self.what.images => {
                    let area = state.matrix.area(Area::of([0.0, 0.0, 1.0, 1.0]));
                    if self.touches(area) {
                        replacement = Some(String::new());
                    }
                }
                b"Do" => {
                    let object = operation
                        .name()
                        .and_then(|name| resource(resources, "XObject", name));
                    let Some(object) = object.filter(Object::is_stream) else {
                        continue;
                    };
                    let kind = object.get("Subtype").and_then(|kind| kind.name());
                    let instead = match kind.as_deref() {
                        Some(b"Form") => self.form(&object, resources, &state)?,
                        _ if self.what.images => self.image(&object, state.matrix)?,
                        _ => None,
                    };
                    if instead.is_some() {
                        replaced.extend(operation.name().map(<[u8]>::to_vec));
                    }
                    match instead {
                        None => {}
                        Some(Instead::Nothing) => replacement = Some(String::new()),
                        Some(Instead::Image(object)) => {
                            let name = own
                                .get_or_insert_with(|| Resources::new(resources))
                                .add("XObject", object);
                            replacement = Some(format!("/{name} Do"));
                        }
                    }
                }
                _ => {}
            }
            if let Some(replacement) = replacement {
                edits.replace(operation.range, replacement.into_bytes());
            }
        }
        placing.finish(&mut edits);
        if edits.is_empty() {
            return Ok(None);
        }
        let (content, draws) = tidy(&edits.apply(content));
        if !replaced.is_empty() {
            // Its category has to be its own before anything goes from it.
            let own = own.get_or_insert_with(|| Resources::new(resources));
            own.take("XObject");
            own.drop_unused(&replaced, &content);
        }
        let resources = own.map_or_else(|| resources.clone(), |own| own.dict);
        Ok(Some((content, resources, draws)))
    }

    /// The text without the letters under a mark. Gaps keep the rest in
    /// place.
    fn show(&mut self, operation: &Operation, state: &State, at: &mut Matrix) -> Shown {
        let whole;
        let items = match operation.operands.last() {
            Some(Operand::Array(items)) => &items[..],
            Some(other) => {
                whole = [other.clone()];
                &whole[..]
            }
            None => &[],
        };
        let texts: Vec<&[u8]> = items
            .iter()
            .filter_map(|item| match item {
                Operand::Text(text) => Some(&text[..]),
                _ => None,
            })
            .collect();
        let Some(place) = state.font else {
            // Nothing can draw it.
            return Shown {
                left: Some((String::new(), *at)),
                removed: false,
                moved: false,
            };
        };
        self.fonts[place].learn(&texts);
        let font = &self.fonts[place];
        let mut kept = String::from("[");
        let mut run: Vec<u8> = Vec::new();
        // Where the first letter left is.
        let mut from = None;
        // What is skipped since the last letter kept, as `TJ` counts it.
        let mut gap = 0.0;
        let mut removed = false;
        let shift = |by: f64| match font.vertical {
            true => Matrix([1.0, 0.0, 0.0, 1.0, 0.0, by]),
            false => Matrix([1.0, 0.0, 0.0, 1.0, by * state.stretch, 0.0]),
        };
        for item in items {
            match item {
                Operand::Text(text) => {
                    for code in font.split(text) {
                        let advance = font.advance(code);
                        let place = Matrix([
                            state.size * state.stretch,
                            0.0,
                            0.0,
                            state.size,
                            0.0,
                            state.rise,
                        ])
                        .then(*at)
                        .then(state.matrix);
                        let mut step = match font.vertical {
                            true => advance.1,
                            false => advance.0,
                        } * state.size
                            + state.letter_gap;
                        if code == b" " {
                            step += state.word_gap;
                        }
                        let next = shift(step).then(*at);
                        let origin = place.point((0.0, 0.0));
                        let end = next.then(state.matrix).point((0.0, state.rise));
                        let blank = font.blank.contains(code);
                        // A space after a removed word says where it ended.
                        let follows = blank
                            && self.after.is_some_and(|(x, y)| {
                                let [a, b, c, d, ..] = place.0;
                                let near = 0.35 * a.hypot(b).max(c.hypot(d));
                                (x - origin.0).hypot(y - origin.1) <= near
                            });
                        let letter = Letter {
                            area: place.area(font.room(advance)),
                            upright: {
                                let (x, y) = (end.0 - origin.0, end.1 - origin.1);
                                y.abs() > x.abs()
                            },
                        };
                        if follows || is_hit(self.marks, letter.area) {
                            removed = true;
                            self.after = Some(end);
                            if let Some(font) = font.object.number() {
                                let taken = self.taken.entry(font).or_default();
                                taken.insert(code.to_vec());
                            }
                            if !follows {
                                self.removed.push(letter);
                            }
                            if state.size != 0.0 {
                                gap -= step / state.size * 1000.0;
                            }
                        } else {
                            if from.is_none() {
                                from = Some(*at);
                                gap = 0.0;
                            }
                            if gap != 0.0 {
                                kept += &shown(&std::mem::take(&mut run));
                                kept += &written(std::mem::take(&mut gap));
                            }
                            run.extend_from_slice(code);
                            if !blank {
                                self.after = None;
                                self.kept.push(letter);
                            }
                        }
                        *at = next;
                    }
                }
                Operand::Number(by) => {
                    gap += by;
                    *at = shift(-by / 1000.0 * state.size).then(*at);
                }
                _ => {}
            }
        }
        kept += &shown(&run);
        kept.push_str("] TJ");
        Shown {
            left: from.map(|from| (kept, from)),
            removed,
            moved: removed && gap != 0.0,
        }
    }

    fn form(&mut self, form: &Object, around: &Object, state: &State) -> Result<Option<Instead>> {
        let number = form.number().unwrap_or(0);
        if self.inside.contains(&number) || self.inside.len() >= DEPTH {
            return Ok(None);
        }
        let matrix = Matrix::of(form).then(state.matrix);
        if let Some(area) = form.get("BBox").and_then(|area| area.numbers())
            && !self.touches(matrix.area(Area::of(area)))
        {
            return Ok(None);
        }
        let resources = form.get("Resources").unwrap_or_else(|| around.clone());
        let state = State {
            matrix,
            ..state.clone()
        };
        self.inside.push(number);
        let rewritten = self.rewrite(&form.stream()?, &resources, state);
        self.inside.pop();
        Ok(rewritten?.map(|(content, resources, draws)| {
            // Its bounds can be those of the word that was in it.
            if !draws {
                return Instead::Nothing;
            }
            let copy = self.pdf.add_stream(content, Some(form));
            copy.put("Resources", resources);
            Instead::Image(copy)
        }))
    }

    fn image(&mut self, image: &Object, matrix: Matrix) -> Result<Option<Instead>> {
        let area = matrix.area(Area::of([0.0, 0.0, 1.0, 1.0]));
        if !self.touches(area) {
            return Ok(None);
        }
        if self.covers(area) {
            return Ok(Some(Instead::Nothing));
        }
        let is_stencil = image
            .get("ImageMask")
            .is_some_and(|mask| mask.bool() == Some(true));
        let paint = match is_stencil {
            true => Paint::Stencil { shows: false },
            false => Paint::Color,
        };
        let copy = self.cleared(image, matrix, paint)?;
        if !is_stencil {
            for key in ["SMask", "Mask"] {
                let Some(mask) = image.get(key).filter(Object::is_stream) else {
                    continue;
                };
                // Its shape would show through; the box is opaque.
                let paint = match key {
                    "Mask" => Paint::Stencil { shows: true },
                    _ => Paint::Alpha,
                };
                copy.put(key, self.cleared(&mask, matrix, paint)?);
            }
        }
        for key in ["Interpolate", "Intent", "OC", "StructParent"] {
            if let Some(value) = image.get(key) {
                copy.put(key, value);
            }
        }
        Ok(Some(Instead::Image(copy)))
    }

    /// A copy of an image with the pixels under the marks cleared.
    fn cleared(&self, image: &Object, matrix: Matrix, paint: Paint) -> Result<Object> {
        let mut bitmap = measure::pixels(image)?;
        let (width, height) = (bitmap.width as usize, bitmap.height as usize);
        let to_page =
            Matrix([1.0 / width as f64, 0.0, 0.0, -1.0 / height as f64, 0.0, 1.0]).then(matrix);
        let to_image = to_page
            .inverse()
            .ok_or_else(|| Error::Engine("an image is flat".into()))?;
        let value = match paint {
            Paint::Color | Paint::Stencil { shows: true } => 0,
            Paint::Alpha | Paint::Stencil { shows: false } => 255,
        };
        for mark in self.marks {
            let near = to_image.area(*mark);
            let clamp = |value: f64, end: usize| value.clamp(0.0, end as f64) as usize;
            let upright = matrix.0[1] == 0.0 && matrix.0[2] == 0.0;
            for y in clamp(near.y0.floor(), height)..clamp(near.y1.ceil(), height) {
                let (from, to) = (clamp(near.x0.floor(), width), clamp(near.x1.ceil(), width));
                let row = &mut bitmap.pixels[y * width * 4..][..width * 4];
                if upright {
                    clear(&mut row[from * 4..to * 4], value);
                    continue;
                }
                for x in from..to {
                    let (left, top) = (x as f64, y as f64);
                    let pixel = to_page.area(Area::of([left, top, left + 1.0, top + 1.0]));
                    let both = mark.and(pixel);
                    if both.x0 < both.x1 && both.y0 < both.y1 {
                        clear(&mut row[x * 4..x * 4 + 4], value);
                    }
                }
            }
        }
        Ok(match paint {
            Paint::Color => self.color_image(image, &bitmap)?,
            Paint::Alpha => {
                let gray: Vec<u8> = bitmap
                    .pixels
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|p| p[0])
                    .collect();
                self.plain_image(&bitmap, "/ColorSpace/DeviceGray/BitsPerComponent 8", &gray)
            }
            // Drawn in black where it shows.
            Paint::Stencil { .. } => {
                let bits = bits(&bitmap, |pixel| pixel[0] >= 128);
                self.plain_image(&bitmap, "/ImageMask true/BitsPerComponent 1", &bits)
            }
        })
    }

    fn plain_image(&self, size: &Bitmap, kind: &str, samples: &[u8]) -> Object {
        let image = self.pdf.add(&self.pdf.parse(&format!(
            "<</Type/XObject/Subtype/Image/Width {}/Height {}{kind}/Filter/FlateDecode>>",
            size.width, size.height
        )));
        image.set_raw_stream(packed(samples));
        image
    }

    /// An image packed as its kind was, so that a scan stays small.
    fn color_image(&self, before: &Object, bitmap: &Bitmap) -> Result<Object> {
        let (pixels, _) = bitmap.pixels.as_chunks::<4>();
        let gray = pixels.iter().all(|[r, g, b, _]| r == g && g == b);
        if gray && pixels.iter().all(|pixel| matches!(pixel[0], 0 | 255)) {
            let bits = bits(bitmap, |pixel| pixel[0] == 255);
            return Ok(self.plain_image(
                bitmap,
                "/ColorSpace/DeviceGray/BitsPerComponent 1",
                &bits,
            ));
        }
        let filter = before.get("Filter").map(|filter| match filter.is_array() {
            true => filter.items().last().and_then(Object::name),
            false => filter.name(),
        });
        let was_photo = matches!(
            filter.flatten().as_deref(),
            Some(b"DCTDecode" | b"DCT" | b"JPXDecode")
        );
        if !was_photo && !gray {
            let opaque: Vec<u8> = pixels
                .iter()
                .flat_map(|[r, g, b, _]| [*r, *g, *b, 255])
                .collect();
            return Ok(add_image(
                self.pdf,
                &Bitmap {
                    pixels: opaque,
                    ..*bitmap
                },
            ));
        }
        let samples: Vec<u8> = match gray {
            true => pixels.iter().map(|pixel| pixel[0]).collect(),
            false => pixels
                .iter()
                .flat_map(|[r, g, b, _]| [*r, *g, *b])
                .collect(),
        };
        let (space, color) = match gray {
            true => ("DeviceGray", image::ExtendedColorType::L8),
            false => ("DeviceRGB", image::ExtendedColorType::Rgb8),
        };
        let kind = format!("/ColorSpace/{space}/BitsPerComponent 8");
        if !was_photo {
            return Ok(self.plain_image(bitmap, &kind, &samples));
        }
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 92)
            .encode(&samples, bitmap.width, bitmap.height, color)
            .map_err(|error| Error::Engine(error.to_string()))?;
        let copy = self.pdf.add(&self.pdf.parse(&format!(
            "<</Type/XObject/Subtype/Image/Width {}/Height {}{kind}/Filter/DCTDecode>>",
            bitmap.width, bitmap.height
        )));
        copy.set_raw_stream(jpeg);
        Ok(copy)
    }
}

/// What the pixels under a mark become.
#[derive(Clone, Copy)]
enum Paint {
    /// Black.
    Color,
    /// Opaque.
    Alpha,
    /// Painted, or not.
    Stencil { shows: bool },
}

fn clear(pixels: &mut [u8], value: u8) {
    for pixel in pixels.as_chunks_mut::<4>().0 {
        *pixel = [value, value, value, 255];
    }
}

/// One bit for each pixel, each row in whole bytes.
fn bits(bitmap: &Bitmap, is_set: impl Fn(&[u8; 4]) -> bool) -> Vec<u8> {
    let (pixels, _) = bitmap.pixels.as_chunks::<4>();
    let mut bits = Vec::new();
    for row in pixels.chunks(bitmap.width as usize) {
        for eight in row.chunks(8) {
            let byte = eight
                .iter()
                .enumerate()
                .filter(|(_, pixel)| is_set(pixel))
                .fold(0, |byte, (place, _)| byte | 0x80 >> place);
            bits.push(byte);
        }
    }
    bits
}
