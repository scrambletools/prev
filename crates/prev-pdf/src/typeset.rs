//! Sets the text of text boxes and form fields as PDF content. The standard
//! fonts, which every reader has, take what they can; other scripts take a
//! font of the system's, of which the letters used go into the file.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use harfrust::{Direction, ShaperData, UnicodeBuffer};
use skrifa::instance::{LocationRef, Size};
use skrifa::raw::TableProvider;
use skrifa::{FontRef, GlyphId, MetadataProvider};
use unicode_bidi::BidiInfo;

use crate::annotation::{Align, Font, Rgb, TextRun};
use crate::measure;
use crate::object::{Object, Pdf};

/// The spacing of lines, in sizes.
pub(crate) const LINE_HEIGHT: f32 = 1.2;
/// The first baseline, in sizes below the top.
pub(crate) const BASELINE: f32 = 0.8;

/// The bytes 0x80 to 0x9f of WinAnsiEncoding.
const WINDOWS: [char; 32] = [
    '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}',
    '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
];

fn win_ansi(character: char) -> Option<u8> {
    match character {
        ' '..='~' | '\u{a0}'..='\u{ff}' => Some(character as u8),
        _ => WINDOWS
            .iter()
            .position(|known| *known == character)
            .filter(|_| !character.is_control())
            .map(|place| 0x80 + place as u8),
    }
}

/// The standard font of a family and style.
pub(crate) fn standard_name(font: Font, bold: bool, italic: bool) -> &'static str {
    let names = match font {
        Font::Helvetica => [
            "Helvetica",
            "Helvetica-Bold",
            "Helvetica-Oblique",
            "Helvetica-BoldOblique",
        ],
        Font::Times => [
            "Times-Roman",
            "Times-Bold",
            "Times-Italic",
            "Times-BoldItalic",
        ],
        Font::Courier => [
            "Courier",
            "Courier-Bold",
            "Courier-Oblique",
            "Courier-BoldOblique",
        ],
    };
    names[usize::from(bold) + 2 * usize::from(italic)]
}

pub(crate) fn standard_font(name: &str) -> String {
    format!("<</Type/Font/Subtype/Type1/BaseFont/{name}/Encoding/WinAnsiEncoding>>")
}

/// Widths of a standard font's codes, in sizes.
pub(crate) fn standard_widths(name: &'static str) -> Arc<Vec<f32>> {
    static KNOWN: Mutex<BTreeMap<&str, Arc<Vec<f32>>>> = Mutex::new(BTreeMap::new());
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    Arc::clone(known.entry(name).or_insert_with(|| {
        let font = Pdf::new().parse(&standard_font(name));
        Arc::new(measure::widths(&font).unwrap_or_else(|_| vec![0.6; 256]))
    }))
}

/// A font of the form's own, for codes that are Latin letters.
#[derive(Clone)]
pub(crate) struct OwnFont {
    pub name: String,
    pub object: Object,
    pub widths: Arc<Vec<f32>>,
    /// Whether codes from 0xa0 are those of Latin-1 too.
    pub latin: bool,
}

/// How text is set.
#[derive(Clone)]
pub(crate) struct Setting {
    pub font: Font,
    /// Takes the place of the standard font where it can.
    pub own: Option<OwnFont>,
    pub size: f32,
    pub color: Rgb,
    pub align: Align,
    pub line_height: f32,
    /// How wide lines may get before they break; none do without.
    pub wrap: Option<f32>,
}

/// Which font shows a character.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Source {
    Own,
    Standard(&'static str),
    System(fontdb::ID),
}

#[derive(Debug, Clone, Copy)]
struct Glyph {
    code: u16,
    advance: f32,
    shift: (f32, f32),
    /// The character it starts with, by its place in the paragraph.
    from: usize,
}

/// A paragraph's characters, each with its style and font.
struct Paragraph {
    text: String,
    characters: Vec<(usize, char)>,
    runs: Vec<usize>,
    sources: Vec<Source>,
}

