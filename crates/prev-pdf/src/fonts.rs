//! Takes letters nothing shows any more out of the fonts in a file.
//!
//! Most files embed only the letters they use, so a font that still has a
//! `Q` when no `Q` is left tells what was under a redaction mark. The font
//! program is one place of several that list its letters: there are also the
//! widths, the names of its codes and the map to Unicode. Each is written
//! anew from what is still shown. Glyphs keep their numbers, so a gap among
//! them can tell that there were others, but not which.

mod cff;
mod names;
pub mod standard;
mod truetype;
mod type1;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::Write;

use crate::content::{Operand, Operations};
use crate::engine::Result;
use crate::erase::{Font, read_letters};
use crate::measure;
use crate::object::{Object, Pdf};
use crate::pdf_annotations::annots;
use crate::redact::{page_content, page_resources, resource};

/// Codes of fonts, by the numbers of the fonts' objects.
pub(crate) type Codes = HashMap<i32, BTreeSet<Vec<u8>>>;

/// Drawings nested deeper than this are not followed.
const DEPTH: usize = 24;

/// Fonts that show more letters than this are too large to check.
const MOST: usize = 4000;

const PROGRAMS: [&str; 3] = ["FontFile", "FontFile2", "FontFile3"];

fn kind(font: &Object) -> Vec<u8> {
    let kind = font.get("Subtype").and_then(|kind| kind.name());
    kind.unwrap_or_default()
}

/// The font itself, or the one that has the letters of a composite one.
fn lettered(font: &Object) -> Object {
    let within = font.get("DescendantFonts").and_then(|fonts| fonts.at(0));
    within.unwrap_or_else(|| font.clone())
}

/// The font's program, with the dictionary and the key it is under.
fn program(font: &Object) -> Option<(Object, &'static str, Object)> {
    let descriptor = lettered(font).get("FontDescriptor")?;
    PROGRAMS.into_iter().find_map(|key| {
        let program = descriptor.get(key).filter(Object::is_stream)?;
        Some((descriptor.clone(), key, program))
    })
}

/// The streams of a page or annotation that draw something, by content and
/// resources.
fn looks(annotation: &Object) -> Vec<Object> {
    let mut looks = Vec::new();
    for (_, look) in annotation
        .get("AP")
        .map(|all| all.entries())
        .unwrap_or_default()
    {
        match look.is_stream() {
            true => looks.push(look),
            false => looks.extend(look.entries().into_iter().map(|(_, look)| look)),
        }
    }
    looks.retain(Object::is_stream);
    looks
}

/// Lists the fonts that resources name, and what they name does in turn.
fn list(resources: &Object, seen: &mut HashSet<i32>, fonts: &mut BTreeMap<i32, Object>) {
    let mut follow = |object: &Object| {
        if object.number().is_none_or(|own| seen.insert(own))
            && let Some(resources) = object.get("Resources")
        {
            list(&resources, seen, fonts);
        }
    };
    let entries = |category: &str| {
        let entries = resources.get(category).map(|all| all.entries());
        entries
            .unwrap_or_default()
            .into_iter()
            .map(|(_, value)| value)
    };
    for drawing in entries("XObject").chain(entries("Pattern")) {
        if drawing.is_stream() {
            follow(&drawing);
        }
    }
    let mut named: Vec<Object> = entries("Font").collect();
    for settings in entries("ExtGState") {
        if let Some(group) = settings.get("SMask").and_then(|mask| mask.get("G")) {
            follow(&group);
        }
        named.extend(settings.get("Font").and_then(|font| font.at(0)));
    }
    for font in &named {
        if kind(font) == b"Type3" {
            follow(font);
        }
    }
    let numbered = named
        .into_iter()
        .filter_map(|font| Some((font.number()?, font)));
    fonts.extend(numbered);
}

/// Reads which codes of some fonts are shown.
struct Reader {
    fonts: HashMap<i32, Font>,
    used: Codes,
    /// Streams read, and the font each began with.
    seen: HashSet<(i32, Option<i32>)>,
}