/// Lines set one below the other, with the fonts they use.
pub(crate) struct Set {
    pub content: String,
    pub fonts: Object,
    /// The widest line and the room of all lines.
    pub width: f32,
    pub height: f32,
}

/// The system's fonts, found once.
struct System {
    database: fontdb::Database,
    /// The font for each character already looked for.
    found: Mutex<HashMap<(char, bool, bool), Option<fontdb::ID>>>,
    order: Vec<fontdb::ID>,
}

/// Families with many scripts, tried before others.
const FAMILIES: [&str; 14] = [
    "Noto Sans",
    "DejaVu Sans",
    "Liberation Sans",
    "Arial",
    "Segoe UI",
    "Helvetica Neue",
    "Noto Sans CJK SC",
    "Noto Sans CJK JP",
    "PingFang SC",
    "Hiragino Sans",
    "Microsoft YaHei",
    "Yu Gothic",
    "Malgun Gothic",
    "Arial Unicode MS",
];

fn system() -> &'static System {
    static SYSTEM: OnceLock<System> = OnceLock::new();
    SYSTEM.get_or_init(|| {
        let mut database = fontdb::Database::new();
        database.load_system_fonts();
        if cfg!(target_os = "android") {
            database.load_fonts_dir("/system/fonts");
        }
        if cfg!(target_os = "ios") {
            let root = std::env::var_os("SIMULATOR_ROOT").unwrap_or_else(|| "/".into());
            database.load_fonts_dir(std::path::Path::new(&root).join("System/Library/Fonts"));
        }
        for folder in ["/run/host/fonts", "/run/host/user-fonts"] {
            if std::path::Path::new(folder).is_dir() {
                database.load_fonts_dir(folder);
            }
        }
        let mut order: Vec<(usize, bool, String, fontdb::ID)> = database
            .faces()
            .filter(|face| {
                face.style == fontdb::Style::Normal && face.stretch == fontdb::Stretch::Normal
            })
            .map(|face| {
                let family = face.families.first().map_or("", |(name, _)| name);
                let place = FAMILIES
                    .iter()
                    .position(|known| *known == family)
                    // Then the sans serif ones, as they are named.
                    .unwrap_or(match family {
                        _ if face.monospaced => FAMILIES.len() + 3,
                        _ if family.contains("Serif") => FAMILIES.len() + 2,
                        _ if family.contains("Sans") => FAMILIES.len(),
                        _ => FAMILIES.len() + 1,
                    });
                let plain = face.weight == fontdb::Weight::NORMAL;
                (place, !plain, family.to_owned(), face.id)
            })
            .collect();
        order.sort_by(|a, b| (a.0, a.1, &a.2).cmp(&(b.0, b.1, &b.2)));
        System {
            database,
            found: Mutex::default(),
            order: order.into_iter().map(|(.., id)| id).collect(),
        }
    })
}

impl System {
    /// A font with `character` that may go into a file.
    fn font_for(&self, character: char, bold: bool, italic: bool) -> Option<fontdb::ID> {
        let mut found = self.found.lock().unwrap_or_else(PoisonError::into_inner);
        *found.entry((character, bold, italic)).or_insert_with(|| {
            let plain = self
                .order
                .iter()
                .copied()
                .find(|id| self.has(*id, character))?;
            let family = &self.database.face(plain)?.families.first()?.0;
            let styled = self.database.query(&fontdb::Query {
                families: &[fontdb::Family::Name(family)],
                weight: if bold {
                    fontdb::Weight::BOLD
                } else {
                    fontdb::Weight::NORMAL
                },
                style: if italic {
                    fontdb::Style::Italic
                } else {
                    fontdb::Style::Normal
                },
                stretch: fontdb::Stretch::Normal,
            });
            styled
                .filter(|id| (bold || italic) && self.has(*id, character))
                .or(Some(plain))
        })
    }

    fn has(&self, id: fontdb::ID, character: char) -> bool {
        self.database
            .with_face_data(id, |data, index| {
                let font = FontRef::from_index(data, index).ok()?;
                // The font says it may not be put in a file.
                let restricted = font.os2().is_ok_and(|table| table.fs_type() & 0xf == 2);
                let drawn = font.glyf().is_ok() || font.cff().is_ok();
                let varies = font.fvar().is_ok();
                Some(!restricted && drawn && !varies && font.charmap().map(character).is_some())
            })
            .flatten()
            .unwrap_or(false)
    }
}

/// Whether a character belongs with the one before it.
fn joins(character: char) -> bool {
    matches!(character, '\u{300}'..='\u{36f}' | '\u{200b}'..='\u{200f}' | '\u{fe00}'..='\u{fe0f}')
        || character.is_whitespace()
}

fn source_of(character: char, run: &TextRun, setting: &Setting) -> Source {
    if let Some(own) = &setting.own {
        let known =
            matches!(character, ' '..='~') || own.latin && matches!(character, '\u{a1}'..='\u{ff}');
        if known
            && own
                .widths
                .get(character as usize)
                .is_some_and(|width| *width > 0.0)
        {
            return Source::Own;
        }
    }
    let standard = Source::Standard(standard_name(setting.font, run.bold, run.italic));
    if win_ansi(character).is_some() {
        return standard;
    }
    match system().font_for(character, run.bold, run.italic) {
        Some(id) => Source::System(id),
        None => standard,
    }
}

impl Paragraph {
    fn new(characters: Vec<(char, usize)>, runs: &[TextRun], setting: &Setting) -> Self {
        let mut text = String::new();
        let mut placed = Vec::new();
        let mut sources: Vec<Source> = Vec::new();
        let mut of_run = Vec::new();
        for (character, run) in characters {
            placed.push((text.len(), character));
            text.push(character);
            let source = match sources.last() {
                Some(before @ Source::System(id))
                    if joins(character) && system().has(*id, character) =>
                {
                    *before
                }
                _ => source_of(character, &runs[run], setting),
            };
            sources.push(source);
            of_run.push(run);
        }
        Self {
            text,
            characters: placed,
            runs: of_run,
            sources,
        }
    }

    /// The glyphs of characters `from` to `to`, which have one style, font
    /// and direction, from left to right.
    fn shape(&self, from: usize, to: usize, leftward: bool, setting: &Setting) -> Vec<Glyph> {
        let simple = |widths: &[f32], code: &dyn Fn(char) -> u8| -> Vec<Glyph> {
            let mut glyphs: Vec<Glyph> = (from..to)
                .map(|index| {
                    let code = code(self.characters[index].1);
                    Glyph {
                        code: code.into(),
                        advance: widths.get(usize::from(code)).copied().unwrap_or(0.5),
                        shift: (0.0, 0.0),
                        from: index,
                    }
                })
                .collect();
            if leftward {
                glyphs.reverse();
            }
            glyphs
        };
        match self.sources[from] {
            Source::Own => match &setting.own {
                Some(own) => simple(&own.widths, &|character| character as u8),
                None => Vec::new(),
            },
            Source::Standard(name) => simple(&standard_widths(name), &|character| {
                win_ansi(character).unwrap_or(b'?')
            }),
            Source::System(id) => system()
                .database
                .with_face_data(id, |data, index| {
                    let font = FontRef::from_index(data, index).ok()?;
                    let shaping = ShaperData::new(&font);
                    let shaper = shaping.shaper(&font).build();
                    let unit = shaper.units_per_em() as f32;
                    let mut buffer = UnicodeBuffer::new();
                    for (index, character) in (from..to).zip(&self.characters[from..to]) {
                        buffer.add(character.1, index as u32);
                    }
                    buffer.guess_segment_properties();
                    buffer.set_direction(match leftward {
                        true => Direction::RightToLeft,
                        false => Direction::LeftToRight,
                    });
                    let shaped = shaper.shape(buffer, &[]);
                    let glyphs = shaped.glyph_infos().iter().zip(shaped.glyph_positions());
                    Some(
                        glyphs
                            .map(|(info, position)| Glyph {
                                code: info.glyph_id as u16,
                                advance: position.x_advance as f32 / unit,
                                shift: (
                                    position.x_offset as f32 / unit,
                                    position.y_offset as f32 / unit,
                                ),
                                from: info.cluster as usize,
                            })
                            .collect(),
                    )
                })
                .flatten()
                .unwrap_or_default(),
        }
    }