impl Reader {
    fn names_any(&self, resources: &Object) -> bool {
        let mut fonts = BTreeMap::new();
        list(resources, &mut HashSet::new(), &mut fonts);
        fonts.keys().any(|font| self.fonts.contains_key(font))
    }

    fn read_object(
        &mut self,
        object: &Object,
        around: &Object,
        font: Option<i32>,
        depth: usize,
    ) -> Result<()> {
        let is_form = object.is_stream() && kind(object) != b"Image";
        let is_new = object
            .number()
            .is_none_or(|own| self.seen.insert((own, font)));
        if !is_form || !is_new || depth > DEPTH {
            return Ok(());
        }
        let own = object.get("Resources").filter(Object::is_dict);
        let resources = own.unwrap_or_else(|| around.clone());
        self.read(&object.stream()?, &resources, font, depth)
    }

    fn read(
        &mut self,
        content: &[u8],
        resources: &Object,
        mut font: Option<i32>,
        depth: usize,
    ) -> Result<()> {
        let mut saved = Vec::new();
        // Each font is looked up once by its name.
        let mut known: HashMap<Vec<u8>, Option<i32>> = HashMap::new();
        for operation in Operations::new(content) {
            if let Some(items) = operation.shown().and(operation.operands.last()) {
                let whole = std::slice::from_ref(items);
                let items = match items {
                    Operand::Array(items) => items,
                    _ => whole,
                };
                if let Some(number) = font
                    && let Some(font) = self.fonts.get(&number)
                {
                    let used = self.used.entry(number).or_default();
                    for item in items {
                        if let Operand::Text(text) = item {
                            for code in font.split(text) {
                                if !used.contains(code) {
                                    used.insert(code.to_vec());
                                }
                            }
                        }
                    }
                }
                continue;
            }
            match operation.operator.as_slice() {
                b"q" => saved.push(font),
                b"Q" => font = saved.pop().unwrap_or(font),
                b"Tf" => {
                    if let Some(Operand::Name(name)) = operation.operands.first() {
                        font = match known.get(name) {
                            Some(font) => *font,
                            None => {
                                let named = resource(resources, "Font", name);
                                if let Some(font) = &named {
                                    self.read_drawn(font, resources, depth)?;
                                }
                                let number = named.and_then(|font| font.number());
                                known.insert(name.clone(), number);
                                number
                            }
                        };
                    }
                }
                b"gs" => {
                    let Some(settings) = operation
                        .name()
                        .and_then(|name| resource(resources, "ExtGState", name))
                    else {
                        continue;
                    };
                    if let Some(set) = settings.get("Font").and_then(|set| set.at(0)) {
                        font = set.number();
                    }
                    if let Some(group) = settings.get("SMask").and_then(|mask| mask.get("G")) {
                        self.read_object(&group, resources, None, depth + 1)?;
                    }
                }
                b"Do" | b"scn" | b"SCN" => {
                    let (category, font) = match operation.operator.as_slice() {
                        b"Do" => ("XObject", font),
                        _ => ("Pattern", None),
                    };
                    if let Some(object) = operation
                        .name()
                        .and_then(|name| resource(resources, category, name))
                    {
                        self.read_object(&object, resources, font, depth + 1)?;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// The letters of a font that are drawings can show text themselves.
    fn read_drawn(&mut self, font: &Object, around: &Object, depth: usize) -> Result<()> {
        let is_new = |own: i32| self.seen.insert((own, None));
        if kind(font) != b"Type3" || depth > DEPTH || !font.number().is_none_or(is_new) {
            return Ok(());
        }
        let resources = font.get("Resources").unwrap_or_else(|| around.clone());
        if self.names_any(&resources) {
            for (_, letter) in font
                .get("CharProcs")
                .map(|all| all.entries())
                .unwrap_or_default()
            {
                if letter.is_stream() {
                    self.read(&letter.stream()?, &resources, None, depth + 1)?;
                }
            }
        }
        Ok(())
    }
}

/// Changes to dictionaries that can be taken back.
#[derive(Default)]
struct Changes(Vec<(Object, String, Option<Object>)>);

impl Changes {
    fn set(&mut self, dict: &Object, key: &str, value: Option<Object>) {
        self.0.push((dict.clone(), key.into(), dict.get(key)));
        match value {
            Some(value) => dict.put(key, value),
            None => dict.delete(key),
        }
    }

    fn undo(self) {
        for (dict, key, before) in self.0.into_iter().rev() {
            match before {
                Some(value) => dict.put(&key, value),
                None => dict.delete(&key),
            }
        }
    }
}

/// Takes the letters `taken` out of their fonts where nothing in the file
/// shows them any more.
pub(crate) fn trim(pdf: &Pdf, taken: &Codes) -> Result<()> {
    if taken.is_empty() {
        return Ok(());
    }
    let mut seen = HashSet::new();
    let mut all = BTreeMap::new();
    let pages = pdf.pages();
    for page in pages.iter() {
        list(&page_resources(page), &mut seen, &mut all);
        for look in annots(page).iter().flat_map(looks) {
            if let Some(resources) = look.get("Resources") {
                list(&resources, &mut seen, &mut all);
            }
        }
    }
    // What is typed into a form can need any letter.
    let mut typed = BTreeMap::new();
    if let Some(resources) = pdf
        .catalog()
        .get("AcroForm")
        .and_then(|form| form.get("DR"))
    {
        list(&resources, &mut HashSet::new(), &mut typed);
    }

    // Fonts that share a program are trimmed together.
    let mut groups: BTreeMap<i32, Vec<Object>> = BTreeMap::new();
    for (number, font) in all.iter().chain(&typed) {
        let shared = program(font).and_then(|(_, _, program)| program.number());
        let group = groups.entry(shared.unwrap_or(-number)).or_default();
        if !group.iter().any(|other| other.number() == Some(*number)) {
            group.push(font.clone());
        }
    }
    groups.retain(|_, group| {
        let has = |among: &dyn Fn(&i32) -> bool| {
            group
                .iter()
                .filter_map(Object::number)
                .any(|number| among(&number))
        };
        has(&|number| taken.contains_key(number)) && !has(&|number| typed.contains_key(number))
    });

    let fonts = groups.values().flatten();
    let mut reader = Reader {
        fonts: fonts
            .filter_map(|font| Some((font.number()?, Font::of(font))))
            .collect(),
        used: Codes::new(),
        seen: HashSet::new(),
    };
    for page in pages.iter() {
        let resources = page_resources(page);
        if reader.names_any(&resources) {
            reader.read(&page_content(page)?, &resources, None, 0)?;
        }
        for look in annots(page).iter().flat_map(looks) {
            reader.read_object(&look, &resources, None, 0)?;
        }
    }

    for group in groups.values() {
        let used = |font: &Object| {
            let used = font.number().and_then(|number| reader.used.get(&number));
            used.cloned().unwrap_or_default()
        };
        let group: Vec<(Object, BTreeSet<Vec<u8>>)> = group
            .iter()
            .map(|font| (font.clone(), used(font)))
            .collect();
        let is_done = group.iter().all(|(font, used)| {
            let taken = font.number().and_then(|number| taken.get(&number));
            taken.is_none_or(|taken| taken.is_subset(used))
        });
        if !is_done {
            trim_group(pdf, &group);
        }
    }
    Ok(())
}

/// How the letters of the fonts look, to compare.
fn drawn(group: &[(Object, BTreeSet<Vec<u8>>)]) -> Option<Vec<Vec<u8>>> {
    let draw = |(font, used): &(Object, BTreeSet<Vec<u8>>)| {
        let used: Vec<&[u8]> = used.iter().map(Vec::as_slice).collect();
        measure::letters(font, &used).ok()
    };
    group.iter().map(draw).collect()
}

fn trim_group(pdf: &Pdf, group: &[(Object, BTreeSet<Vec<u8>>)]) {
    if group.iter().any(|(_, used)| used.len() > MOST) {
        return;
    }
    let before = drawn(group);
    let mut changes = Changes::default();
    // Fonts that are the same but for how codes are read share this part.
    let mut numbers: Vec<(Object, Option<BTreeSet<u16>>)> = Vec::new();
    for (font, used) in group {
        trim_letters(pdf, font, used, &mut changes);
        if let Some(descriptor) = lettered(font).get("FontDescriptor") {
            for list in ["CharSet", "CIDSet"] {
                changes.set(&descriptor, list, None);
            }
        }
        if kind(font) == b"Type0" {
            let own = lettered(font);
            let used = numbered(font, used);
            match numbers.iter_mut().find(|(other, _)| other.is_same(&own)) {
                Some((_, all)) => {
                    *all = all.take().zip(used).map(|(all, used)| &all | &used);
                }
                None => numbers.push((own, used)),
            }
        } else {
            trim_simple(pdf, font, used, &mut changes);
        }
    }
    for (font, used) in &numbers {
        if let Some(used) = used {
            trim_numbered(pdf, font, used, &mut changes);
        }
    }
    let is_same = || before.is_some() && drawn(group) == before;
    if !is_same() {
        changes.undo();
        return;
    }
    // The program is a gamble: fonts break the rules in many ways, so it is
    // changed only when every letter still looks as it did.
    let mut changes = Changes::default();
    let Some((_, key, before)) = group.first().and_then(|(font, _)| program(font)) else {
        return;
    };
    let Some(after) = before
        .stream()
        .ok()
        .and_then(|data| trim_program(pdf, group, &numbers, &data, &before))
    else {
        return;
    };
    for (font, _) in group {
        if let Some((descriptor, _, _)) = program(font) {
            changes.set(&descriptor, key, Some(after.clone()));
        }
    }
    if !is_same() {
        changes.undo();
    }
}

/// Writes the font's map to Unicode with only the codes used.
fn trim_letters(pdf: &Pdf, font: &Object, used: &BTreeSet<Vec<u8>>, changes: &mut Changes) {
    let Some(map) = font.get("ToUnicode").filter(Object::is_stream) else {
        return;
    };
    let letters = map
        .stream()
        .map(|map| read_letters(&map))
        .unwrap_or_default();
    let hex = |bytes: &[u8]| -> String { bytes.iter().map(|byte| format!("{byte:02X}")).collect() };
    let kept: Vec<String> = used
        .iter()
        .filter_map(|code| Some(format!("<{}> <{}>", hex(code), hex(letters.get(code)?))))
        .collect();
    let mut lengths: Vec<usize> = used.iter().map(Vec::len).collect();
    lengths.sort_unstable();
    lengths.dedup();
    let mut out = String::from(
        "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CIDSystemInfo \
<< /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /Adobe-Identity-UCS def\n\
/CMapType 2 def\n",
    );
    let _ = writeln!(out, "{} begincodespacerange", lengths.len());
    for length in lengths {
        let _ = writeln!(out, "<{}> <{}>", "00".repeat(length), "FF".repeat(length));
    }
    out.push_str("endcodespacerange\n");
    for some in kept.chunks(100) {
        let _ = writeln!(
            out,
            "{} beginbfchar\n{}\nendbfchar",
            some.len(),
            some.join("\n")
        );
    }
    out.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
    changes.set(
        font,
        "ToUnicode",
        Some(pdf.add_stream(out.into_bytes(), None)),
    );
}

/// The names a font's `/Differences` give codes.
fn differences(font: &Object) -> BTreeMap<u8, Vec<u8>> {
    let mut names = BTreeMap::new();
    let list = font
        .get("Encoding")
        .and_then(|encoding| encoding.get("Differences"));
    let mut code = 0;
    for item in list.map(|list| list.items()).unwrap_or_default() {
        if let Some(next) = item.whole() {
            code = next;
        } else if let Some(name) = item.name() {
            if let Ok(code) = u8::try_from(code) {
                names.insert(code, name);
            }
            code += 1;
        }
    }
    names
}

/// Writes the lists of a font of up to 256 letters anew.
fn trim_simple(pdf: &Pdf, font: &Object, used: &BTreeSet<Vec<u8>>, changes: &mut Changes) {
    let used: BTreeSet<u8> = used
        .iter()
        .filter_map(|code| code.first().copied())
        .collect();
    if let Some(widths) = font.get("Widths").filter(|widths| widths.len() > 0) {
        let first = font
            .get("FirstChar")
            .and_then(|first| first.int())
            .unwrap_or(0);
        let from = i32::from(used.first().copied().unwrap_or(0));
        let to = i32::from(used.last().copied().unwrap_or(0));
        let kept = pdf.array();
        for code in from..=to {
            let is_used = used.contains(&(code as u8));
            let width = usize::try_from(code - first)
                .ok()
                .and_then(|at| widths.at(at));
            // One the font leaves out has the width for those.
            let width = width.or_else(|| font.get("FontDescriptor")?.get("MissingWidth"));
            kept.push(width.filter(|_| is_used).unwrap_or_else(|| pdf.int(0)));
        }
        changes.set(font, "FirstChar", Some(pdf.int(from)));
        changes.set(font, "LastChar", Some(pdf.int(to)));
        changes.set(font, "Widths", Some(kept));
    }
    let names = differences(font);
    if names.is_empty() {
        return;
    }
    let kept = pdf.array();
    let mut next = None;
    for (code, name) in names.iter().filter(|(code, _)| used.contains(code)) {
        if next != Some(*code) {
            kept.push(pdf.int((*code).into()));
        }
        kept.push(pdf.name(name));
        next = code.checked_add(1);
    }
    if let Some(encoding) = font.get("Encoding") {
        let encoding = encoding.copy();
        encoding.put("Differences", kept);
        changes.set(font, "Encoding", Some(encoding));
    }
    if kind(font) != b"Type3" {
        return;
    }
    // Its letters are drawings under these names.
    let kept = pdf.dict();
    let mut drawings = HashSet::new();
    for (name, letter) in font
        .get("CharProcs")
        .map(|all| all.entries())
        .unwrap_or_default()
    {
        if names
            .iter()
            .any(|(code, own)| *own == name && used.contains(code))
        {
            let content = letter.stream().unwrap_or_default();
            let shown = Operations::new(&content).filter(|operation| operation.operator == b"Do");
            drawings.extend(shown.filter_map(|operation| operation.name().map(<[u8]>::to_vec)));
            kept.put(name, letter);
        }
    }
    changes.set(font, "CharProcs", Some(kept));
    if let Some(resources) = font.get("Resources")
        && let Some(all) = resources.get("XObject")
    {
        let kept = pdf.dict();
        for (name, drawing) in all.entries() {
            if drawings.contains(&name) {
                kept.put(name, drawing);
            }
        }
        let resources = resources.copy();
        resources.put("XObject", kept);
        changes.set(font, "Resources", Some(resources));
    }
}

/// The numbers of the letters behind the codes of a composite font, where
/// they are the same.
fn numbered(font: &Object, used: &BTreeSet<Vec<u8>>) -> Option<BTreeSet<u16>> {
    let encoding = font.get("Encoding")?.name()?;
    if !matches!(&encoding[..], b"Identity-H" | b"Identity-V") {
        return None;
    }
    let number = |code: &Vec<u8>| Some(u16::from_be_bytes(*code.first_chunk()?));
    Some(used.iter().filter_map(number).collect())
}

/// Writes the lists of a font with many letters anew.
fn trim_numbered(pdf: &Pdf, font: &Object, used: &BTreeSet<u16>, changes: &mut Changes) {
    if let Some(widths) = font.get("W") {
        let items = widths.items();
        let kept = pdf.array();
        let put = |number: i32, width: Option<Object>| {
            if let (Ok(short), Some(width)) = (u16::try_from(number), width)
                && used.contains(&short)
            {
                let one = pdf.array();
                one.push(width);
                kept.push(pdf.int(number));
                kept.push(one);
            }
        };
        let mut at = 0;
        while let (Some(first), Some(next)) = (items.get(at), items.get(at + 1)) {
            let first = first.int().unwrap_or(0);
            if next.is_array() {
                for (offset, width) in next.items().into_iter().enumerate() {
                    put(first + offset as i32, Some(width));
                }
                at += 2;
            } else {
                let last = next.int().unwrap_or(0).min(0xffff);
                for number in first.max(0)..=last {
                    put(number, items.get(at + 2).cloned());
                }
                at += 3;
            }
        }
        changes.set(font, "W", Some(kept));
    }
    if let Some(map) = font.get("CIDToGIDMap").filter(Object::is_stream)
        && let Ok(glyphs) = map.stream()
    {
        let last = used.last().map_or(0, |last| usize::from(*last) + 1);
        let mut kept = vec![0; last * 2];
        for number in used {
            let at = usize::from(*number) * 2;
            if let Some(glyph) = glyphs.get(at..at + 2) {
                kept[at..at + 2].copy_from_slice(glyph);
            }
        }
        changes.set(font, "CIDToGIDMap", Some(pdf.add_stream(kept, None)));
    }
}

/// What a letter of a simple font can be called.
fn called(font: &Object, own: &HashMap<u8, Vec<u8>>, code: u8) -> Vec<Vec<u8>> {
    if let Some(name) = differences(font).remove(&code) {
        return vec![name];
    }
    let encoding = font.get("Encoding");
    let base = encoding.and_then(|encoding| {
        let base = encoding.name();
        base.or_else(|| encoding.get("BaseEncoding")?.name())
    });
    let named = match base.as_deref() {
        Some(b"WinAnsiEncoding") => names::windows(code),
        Some(b"MacRomanEncoding") => names::macintosh(code),
        Some(b"StandardEncoding") => names::standard(code),
        _ => None,
    };
    let named = named.map(|name| name.as_bytes().to_vec());
    named.into_iter().chain(own.get(&code).cloned()).collect()
}

/// The glyphs a simple font's letters can be in a TrueType font. Readers do
/// not agree on where to look, so it is all of them.
fn glyphs_of(program: &truetype::Font, font: &Object, used: &BTreeSet<u8>) -> HashSet<u16> {
    let mut glyphs = HashSet::new();
    let letters = font
        .get("ToUnicode")
        .and_then(|map| map.stream().ok())
        .map(|map| read_letters(&map))
        .unwrap_or_default();
    let (maps, own) = (program.maps(), program.names());
    let is_plain = font.get("Encoding").is_none();
    for code in used {
        let mut named = called(font, &HashMap::new(), *code);
        if named.is_empty() {
            named.extend(names::standard(*code).map(|name| name.as_bytes().to_vec()));
        }
        let text = named
            .iter()
            .filter_map(|name| std::str::from_utf8(name).ok());
        let mut characters: Vec<u32> = text.filter_map(names::character).collect();
        if let Some([high, low]) = letters.get(&[*code][..]).map(Vec::as_slice) {
            characters.push(u16::from_be_bytes([*high, *low]).into());
        }
        if characters.is_empty() || is_plain {
            characters.push(names::windows_character(*code));
        }
        let code = u32::from(*code);
        for map in &maps {
            let codes = match (map.platform, map.encoding) {
                (3, 0) => vec![code, 0xf000 | code, 0xf100 | code, 0xf200 | code],
                (1, _) => {
                    let is_named = |code: &u32| {
                        let name = names::macintosh(*code as u8);
                        name.is_some_and(|name| named.iter().any(|own| own == name.as_bytes()))
                    };
                    (0..=255).filter(is_named).chain([code]).collect()
                }
                _ => characters.clone(),
            };
            glyphs.extend(codes.iter().filter_map(|code| map.glyphs.get(code)));
        }
        for (glyph, name) in own.iter().enumerate() {
            if named.contains(name) {
                glyphs.insert(glyph as u16);
            }
        }
    }
    glyphs
}

/// The font program without the letters nothing in the group uses.
fn trim_program(
    pdf: &Pdf,
    group: &[(Object, BTreeSet<Vec<u8>>)],
    numbers: &[(Object, Option<BTreeSet<u16>>)],
    data: &[u8],
    before: &Object,
) -> Option<Object> {
    let simple = || {
        let fonts = group.iter().filter(|(font, _)| kind(font) != b"Type0");
        fonts.map(|(font, used)| {
            let used: BTreeSet<u8> = used
                .iter()
                .filter_map(|code| code.first().copied())
                .collect();
            (font, used)
        })
    };
    let outlines = truetype::Font::of(data);
    let compact = match &outlines {
        Some(outlines) => outlines.compact(),
        None => Some(data).filter(|data| data.first() == Some(&1)),
    };
    let compact = compact.and_then(cff::Font::of);

    let stream = |data: Vec<u8>, lengths: &[usize]| {
        let stream = pdf.add_stream(data, Some(before));
        for (at, length) in lengths.iter().enumerate() {
            stream.put(format!("Length{}", at + 1), pdf.int(*length as i32));
        }
        stream
    };
    if outlines.is_none() && compact.is_none() {
        let length = before.get("Length2").and_then(|length| length.int());
        let length = length.and_then(|length| usize::try_from(length).ok());
        let program = type1::Font::of(data, length.filter(|length| *length > 0))?;
        let own = program.encoding();
        let kept = simple()
            .flat_map(|(font, used)| {
                let named = |code| called(font, &own, code);
                used.into_iter().flat_map(named).collect::<Vec<_>>()
            })
            .collect();
        let trimmed = program.trimmed(&kept);
        return Some(stream(trimmed.data, &trimmed.lengths));
    }

    let mut kept = HashSet::new();
    for (font, used) in numbers {
        let map = font.get("CIDToGIDMap").filter(Object::is_stream);
        let map = map.and_then(|map| map.stream().ok());
        for number in used.as_ref()? {
            match (&map, &compact) {
                (Some(map), _) => {
                    let at = usize::from(*number) * 2;
                    let glyph = map.get(at..at + 2)?;
                    kept.insert(u16::from_be_bytes([glyph[0], glyph[1]]));
                }
                (None, Some(compact)) if compact.is_numbered => {
                    let glyph = compact.ids.iter().position(|id| id == number);
                    kept.extend(glyph.map(|glyph| glyph as u16));
                }
                _ => {
                    kept.insert(*number);
                }
            }
        }
    }
    for (font, used) in simple() {
        if let Some(outlines) = &outlines {
            kept.extend(glyphs_of(outlines, font, &used));
        }
        if let Some(compact) = &compact {
            let own = compact.encoding();
            let named: HashMap<&[u8], usize> = (0..compact.glyphs())
                .filter_map(|glyph| Some((compact.glyph_name(glyph)?, glyph)))
                .collect();
            for code in used {
                let names = called(font, &HashMap::new(), code);
                let glyphs = names.iter().filter_map(|name| named.get(&name[..]));
                let glyphs = glyphs.chain(own.get(&code)).map(|glyph| *glyph as u16);
                kept.extend(glyphs);
            }
        }
    }
    Some(match (&outlines, &compact) {
        (Some(outlines), _) => {
            let data = outlines.trimmed(&kept)?;
            let length = data.len();
            match before.get("Length1") {
                Some(_) => stream(data, &[length]),
                None => stream(data, &[]),
            }
        }
        (None, compact) => stream(compact.as_ref()?.trimmed(&kept)?, &[]),
    })
}