    /// Characters `from` to `to` in parts of one style, font and direction,
    /// from left to right.
    fn parts(&self, from: usize, to: usize, bidi: &BidiInfo) -> Vec<(usize, usize, bool)> {
        let Some(paragraph) = bidi.paragraphs.first() else {
            return Vec::new();
        };
        let byte = |index: usize| {
            self.characters
                .get(index)
                .map_or(self.text.len(), |(at, _)| *at)
        };
        let index = |byte: usize| self.characters.partition_point(|(at, _)| *at < byte);
        let (levels, runs) = bidi.visual_runs(paragraph, byte(from)..byte(to));
        let mut parts = Vec::new();
        for run in runs {
            let leftward = levels.get(run.start).is_some_and(|level| level.is_rtl());
            let (start, end) = (index(run.start), index(run.end));
            let mut own = Vec::new();
            let mut first = start;
            for at in start + 1..=end {
                let ends = at == end
                    || self.sources[at] != self.sources[first]
                    || self.runs[at] != self.runs[first];
                if ends {
                    own.push((first, at, leftward));
                    first = at;
                }
            }
            if leftward {
                own.reverse();
            }
            parts.extend(own);
        }
        parts
    }

    /// Where the lines start and end, by character.
    fn lines(&self, setting: &Setting) -> Vec<(usize, usize)> {
        let count = self.characters.len();
        let Some(wrap) = setting.wrap else {
            return vec![(0, count)];
        };
        // How wide each character is, without regard to its line.
        let mut advances = vec![0.0; count];
        let mut from = 0;
        for at in 1..=count {
            if at == count
                || self.sources[at] != self.sources[from]
                || self.runs[at] != self.runs[from]
            {
                for glyph in self.shape(from, at, false, setting) {
                    advances[glyph.from] += glyph.advance * setting.size;
                }
                from = at;
            }
        }
        let breaks: Vec<usize> = unicode_linebreak::linebreaks(&self.text)
            .map(|(byte, _)| self.characters.partition_point(|(at, _)| *at < byte))
            .collect();
        let mut lines = Vec::new();
        let mut start = 0;
        while start < count {
            let mut width = 0.0;
            let mut end = count;
            for (at, (_, character)) in self.characters.iter().enumerate().skip(start) {
                width += advances[at];
                // Spaces at the end of a line may stick out.
                if width > wrap + 0.01 && at > start && !character.is_whitespace() {
                    end = breaks
                        .iter()
                        .copied()
                        .rfind(|place| *place > start && *place <= at)
                        // A word longer than a line breaks where it must.
                        .unwrap_or(at);
                    break;
                }
            }
            lines.push((start, end));
            start = end;
        }
        if lines.is_empty() {
            lines.push((0, 0));
        }
        lines
    }
}

/// Fonts in use, with the glyphs and what they stand for.
#[derive(Default)]
struct Used {
    fonts: BTreeMap<Source, BTreeMap<u16, String>>,
}

fn name_of(source: Source, own: Option<&OwnFont>) -> String {
    match source {
        Source::Own => own.map(|own| own.name.clone()).unwrap_or_default(),
        Source::Standard(name) => match name {
            "Helvetica" => "Helv".into(),
            "Times-Roman" => "TiRo".into(),
            "Courier" => "Cour".into(),
            other => other.replace('-', ""),
        },
        Source::System(id) => format!("F{id}")
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .collect(),
    }
}

pub(crate) fn number(value: f32) -> String {
    let text = format!("{value:.3}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" {
        "0".into()
    } else {
        text.into()
    }
}

fn paragraphs(runs: &[TextRun]) -> Vec<Vec<(char, usize)>> {
    let mut paragraphs: Vec<Vec<(char, usize)>> = vec![Vec::new()];
    for (index, run) in runs.iter().enumerate() {
        let mut before = ' ';
        for character in run.text.chars() {
            match character {
                '\n' if before == '\r' => {}
                '\n' | '\r' | '\u{2028}' | '\u{2029}' => paragraphs.push(Vec::new()),
                '\t' => {
                    if let Some(last) = paragraphs.last_mut() {
                        last.extend([(' ', index); crate::rich::TAB]);
                    }
                }
                character if character.is_control() => {}
                character => {
                    if let Some(last) = paragraphs.last_mut() {
                        last.push((character, index));
                    }
                }
            }
            before = character;
        }
    }
    paragraphs
}

/// How wide the widest line of `runs` is and how high all are, without setting them.
pub(crate) fn measured(runs: &[TextRun], setting: &Setting) -> (f32, f32) {
    let mut widest = 0.0_f32;
    let mut count = 0;
    for characters in paragraphs(runs) {
        let paragraph = Paragraph::new(characters, runs, setting);
        let bidi = BidiInfo::new(&paragraph.text, None);
        for (from, to) in paragraph.lines(setting) {
            count += 1;
            let long: f32 = paragraph
                .parts(from, to, &bidi)
                .into_iter()
                .flat_map(|(from, to, leftward)| paragraph.shape(from, to, leftward, setting))
                .map(|glyph| glyph.advance * setting.size)
                .sum();
            widest = widest.max(long);
        }
    }
    (widest, count as f32 * setting.line_height * setting.size)
}

/// Sets `runs` with the first line's top at 0, going down, in lines from 0
/// to `width`.
pub(crate) fn set(pdf: &Pdf, runs: &[TextRun], setting: &Setting, width: f32) -> Set {
    let paragraphs = paragraphs(runs);
    let mut content = String::new();
    let mut lines_drawn = String::new();
    let mut used = Used::default();
    let mut widest = 0.0_f32;
    let mut count = 0;
    let size = setting.size;
    for characters in paragraphs {
        let paragraph = Paragraph::new(characters, runs, setting);
        let bidi = BidiInfo::new(&paragraph.text, None);
        for (from, to) in paragraph.lines(setting) {
            let baseline = -(BASELINE + count as f32 * setting.line_height) * size;
            count += 1;
            // Spaces at the end do not count for where the line is.
            let shown = (from..to)
                .rev()
                .find(|at| !paragraph.characters[*at].1.is_whitespace())
                .map_or(from, |at| at + 1);
            let parts: Vec<(usize, Vec<Glyph>)> = paragraph
                .parts(from, shown, &bidi)
                .into_iter()
                .map(|(from, to, leftward)| (from, paragraph.shape(from, to, leftward, setting)))
                .collect();
            let long: f32 = parts
                .iter()
                .flat_map(|(_, glyphs)| glyphs)
                .map(|glyph| glyph.advance * size)
                .sum();
            widest = widest.max(long);
            let mut x = match setting.align {
                Align::Left => 0.0,
                Align::Center => (width - long) / 2.0,
                Align::Right => width - long,
            };
            for (first, glyphs) in parts {
                let run = &runs[paragraph.runs[first]];
                let source = paragraph.sources[first];
                let start = x;
                let color = run.color.unwrap_or(setting.color);
                let color = format!(
                    "{} {} {} rg",
                    number(color.red),
                    number(color.green),
                    number(color.blue)
                );
                let _ = writeln!(
                    content,
                    "{color}\n/{} {} Tf",
                    name_of(source, setting.own.as_ref()),
                    number(size)
                );
                let known = used.fonts.entry(source).or_default();
                for (place, glyph) in glyphs.iter().enumerate() {
                    if let Source::System(_) = source {
                        // What it stands for goes up to the next glyph's.
                        let next = glyphs
                            .iter()
                            .map(|other| other.from)
                            .filter(|other| *other > glyph.from)
                            .min();
                        let next = next.unwrap_or_else(|| {
                            (glyph.from + 1..shown)
                                .find(|at| {
                                    paragraph.sources[*at] != source
                                        || paragraph.runs[*at] != paragraph.runs[first]
                                })
                                .unwrap_or(glyph.from + 1)
                                .min(glyph.from + 1)
                        });
                        let repeated = glyphs[..place]
                            .last()
                            .is_some_and(|before| before.from == glyph.from);
                        let text = match repeated {
                            true => String::new(),
                            false => paragraph.characters[glyph.from..next]
                                .iter()
                                .map(|(_, character)| *character)
                                .collect(),
                        };
                        known.entry(glyph.code).or_insert(text);
                        let _ = writeln!(
                            content,
                            "1 0 0 1 {} {} Tm <{:04x}> Tj",
                            number(x + glyph.shift.0 * size),
                            number(baseline + glyph.shift.1 * size),
                            glyph.code
                        );
                    }
                    x += glyph.advance * size;
                }
                if !matches!(source, Source::System(_)) {
                    let codes: String = glyphs
                        .iter()
                        .map(|glyph| format!("{:02x}", glyph.code))
                        .collect();
                    let _ = writeln!(
                        content,
                        "1 0 0 1 {} {} Tm <{codes}> Tj",
                        number(start),
                        number(baseline)
                    );
                }
                if run.underline {
                    let _ = writeln!(
                        lines_drawn,
                        "{color} {} {} {} {} re f",
                        number(start),
                        number(baseline - 0.15 * size),
                        number(x - start),
                        number(0.05 * size)
                    );
                }
            }
        }
    }
    let fonts = pdf.dict();
    for (source, glyphs) in used.fonts {
        let name = name_of(source, setting.own.as_ref());
        let font = match source {
            Source::Own => match &setting.own {
                Some(own) => own.object.clone(),
                None => continue,
            },
            Source::Standard(name) => pdf.parse(&standard_font(name)),
            Source::System(id) => match embed(pdf, id, &glyphs, &mut content, &name) {
                Some(font) => font,
                None => continue,
            },
        };
        fonts.put(&name, font);
    }
    if !content.is_empty() {
        content = format!("BT\n{content}ET\n{lines_drawn}");
    }
    Set {
        content,
        fonts,
        width: widest,
        height: (BASELINE + (count.max(1) - 1) as f32 * setting.line_height + 0.25) * size,
    }
}

/// Puts the glyphs used of a system font into the file. The font there keeps
/// the numbers `content` has for them.
fn embed(
    pdf: &Pdf,
    id: fontdb::ID,
    glyphs: &BTreeMap<u16, String>,
    content: &mut String,
    name: &str,
) -> Option<Object> {
    let system = system();
    let label: String = system
        .database
        .face(id)?
        .post_script_name
        .chars()
        .filter(|character| character.is_ascii_alphanumeric() || *character == '-')
        .collect();
    system
        .database
        .with_face_data(id, |data, index| {
            let font = FontRef::from_index(data, index).ok()?;
            let metrics = font.metrics(Size::unscaled(), LocationRef::default());
            let advances = font.glyph_metrics(Size::unscaled(), LocationRef::default());
            let mut numbers = subsetter::GlyphRemapper::new();
            for code in glyphs.keys() {
                numbers.remap(*code);
            }
            let small = subsetter::subset(data, index, &numbers).ok()?;
            *content = renumbered(content, name, &numbers);
            let unit = 1000.0 / f32::from(metrics.units_per_em);
            let is_cff = font.glyf().is_err();
            let file = pdf.add_stream(small, None);
            if is_cff {
                file.put("Subtype", pdf.name("OpenType"));
            }
            let bounds = metrics.bounds.unwrap_or_default();
            let descriptor = pdf.parse(&format!(
                "<</Type/FontDescriptor/FontName/PREVAA+{label}/Flags 4/ItalicAngle 0/StemV 80\
/Ascent {}/Descent {}/CapHeight {}/FontBBox[{} {} {} {}]>>",
                metrics.ascent * unit,
                metrics.descent * unit,
                metrics.cap_height.unwrap_or(metrics.ascent) * unit,
                bounds.x_min * unit,
                bounds.y_min * unit,
                bounds.x_max * unit,
                bounds.y_max * unit,
            ));
            descriptor.put(if is_cff { "FontFile3" } else { "FontFile2" }, file);
            let descriptor = pdf.add(&descriptor);
            let mut widths = String::new();
            let mut characters = String::new();
            for (code, text) in glyphs {
                let new = numbers.get(*code)?;
                let width = advances.advance_width(GlyphId::from(*code)).unwrap_or(0.0);
                let _ = write!(widths, "{new}[{}]", number(width * unit));
                let text: String = text
                    .encode_utf16()
                    .map(|unit| format!("{unit:04x}"))
                    .collect();
                if !text.is_empty() {
                    let _ = writeln!(characters, "<{new:04x}> <{text}>");
                }
            }
            let kind = if is_cff {
                "CIDFontType0"
            } else {
                "CIDFontType2"
            };
            let descendant = pdf.parse(&format!(
                "<</Type/Font/Subtype/{kind}/BaseFont/PREVAA+{label}/DW 1000/W[{widths}]\
/CIDSystemInfo<</Registry(Adobe)/Ordering(Identity)/Supplement 0>>>>"
            ));
            if !is_cff {
                descendant.put("CIDToGIDMap", pdf.name("Identity"));
            }
            descendant.put("FontDescriptor", descriptor);
            let lines: Vec<&str> = characters.lines().collect();
            let mut map = String::from(
                "/CIDInit/ProcSet findresource begin 12 dict begin begincmap\n\
/CMapName/Prev def/CMapType 2 def\n\
1 begincodespacerange <0000> <ffff> endcodespacerange\n",
            );
            for lines in lines.chunks(100) {
                let _ = writeln!(
                    map,
                    "{} beginbfchar\n{}\nendbfchar",
                    lines.len(),
                    lines.join("\n")
                );
            }
            map.push_str("endcmap end end\n");
            let font = pdf.parse(&format!(
                "<</Type/Font/Subtype/Type0/BaseFont/PREVAA+{label}/Encoding/Identity-H>>"
            ));
            let descendants = pdf.array();
            descendants.push(pdf.add(&descendant));
            font.put("DescendantFonts", descendants);
            font.put("ToUnicode", pdf.add_stream(map.into_bytes(), None));
            Some(pdf.add(&font))
        })
        .flatten()
}

/// The content with the glyph numbers of font `name` as in its small copy.
fn renumbered(content: &str, name: &str, numbers: &subsetter::GlyphRemapper) -> String {
    let start = format!("/{name} ");
    let mut inside = false;
    let mut out = String::with_capacity(content.len());
    for line in content.lines() {
        if line.ends_with(" Tf") {
            inside = line.starts_with(&start);
        }
        let code = line
            .strip_suffix("> Tj")
            .filter(|_| inside)
            .and_then(|line| line.rsplit_once('<'))
            .and_then(|(before, code)| {
                let new = numbers.get(u16::from_str_radix(code, 16).ok()?)?;
                Some((before, new))
            });
        match code {
            Some((before, new)) => {
                let _ = writeln!(out, "{before}<{new:04x}> Tj");
            }
            None => {
                out.push_str(line);
                out.push('\n');
            }
        }
    }
    out
}
