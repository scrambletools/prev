//! Applying redaction marks with MuPDF, and removing what MuPDF leaves.
//!
//! MuPDF takes text, image pixels and covered drawings out of the page's
//! content and out of the form drawings the page uses. Left to prev are the
//! places a reader does not see under the mark:
//!
//! - form fields, notes and other annotations;
//! - text for screen readers and copying (`/ActualText`, `/Alt`), beside the
//!   content or in the structure tree;
//! - tiling patterns and soft masks, which have content of their own;
//! - drawings and images the page no longer uses but another page's
//!   resources still name, which would keep them in the file;
//! - the page's thumbnail and other programs' private copies of it.

use std::collections::{HashMap, HashSet};

use mupdf::Buffer;
use mupdf::pdf::{
    PdfDocument, PdfObject, PdfRedactImageMethod, PdfRedactLineArtMethod, PdfRedactOptions,
    PdfRedactTextMethod,
};

use crate::content::{Edits, Entry, Operand, Operation, Operations};
use crate::engine::{Error, Result};

/// Text, images and drawings touching a mark are removed; the marks become
/// black boxes.
const PAGE: PdfRedactOptions = PdfRedactOptions {
    black_boxes: true,
    image_method: PdfRedactImageMethod::Pixels,
    line_art: PdfRedactLineArtMethod::RemoveIfCovered,
    text: PdfRedactTextMethod::Remove,
};

/// The same for a pattern's tile or a soft mask.
const INNER: PdfRedactOptions = PdfRedactOptions {
    black_boxes: false,
    ..PAGE
};

/// For a tile that also shows whole elsewhere on the page, where its
/// images and drawings can be seen anyway: a texture stays as it is.
const REPEATED: PdfRedactOptions = PdfRedactOptions {
    black_boxes: false,
    image_method: PdfRedactImageMethod::None,
    line_art: PdfRedactLineArtMethod::None,
    text: PdfRedactTextMethod::Remove,
};

/// Entries that say in words what content shows.
const SPOKEN: [&str; 3] = ["ActualText", "Alt", "E"];

/// Names prev gives marked content while a page is redacted, to find it
/// again after.
const TAG: &str = "PrevRedact";

/// Drawings nested deeper than this are not followed.
const DEPTH: usize = 24;

/// Tiles of a pattern looked at one by one, for each mark.
const TILES: f64 = 256.0;

fn engine_error(error: mupdf::Error) -> Error {
    Error::Engine(error.to_string())
}

/// Applies the marks on every page. Returns how many there were.
pub(crate) fn apply(document: &mut PdfDocument) -> Result<usize> {
    let count = document.page_count().map_err(engine_error)?;
    let mut applied = 0;
    let mut pages = HashMap::new();
    let mut gone = Gone::default();
    for index in 0..count {
        let mut page = document.find_page(index).map_err(engine_error)?;
        let marks = Marks::on(&page)?;
        if marks.count == 0 {
            continue;
        }
        gone.list_page(&page)?;
        let mut removed: HashSet<i32> = annotations(&page)?.iter().filter_map(number).collect();
        removed.extend(remove_annotations(document, &mut page, &marks)?);
        let content = redact_page(document, index, &mut page, &marks)?;
        // Not what is still there. MuPDF removes some itself, such as links.
        for kept in annotations(&page)?.iter().filter_map(number) {
            removed.remove(&kept);
        }
        gone.objects.extend(removed);
        for key in ["Thumb", "PieceInfo", "Metadata", "AF"] {
            delete(&mut page, key)?;
        }
        if let Some(number) = number(&page) {
            pages.insert(number, content);
        }
        applied += marks.count;
    }
    if applied > 0 {
        silence_structure(document, &pages, &gone.objects)?;
        gone.erase(document)?;
    }
    Ok(applied)
}

// Small helpers over MuPDF's objects.

fn get(object: &PdfObject, key: &str) -> Result<Option<PdfObject>> {
    object.get_dict(key).map_err(engine_error)
}

fn put(object: &mut PdfObject, key: &str, value: PdfObject) -> Result<()> {
    object.dict_put(key, value).map_err(engine_error)
}

fn delete(object: &mut PdfObject, key: &str) -> Result<()> {
    object.dict_delete(key).map_err(engine_error)
}

/// Another reference to the same object, or a copy of one that is written
/// out in place: a change to that would not reach the document.
fn clone(object: &PdfObject) -> Result<PdfObject> {
    object.try_clone().map_err(engine_error)
}

/// The object's number when it is a reference.
fn number(object: &PdfObject) -> Option<i32> {
    object.as_indirect().ok().filter(|number| *number > 0)
}

fn is_dict(object: &PdfObject) -> bool {
    object.is_dict().unwrap_or(false)
}

fn is_stream(object: &PdfObject) -> bool {
    object.is_stream().unwrap_or(false)
}

fn name(object: &PdfObject, key: &str) -> Vec<u8> {
    get(object, key)
        .ok()
        .flatten()
        .filter(|value| value.is_name().unwrap_or(false))
        .and_then(|value| value.as_name().ok())
        .unwrap_or_default()
}

fn integer(object: &PdfObject, key: &str) -> Option<i32> {
    get(object, key)
        .ok()?
        .filter(|value| value.is_number().unwrap_or(false))?
        .as_int()
        .ok()
}

fn real(object: &PdfObject, key: &str) -> Option<f64> {
    get(object, key).ok()??.as_float().ok().map(f64::from)
}

fn items(array: &PdfObject) -> Result<Vec<PdfObject>> {
    if !array.is_array().map_err(engine_error)? {
        return Ok(Vec::new());
    }
    let mut items = Vec::new();
    for index in 0..array.len().map_err(engine_error)? {
        items.extend(array.get_array(index as i32).map_err(engine_error)?);
    }
    Ok(items)
}

fn entries(dict: &PdfObject) -> Result<Vec<(PdfObject, PdfObject)>> {
    if !is_dict(dict) {
        return Ok(Vec::new());
    }
    let mut entries = Vec::new();
    for index in 0..dict.dict_len().map_err(engine_error)? as i32 {
        // MuPDF has no object for `null`, which is the same as no entry.
        if let (Some(key), Some(value)) = (
            dict.get_dict_key(index).map_err(engine_error)?,
            dict.get_dict_val(index).map_err(engine_error)?,
        ) {
            entries.push((key, value));
        }
    }
    Ok(entries)
}

fn numbers<const N: usize>(object: &PdfObject, key: &str) -> Option<[f64; N]> {
    let array = get(object, key).ok()??;
    if !array.is_array().ok()? || array.len().ok()? < N {
        return None;
    }
    let mut numbers = [0.0; N];
    for (index, number) in numbers.iter_mut().enumerate() {
        *number = f64::from(array.get_array(index as i32).ok()??.as_float().ok()?);
    }
    Some(numbers)
}

/// An entry of a resource dictionary, with its key object.
fn resource(
    resources: &PdfObject,
    category: &str,
    name: &[u8],
) -> Result<Option<(PdfObject, PdfObject)>> {
    let Some(dict) = get(resources, category)? else {
        return Ok(None);
    };
    Ok(entries(&dict)?
        .into_iter()
        .find(|(key, _)| key.as_name().is_ok_and(|key| key == name)))
}

fn buffer(bytes: &[u8]) -> Result<Buffer> {
    Buffer::from_bytes(bytes).map_err(engine_error)
}

/// The page's content, its streams joined.
fn page_content(page: &PdfObject) -> Result<Vec<u8>> {
    let Some(contents) = get(page, "Contents")? else {
        return Ok(Vec::new());
    };
    if is_stream(&contents) {
        return contents.read_stream().map_err(engine_error);
    }
    let mut joined = Vec::new();
    for part in items(&contents)? {
        if is_stream(&part) {
            joined.extend(part.read_stream().map_err(engine_error)?);
            joined.push(b'\n');
        }
    }
    Ok(joined)
}

fn page_resources(document: &PdfDocument, page: &PdfObject) -> Result<PdfObject> {
    match page
        .get_dict_inheritable("Resources")
        .map_err(engine_error)?
        .filter(is_dict)
    {
        Some(resources) => Ok(resources),
        None => document.new_dict().map_err(engine_error),
    }
}

/// A box, `x0 <= x1` and `y0 <= y1`, in the space of some content.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Area {
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
}

impl Area {
    fn around(points: &[(f64, f64)]) -> Self {
        let mut area = Area {
            x0: f64::INFINITY,
            y0: f64::INFINITY,
            x1: f64::NEG_INFINITY,
            y1: f64::NEG_INFINITY,
        };
        for (x, y) in points {
            area.x0 = area.x0.min(*x);
            area.y0 = area.y0.min(*y);
            area.x1 = area.x1.max(*x);
            area.y1 = area.y1.max(*y);
        }
        area
    }

    fn of([a, b, c, d]: [f64; 4]) -> Self {
        Area::around(&[(a, b), (c, d)])
    }

    fn and(self, other: Area) -> Self {
        Area {
            x0: self.x0.max(other.x0),
            y0: self.y0.max(other.y0),
            x1: self.x1.min(other.x1),
            y1: self.y1.min(other.y1),
        }
    }

    /// Whether the areas share more than an edge. A line has no width but
    /// is still touched.
    fn touches(self, other: Area) -> bool {
        let both = self.and(other);
        both.x0 <= both.x1
            && both.y0 <= both.y1
            && (both.x0 < both.x1 || self.x0 == self.x1)
            && (both.y0 < both.y1 || self.y0 == self.y1)
    }

    fn covers(self, other: Area) -> bool {
        self.x0 <= other.x0 && self.y0 <= other.y0 && self.x1 >= other.x1 && self.y1 >= other.y1
    }

    fn moved(self, x: f64, y: f64) -> Self {
        Area {
            x0: self.x0 + x,
            y0: self.y0 + y,
            x1: self.x1 + x,
            y1: self.y1 + y,
        }
    }

    /// Without its outer edge, so that touching a neighbor's box by a hair
    /// does not count.
    fn inside(self) -> Self {
        let x = ((self.x1 - self.x0) / 10.0).min(1.0);
        let y = ((self.y1 - self.y0) / 10.0).min(1.0);
        Area {
            x0: self.x0 + x,
            y0: self.y0 + y,
            x1: self.x1 - x,
            y1: self.y1 - y,
        }
    }

    fn corners(self) -> [(f64, f64); 4] {
        [
            (self.x0, self.y0),
            (self.x1, self.y0),
            (self.x1, self.y1),
            (self.x0, self.y1),
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Matrix([f64; 6]);

impl Matrix {
    const IDENTITY: Matrix = Matrix([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);

    /// The matrix under an object's `/Matrix`.
    fn of(object: &PdfObject) -> Self {
        numbers(object, "Matrix").map_or(Matrix::IDENTITY, Matrix)
    }

    /// This matrix, then `next`.
    fn then(self, next: Matrix) -> Self {
        let ([a, b, c, d, e, f], [g, h, i, j, k, l]) = (self.0, next.0);
        Matrix([
            a * g + b * i,
            a * h + b * j,
            c * g + d * i,
            c * h + d * j,
            e * g + f * i + k,
            e * h + f * j + l,
        ])
    }

    fn point(self, (x, y): (f64, f64)) -> (f64, f64) {
        let [a, b, c, d, e, f] = self.0;
        (a * x + c * y + e, b * x + d * y + f)
    }

    fn area(self, area: Area) -> Area {
        Area::around(&area.corners().map(|corner| self.point(corner)))
    }

    fn inverse(self) -> Option<Self> {
        let [a, b, c, d, e, f] = self.0;
        let determinant = a * d - b * c;
        if !determinant.is_normal() {
            return None;
        }
        let [a, b, c, d] = [d, -b, -c, a].map(|value| value / determinant);
        Some(Matrix([a, b, c, d, -(e * a + f * c), -(e * b + f * d)]))
    }
}

/// The marks on a page, in its user space.
struct Marks {
    /// How many marks there are; one can have several boxes.
    count: usize,
    areas: Vec<Area>,
}

/// The boxes of an annotation's `/QuadPoints`, or its `/Rect`.
fn boxes(annotation: &PdfObject) -> Result<Vec<Area>> {
    let mut boxes = Vec::new();
    if let Some(quads) = get(annotation, "QuadPoints")? {
        let values: Vec<f64> = items(&quads)?
            .iter()
            .map(|value| f64::from(value.as_float().unwrap_or(0.0)))
            .collect();
        for quad in values.as_chunks::<8>().0 {
            let [a, b, c, d, e, f, g, h] = *quad;
            let points = [(a, b), (c, d), (e, f), (g, h)];
            boxes.push(Area::around(&points));
        }
    }
    if boxes.is_empty() {
        boxes.extend(numbers(annotation, "Rect").map(Area::of));
    }
    Ok(boxes)
}

fn annotations(page: &PdfObject) -> Result<Vec<PdfObject>> {
    match get(page, "Annots")? {
        Some(annotations) => Ok(items(&annotations)?.into_iter().filter(is_dict).collect()),
        None => Ok(Vec::new()),
    }
}

impl Marks {
    fn on(page: &PdfObject) -> Result<Self> {
        let mut marks = Marks {
            count: 0,
            areas: Vec::new(),
        };
        for annotation in annotations(page)? {
            if name(&annotation, "Subtype") == b"Redact" {
                marks.count += 1;
                marks.areas.extend(boxes(&annotation)?);
            }
        }
        Ok(marks)
    }
}

fn touch(marks: &[Area], area: Area) -> bool {
    marks.iter().any(|mark| area.touches(*mark))
}

// Annotations and form fields.

/// Entries of a note with its text, or what else says it.
const NOTE_TEXT: [&str; 4] = ["Contents", "RC", "Popup", "AF"];

/// Removes the annotations and form fields under the marks. A highlight,
/// shape or drawing only partly under one stays, as it can still be seen,
/// but its note goes. Returns the numbers of the objects that must not stay
/// in the file.
fn remove_annotations(
    document: &PdfDocument,
    page: &mut PdfObject,
    marks: &Marks,
) -> Result<HashSet<i32>> {
    let mut all = annotations(page)?;
    let mut removed = HashSet::new();
    let mut fields = Vec::new();
    // Positions in `all` that go.
    let mut going = HashSet::new();
    // Those whose replies and pop-up windows go too.
    let mut silenced = HashSet::new();
    for (index, annotation) in all.iter_mut().enumerate() {
        let subtype = name(annotation, "Subtype");
        if matches!(subtype.as_slice(), b"Redact" | b"Popup") {
            continue;
        }
        let boxes = boxes(annotation)?;
        if !boxes.iter().any(|area| touch(&marks.areas, area.inside())) {
            continue;
        }
        let drawn = matches!(
            subtype.as_slice(),
            b"Highlight"
                | b"Underline"
                | b"Squiggly"
                | b"StrikeOut"
                | b"Square"
                | b"Circle"
                | b"Line"
                | b"Polygon"
                | b"PolyLine"
                | b"Ink"
        );
        let covered = boxes
            .iter()
            .all(|area| marks.areas.iter().any(|mark| mark.covers(area.inside())));
        silenced.extend(number(annotation));
        if drawn && !covered {
            if let Some(popup) = get(annotation, "Popup")? {
                removed.extend(number(&popup));
            }
            for key in NOTE_TEXT {
                delete(annotation, key)?;
            }
            continue;
        }
        going.insert(index);
        if subtype == b"Widget" {
            fields.push(clone(annotation)?);
        }
    }
    // Replies to what went, replies to those, and their pop-up windows.
    loop {
        let before = going.len();
        for (index, annotation) in all.iter().enumerate() {
            if going.contains(&index) {
                continue;
            }
            for key in ["IRT", "Parent"] {
                let is_popup = name(annotation, "Subtype") == b"Popup";
                if is_popup != (key == "Parent") {
                    continue;
                }
                let about = get(annotation, key)?.and_then(|about| number(&about));
                if about.is_some_and(|about| silenced.contains(&about)) {
                    going.insert(index);
                    silenced.extend(number(annotation));
                }
            }
        }
        if going.len() == before {
            break;
        }
    }
    if going.is_empty() {
        return Ok(removed);
    }
    let mut kept = document.new_array().map_err(engine_error)?;
    for (index, annotation) in all.iter().enumerate() {
        if going.contains(&index) {
            removed.extend(number(annotation));
            if let Some(popup) = get(annotation, "Popup")? {
                removed.extend(number(&popup));
            }
        } else {
            kept.array_push(clone(annotation)?).map_err(engine_error)?;
        }
    }
    put(page, "Annots", kept)?;
    remove_fields(document, fields, &mut removed)?;
    Ok(removed)
}

/// Whether a form field's box can be seen somewhere.
fn is_shown(widget: &PdfObject) -> bool {
    const HIDDEN: i32 = 1 << 1;
    const NO_VIEW: i32 = 1 << 5;
    integer(widget, "F").unwrap_or(0) & (HIDDEN | NO_VIEW) == 0
}

/// Whether any of a field's boxes, or those of fields under it, shows.
fn any_shown(field: &PdfObject, depth: usize) -> Result<bool> {
    let kids = match get(field, "Kids")? {
        Some(kids) => items(&kids)?,
        None => return Ok(is_shown(field)),
    };
    for kid in kids {
        if depth < DEPTH && any_shown(&kid, depth + 1)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Takes form boxes out of their form, with every field left without a box
/// that shows its value.
fn remove_fields(
    document: &PdfDocument,
    fields: Vec<PdfObject>,
    removed: &mut HashSet<i32>,
) -> Result<()> {
    let form = document
        .catalog()
        .and_then(|catalog| catalog.get_dict("AcroForm"))
        .map_err(engine_error)?
        .filter(is_dict);
    if fields.is_empty() {
        return Ok(());
    }
    for field in fields {
        let mut field = field;
        for _ in 0..DEPTH {
            let own = number(&field);
            removed.extend(own);
            let Some(parent) = get(&field, "Parent")?.filter(is_dict) else {
                break;
            };
            if let (Some(mut kids), Some(own)) = (get(&parent, "Kids")?, own) {
                remove_references(&mut kids, &HashSet::from([own]))?;
            }
            if any_shown(&parent, 0)? {
                break;
            }
            // Only hidden boxes are left, if any: they go with the field.
            remove_kids(&parent, removed, 0)?;
            field = parent;
        }
    }
    let Some(mut form) = form else { return Ok(()) };
    for key in ["Fields", "CO"] {
        if let Some(mut list) = get(&form, key)? {
            remove_references(&mut list, removed)?;
        }
    }
    // Another copy of every value. Without it the form is a plain one.
    delete(&mut form, "XFA")
}

fn remove_kids(field: &PdfObject, removed: &mut HashSet<i32>, depth: usize) -> Result<()> {
    if let Some(kids) = get(field, "Kids")?.filter(|_| depth < DEPTH) {
        for kid in items(&kids)? {
            removed.extend(number(&kid));
            remove_kids(&kid, removed, depth + 1)?;
        }
    }
    Ok(())
}

fn remove_references(list: &mut PdfObject, removed: &HashSet<i32>) -> Result<()> {
    if !list.is_array().map_err(engine_error)? {
        return Ok(());
    }
    for index in (0..list.len().map_err(engine_error)?).rev() {
        let item = list.get_array(index as i32).map_err(engine_error)?;
        if item
            .and_then(|item| number(&item))
            .is_some_and(|number| removed.contains(&number))
        {
            list.array_delete(index as i32).map_err(engine_error)?;
        }
    }
    Ok(())
}

// Content.

/// A stretch of marked content before the page is redacted.
struct Marked {
    /// The form drawing it is in, or `None` for the page itself.
    form: Option<i32>,
    mcid: Option<i32>,
    /// The bytes of the text it shows.
    text: Vec<u8>,
    /// Whether an image or drawing in it is under a mark.
    touched: bool,
}

/// What redaction did to a page's marked content.
#[derive(Default)]
struct Outcome {
    /// Marked content that lost something, by form drawing and number.
    touched: HashSet<(Option<i32>, i32)>,
    /// The form drawings that take the place of others.
    replaced: HashMap<i32, i32>,
}

/// Follows the state of a content stream, as far as redaction needs it.
#[derive(Clone)]
struct State {
    ctm: Matrix,
    clip: Area,
    line_width: f64,
    /// Names of the patterns painted with.
    fill: Option<Vec<u8>>,
    stroke: Option<Vec<u8>>,
}

/// How a pattern is used in a stream: where it is painted.
#[derive(Default)]
struct Painted(Vec<Area>);

/// What a stream shows, for the marked content around it.
#[derive(Default)]
struct Trace {
    text: Vec<u8>,
    touched: bool,
}

/// A content stream made ready: its marked content tagged, and what is
/// under the marks taken out of its patterns and soft masks.
struct Prepared {
    /// The new content and resources, when they differ.
    changed: Option<(Vec<u8>, PdfObject)>,
    trace: Trace,
}

struct Preparer<'a> {
    document: &'a mut PdfDocument,
    /// The page's index; its object is borrowed to redact other content.
    index: i32,
    page: PdfObject,
    marked: Vec<Marked>,
    /// The form drawings and patterns being read, against loops.
    inside: Vec<i32>,
}

/// Puts entries into a copy of a resource dictionary, copying the
/// dictionaries in it as they change, so that other pages keep theirs.
struct Resources {
    dict: PdfObject,
    copied: HashSet<&'static str>,
}

impl Resources {
    fn new(from: &PdfObject) -> Result<Self> {
        Ok(Self {
            dict: from.copy_dict().map_err(engine_error)?,
            copied: HashSet::new(),
        })
    }

    fn set(&mut self, category: &'static str, key: PdfObject, value: PdfObject) -> Result<()> {
        if self.copied.insert(category)
            && let Some(shared) = get(&self.dict, category)?
        {
            put(
                &mut self.dict,
                category,
                shared.copy_dict().map_err(engine_error)?,
            )?;
        }
        let mut dict = get(&self.dict, category)?
            .ok_or_else(|| Error::Engine(format!("the page has no {category} resources")))?;
        dict.dict_put(key, value).map_err(engine_error)
    }
}

/// Writes an operand found in a dictionary object the way content streams
/// have them. `None` for what they cannot hold.
fn written(value: &PdfObject) -> Option<Vec<u8>> {
    if value.is_string().ok()? {
        let mut out = b"<".to_vec();
        for byte in value.as_bytes().ok()? {
            out.extend(format!("{byte:02x}").bytes());
        }
        out.push(b'>');
        return Some(out);
    }
    value
        .is_int()
        .ok()?
        .then(|| value.as_int().ok())?
        .map(|value| value.to_string().into_bytes())
}

fn is_spoken(key: &[u8]) -> bool {
    SPOKEN.iter().any(|spoken| spoken.as_bytes() == key)
}

fn entry<'a>(entries: &'a [Entry], key: &str) -> Option<&'a Operand> {
    entries
        .iter()
        .find(|entry| entry.key == key.as_bytes())
        .map(|entry| &entry.value)
}

impl Preparer<'_> {
    /// Gives marked content a tag to find it by, when it has a number or
    /// words of its own. Returns its place in `marked`.
    fn tag(
        &mut self,
        operation: &Operation,
        resources: &PdfObject,
        form: Option<i32>,
        edits: &mut Edits,
    ) -> Result<Option<usize>> {
        let (Some(properties), Some(range)) = (operation.operands.last(), operation.ranges.last())
        else {
            return Ok(None);
        };
        let tag = self.marked.len();
        let mcid = match properties {
            Operand::Dict(entries) => {
                let mcid = match entry(entries, "MCID") {
                    Some(Operand::Number(mcid)) => Some(*mcid as i32),
                    _ => None,
                };
                if mcid.is_none() && !entries.iter().any(|entry| is_spoken(&entry.key)) {
                    return Ok(None);
                }
                let start = range.start + 2;
                edits.replace(start..start, format!("/{TAG} {tag} ").into_bytes());
                mcid
            }
            Operand::Name(name) => {
                let Some((_, properties)) = resource(resources, "Properties", name)? else {
                    return Ok(None);
                };
                let mcid = integer(&properties, "MCID");
                let mut inline = format!("<</{TAG} {tag}").into_bytes();
                let mut any = false;
                for key in SPOKEN.into_iter().chain(["MCID", "Lang"]) {
                    if let Some(value) = get(&properties, key)?.as_ref().and_then(written) {
                        any |= key != "Lang";
                        inline.extend(format!("/{key} ").bytes());
                        inline.extend(value);
                    }
                }
                if !any {
                    return Ok(None);
                }
                inline.extend(b">>");
                edits.replace(range.clone(), inline);
                mcid
            }
            _ => return Ok(None),
        };
        self.marked.push(Marked {
            form,
            mcid,
            text: Vec::new(),
            touched: false,
        });
        Ok(Some(tag))
    }

    /// Reads a content stream with `marks` in its space and makes it ready.
    /// Marked content still open around it is known by `form`.
    fn prepare(
        &mut self,
        data: &[u8],
        resources: &PdfObject,
        marks: &[Area],
        clip: Area,
        form: Option<i32>,
    ) -> Result<Prepared> {
        let mut own = None;
        let mut edits = Edits::default();
        let mut trace = Trace::default();
        let mut state = State {
            ctm: Matrix::IDENTITY,
            clip,
            line_width: 1.0,
            fill: None,
            stroke: None,
        };
        let mut states = Vec::new();
        let mut path: Vec<(f64, f64)> = Vec::new();
        let mut clipping = false;
        // Tags of the marked content open here, with where the text shown
        // in it starts and whether something had been touched before.
        let mut open: Vec<Option<(usize, usize, bool)>> = Vec::new();
        let mut patterns: HashMap<Vec<u8>, Painted> = HashMap::new();
        let mut masks: HashMap<Vec<u8>, Vec<Matrix>> = HashMap::new();
        let mut forms = 0;

        for operation in Operations::new(data) {
            let ctm = state.ctm;
            let mut paint = |state: &State, area: Area, fill: bool, stroke: bool| {
                let area = area.and(state.clip);
                for pattern in [
                    state.fill.as_ref().filter(|_| fill),
                    state.stroke.as_ref().filter(|_| stroke),
                ]
                .into_iter()
                .flatten()
                {
                    if touch(marks, area) {
                        patterns.entry(pattern.clone()).or_default().0.push(area);
                    }
                }
                touch(marks, area)
            };
            if let Some(shown) = operation.shown() {
                // Where the text is, is not known here.
                paint(&state, state.clip, true, true);
                trace.text.extend(shown);
                continue;
            }
            match operation.operator.as_slice() {
                b"q" => states.push(state.clone()),
                b"Q" => {
                    if let Some(before) = states.pop() {
                        state = before;
                    }
                }
                b"cm" => {
                    if let Some(matrix) = operation.numbers() {
                        state.ctm = Matrix(matrix).then(ctm);
                    }
                }
                b"w" => {
                    if let Some([width]) = operation.numbers() {
                        state.line_width = width.abs();
                    }
                }
                b"m" | b"l" => {
                    if let Some([x, y]) = operation.numbers() {
                        path.push(ctm.point((x, y)));
                    }
                }
                b"c" => {
                    if let Some([a, b, c, d, e, f]) = operation.numbers() {
                        path.extend([(a, b), (c, d), (e, f)].map(|point| ctm.point(point)));
                    }
                }
                b"v" | b"y" => {
                    if let Some([a, b, c, d]) = operation.numbers() {
                        path.extend([(a, b), (c, d)].map(|point| ctm.point(point)));
                    }
                }
                b"re" => {
                    if let Some([x, y, width, height]) = operation.numbers() {
                        let corners = Area::of([x, y, x + width, y + height]).corners();
                        path.extend(corners.map(|corner| ctm.point(corner)));
                    }
                }
                b"W" | b"W*" => clipping = true,
                paints @ (b"f" | b"F" | b"f*" | b"S" | b"s" | b"B" | b"B*" | b"b" | b"b*"
                | b"n") => {
                    let area = Area::around(&path);
                    if !path.is_empty() && paints != b"n" {
                        let fill = !matches!(paints, b"S" | b"s");
                        let stroke = !matches!(paints, b"f" | b"F" | b"f*");
                        let [a, b, c, d, ..] = ctm.0;
                        let wide = if stroke {
                            state.line_width * a.hypot(b).max(c.hypot(d)) / 2.0
                        } else {
                            0.0
                        };
                        let painted = Area {
                            x0: area.x0 - wide,
                            y0: area.y0 - wide,
                            x1: area.x1 + wide,
                            y1: area.y1 + wide,
                        };
                        trace.touched |= paint(&state, painted, fill, stroke);
                    }
                    if clipping {
                        state.clip = state.clip.and(area);
                    }
                    clipping = false;
                    path.clear();
                }
                b"sh" => trace.touched |= touch(marks, state.clip),
                b"cs" | b"g" | b"rg" | b"k" => state.fill = None,
                b"CS" | b"G" | b"RG" | b"K" => state.stroke = None,
                b"sc" | b"scn" => state.fill = operation.name().map(<[u8]>::to_vec),
                b"SC" | b"SCN" => state.stroke = operation.name().map(<[u8]>::to_vec),
                b"gs" => {
                    if let Some(name) = operation.name() {
                        let used = masks.entry(name.to_vec()).or_default();
                        if !used.contains(&ctm) {
                            used.push(ctm);
                        }
                    }
                }
                b"BI" => {
                    let unit = ctm.area(Area::of([0.0, 0.0, 1.0, 1.0]));
                    trace.touched |= paint(&state, unit, true, false);
                }
                b"Do" => {
                    let Some(name) = operation.name() else {
                        continue;
                    };
                    let Some((_, object)) = resource(resources, "XObject", name)? else {
                        continue;
                    };
                    if self::name(&object, "Subtype") != b"Form" {
                        let unit = ctm.area(Area::of([0.0, 0.0, 1.0, 1.0]));
                        trace.touched |= paint(&state, unit, true, false);
                        continue;
                    }
                    let (copy, inner) = self.prepare_form(&object, resources, marks, &state)?;
                    trace.text.extend(inner.text);
                    trace.touched |= inner.touched;
                    if let Some(copy) = copy {
                        // Each use gets a drawing of its own, as the marks
                        // are elsewhere in each.
                        forms += 1;
                        let name = format!("{TAG}{forms}");
                        let own = match &mut own {
                            Some(own) => own,
                            none => none.insert(Resources::new(resources)?),
                        };
                        own.set(
                            "XObject",
                            self.document.new_name(&name).map_err(engine_error)?,
                            copy,
                        )?;
                        if let Some(range) = operation.ranges.last() {
                            edits.replace(range.clone(), format!("/{name}").into_bytes());
                        }
                    }
                }
                b"BMC" => open.push(None),
                b"BDC" => {
                    let tag = self.tag(&operation, resources, form, &mut edits)?;
                    open.push(tag.map(|tag| {
                        let before = std::mem::take(&mut trace.touched);
                        (tag, trace.text.len(), before)
                    }));
                }
                b"EMC" => {
                    if let Some(Some((tag, start, before))) = open.pop() {
                        self.marked[tag].text = trace.text[start..].to_vec();
                        self.marked[tag].touched = trace.touched;
                        trace.touched |= before;
                    }
                }
                b"DP" => {
                    // A point marks no content that could be compared.
                    if let Some(Operand::Dict(entries)) = operation.operands.last() {
                        for entry in entries.iter().filter(|entry| is_spoken(&entry.key)) {
                            edits.replace(entry.range.clone(), Vec::new());
                        }
                    }
                }
                _ => {}
            }
        }
        for (tag, start, before) in open.into_iter().rev().flatten() {
            self.marked[tag].text = trace.text[start..].to_vec();
            self.marked[tag].touched = trace.touched;
            trace.touched |= before;
        }

        for (name, painted) in patterns {
            let Some((key, pattern)) = resource(resources, "Pattern", &name)? else {
                continue;
            };
            if let Some(copy) = self.redact_pattern(&pattern, resources, marks, &painted.0)? {
                let own = match &mut own {
                    Some(own) => own,
                    none => none.insert(Resources::new(resources)?),
                };
                own.set("Pattern", key, copy)?;
            }
        }
        for (name, used) in masks {
            let Some((key, settings)) = resource(resources, "ExtGState", &name)? else {
                continue;
            };
            if let Some(copy) = self.redact_mask(&settings, resources, marks, &used)? {
                let own = match &mut own {
                    Some(own) => own,
                    none => none.insert(Resources::new(resources)?),
                };
                own.set("ExtGState", key, copy)?;
            }
        }

        let changed = if own.is_some() || !edits.is_empty() {
            let resources = match own {
                Some(own) => own.dict,
                None => clone(resources)?,
            };
            Some((edits.apply(data), resources))
        } else {
            None
        };
        Ok(Prepared { changed, trace })
    }

    /// The resources of a form drawing, pattern or soft mask: its own, or
    /// those of the content around it.
    fn resources_of(object: &PdfObject, around: &PdfObject) -> Result<PdfObject> {
        match get(object, "Resources")?.filter(is_dict) {
            Some(resources) => Ok(resources),
            None => clone(around),
        }
    }

    /// A copy of a stream object with other content and resources, without
    /// other programs' private copies of it.
    fn copy_stream(
        &mut self,
        object: &PdfObject,
        content: &[u8],
        resources: &PdfObject,
    ) -> Result<PdfObject> {
        let mut dict = object.copy_dict().map_err(engine_error)?;
        for key in ["PieceInfo", "Metadata", "OPI", "AF"] {
            delete(&mut dict, key)?;
        }
        put(&mut dict, "Resources", clone(resources)?)?;
        let mut copy = self.document.add_object(&dict).map_err(engine_error)?;
        copy.write_stream_buffer(&buffer(content)?)
            .map_err(engine_error)?;
        Ok(copy)
    }

    /// Makes a form drawing ready where it is drawn. Returns a copy when it
    /// had to change, and what it shows.
    fn prepare_form(
        &mut self,
        form: &PdfObject,
        around: &PdfObject,
        marks: &[Area],
        state: &State,
    ) -> Result<(Option<PdfObject>, Trace)> {
        let own = number(form);
        let looped = own.is_some_and(|own| self.inside.contains(&own));
        if looped || self.inside.len() >= DEPTH || !is_stream(form) {
            return Ok((None, Trace::default()));
        }
        let to_page = Matrix::of(form).then(state.ctm);
        let Some(from_page) = to_page.inverse() else {
            return Ok((None, Trace::default()));
        };
        let marks: Vec<Area> = marks.iter().map(|mark| from_page.area(*mark)).collect();
        let mut clip = from_page.area(state.clip);
        if let Some(bounds) = numbers(form, "BBox") {
            clip = clip.and(Area::of(bounds));
        }
        let content = form.read_stream().map_err(engine_error)?;
        let resources = Self::resources_of(form, around)?;
        self.inside.push(own.unwrap_or(0));
        let prepared = self.prepare(&content, &resources, &marks, clip, own);
        self.inside.pop();
        let Prepared { changed, trace } = prepared?;
        let private = ["PieceInfo", "Metadata", "OPI", "AF"]
            .into_iter()
            .any(|key| get(form, key).is_ok_and(|value| value.is_some()));
        let copy = match changed {
            Some((content, resources)) => Some(self.copy_stream(form, &content, &resources)?),
            None if private => Some(self.copy_stream(form, &content, &resources)?),
            None => None,
        };
        Ok((copy, trace))
    }

    /// A copy of a tiling pattern without what is under the marks where it
    /// is painted, or `None` when nothing is.
    fn redact_pattern(
        &mut self,
        pattern: &PdfObject,
        around: &PdfObject,
        marks: &[Area],
        painted: &[Area],
    ) -> Result<Option<PdfObject>> {
        let own = number(pattern);
        if integer(pattern, "PatternType") != Some(1)
            || !is_stream(pattern)
            || own.is_some_and(|own| self.inside.contains(&own))
            || self.inside.len() >= DEPTH
        {
            return Ok(None);
        }
        let (Some(inverse), Some(tile)) = (
            Matrix::of(pattern).inverse(),
            numbers(pattern, "BBox").map(Area::of),
        ) else {
            return Ok(None);
        };
        let step = |key, size: f64| {
            real(pattern, key)
                .map(f64::abs)
                .filter(|step| step.is_normal())
                .unwrap_or(size)
                .max(0.001)
        };
        let steps = (
            step("XStep", tile.x1 - tile.x0),
            step("YStep", tile.y1 - tile.y0),
        );
        let (inside, repeated) = tile_marks(tile, steps, inverse, marks, painted);
        if inside.is_empty() {
            return Ok(None);
        }
        let options = if repeated { REPEATED } else { INNER };
        self.redact_stream(pattern, around, &inside, tile, options)
            .map(Some)
    }

    /// A copy of a graphics state whose soft mask has nothing under the
    /// marks, or `None` when it has no soft mask that could.
    fn redact_mask(
        &mut self,
        settings: &PdfObject,
        around: &PdfObject,
        marks: &[Area],
        used: &[Matrix],
    ) -> Result<Option<PdfObject>> {
        let Some(mask) = get(settings, "SMask")?.filter(is_dict) else {
            return Ok(None);
        };
        let Some(group) = get(&mask, "G")?.filter(is_stream) else {
            return Ok(None);
        };
        if number(&group).is_some_and(|own| self.inside.contains(&own))
            || self.inside.len() >= DEPTH
        {
            return Ok(None);
        }
        // Most are a plain gradient, with nothing to read in it.
        let resources = Self::resources_of(&group, around)?;
        let holds = ["Font", "XObject", "Pattern"]
            .into_iter()
            .any(|kind| get(&resources, kind).is_ok_and(|value| value.is_some()));
        if !holds {
            return Ok(None);
        }
        let bounds = numbers(&group, "BBox").map(Area::of);
        let mut inside = Vec::new();
        for ctm in used {
            let Some(inverse) = Matrix::of(&group).then(*ctm).inverse() else {
                continue;
            };
            inside.extend(
                marks
                    .iter()
                    .map(|mark| inverse.area(*mark))
                    .filter(|mark| bounds.is_none_or(|bounds| mark.touches(bounds))),
            );
        }
        if inside.is_empty() {
            return Ok(None);
        }
        let clip = bounds.unwrap_or(EVERYWHERE);
        let group = self.redact_stream(&group, around, &inside, clip, INNER)?;
        let mut mask = mask.copy_dict().map_err(engine_error)?;
        put(&mut mask, "G", group)?;
        let mut settings = settings.copy_dict().map_err(engine_error)?;
        put(&mut settings, "SMask", mask)?;
        Ok(Some(settings))
    }

    /// A copy of a pattern or soft mask, redacted at `marks` in its space.
    /// MuPDF redacts pages only, so the page stands in for it.
    fn redact_stream(
        &mut self,
        object: &PdfObject,
        around: &PdfObject,
        marks: &[Area],
        clip: Area,
        options: PdfRedactOptions,
    ) -> Result<PdfObject> {
        let content = object.read_stream().map_err(engine_error)?;
        let resources = Self::resources_of(object, around)?;
        self.inside.push(number(object).unwrap_or(0));
        let prepared = self.prepare(&content, &resources, marks, clip, None);
        self.inside.pop();
        let (content, resources) = prepared?.changed.unwrap_or((content, resources));

        let mut annotations = self.document.new_array().map_err(engine_error)?;
        for mark in marks {
            let source = format!(
                "<</Type/Annot/Subtype/Redact/Rect[{} {} {} {}]>>",
                mark.x0, mark.y0, mark.x1, mark.y1
            );
            let annotation = self
                .document
                .new_object_from_str(&source)
                .map_err(engine_error)?;
            let annotation = self
                .document
                .add_object(&annotation)
                .map_err(engine_error)?;
            annotations.array_push(annotation).map_err(engine_error)?;
        }
        let stream = self
            .document
            .add_stream(&buffer(&content)?, None, false)
            .map_err(engine_error)?;
        let before = PageParts::take(&self.page)?;
        let redacted = (|| {
            put(&mut self.page, "Annots", annotations)?;
            put(&mut self.page, "Contents", stream)?;
            put(&mut self.page, "Resources", resources)?;
            delete(&mut self.page, "StructParents")?;
            self.document
                .load_pdf_page(self.index)
                .and_then(|mut page| page.redact_with_options(options))
                .map_err(engine_error)?;
            Ok((
                page_content(&self.page)?,
                page_resources(self.document, &self.page)?,
            ))
        })();
        before.put_back(&mut self.page)?;
        let (content, resources) = redacted?;
        self.copy_stream(object, &content, &resources)
    }
}

const EVERYWHERE: Area = Area {
    x0: -1e6,
    y0: -1e6,
    x1: 1e6,
    y1: 1e6,
};

/// Where the marks are in a pattern's tile, whichever repeat of it they
/// fall on, and whether the tile also shows whole and clear of them.
/// `inverse` takes the marks and the areas painted to the pattern's space.
fn tile_marks(
    tile: Area,
    (step_x, step_y): (f64, f64),
    inverse: Matrix,
    marks: &[Area],
    painted: &[Area],
) -> (Vec<Area>, bool) {
    // The repeats that reach into an area.
    let repeats = |area: Area| {
        [
            ((area.x0 - tile.x1) / step_x).ceil(),
            ((area.x1 - tile.x0) / step_x).floor(),
            ((area.y0 - tile.y1) / step_y).ceil(),
            ((area.y1 - tile.y0) / step_y).floor(),
        ]
    };
    let count = |[x0, x1, y0, y1]: [f64; 4]| (x1 - x0 + 1.0).max(0.0) * (y1 - y0 + 1.0).max(0.0);
    let each = |[x0, x1, y0, y1]: [f64; 4]| {
        (y0 as i64..=y1 as i64).flat_map(move |y| {
            (x0 as i64..=x1 as i64).map(move |x| (x as f64 * step_x, y as f64 * step_y))
        })
    };
    let marks: Vec<Area> = marks.iter().map(|mark| inverse.area(*mark)).collect();
    let mut inside: Vec<Area> = Vec::new();
    let mut clear = false;
    for area in painted {
        let area = inverse.area(*area);
        for mark in &marks {
            let mark = mark.and(area);
            if mark.x0 >= mark.x1 || mark.y0 >= mark.y1 {
                continue;
            }
            let at = repeats(mark);
            if count(at) > TILES {
                inside.push(tile);
                continue;
            }
            for (x, y) in each(at) {
                let mark = mark.moved(-x, -y).and(tile);
                if mark.x0 < mark.x1 && mark.y0 < mark.y1 && !inside.contains(&mark) {
                    inside.push(mark);
                }
            }
        }
        let at = repeats(area);
        clear |= if count(at) > TILES * TILES {
            !marks.iter().any(|mark| mark.covers(area))
        } else {
            each(at).any(|(x, y)| {
                let tile = tile.moved(x, y);
                area.covers(tile) && !touch(&marks, tile)
            })
        };
    }
    (inside, clear)
}

/// The entries of a page that stand aside while MuPDF redacts something
/// else in its place.
struct PageParts(Vec<(&'static str, Option<PdfObject>)>);

impl PageParts {
    fn take(page: &PdfObject) -> Result<Self> {
        ["Annots", "Contents", "Resources", "StructParents"]
            .into_iter()
            .map(|key| Ok((key, get(page, key)?)))
            .collect::<Result<_>>()
            .map(Self)
    }

    fn put_back(self, page: &mut PdfObject) -> Result<()> {
        for (key, value) in self.0 {
            match value {
                Some(value) => put(page, key, value)?,
                None => delete(page, key)?,
            }
        }
        Ok(())
    }
}

/// Redacts a page's content with its marks, which become black boxes.
fn redact_page(
    document: &mut PdfDocument,
    index: i32,
    page: &mut PdfObject,
    marks: &Marks,
) -> Result<Outcome> {
    let before = PageParts::take(page)?;
    let content = page_content(page)?;
    let resources = page_resources(document, page)?;
    let clip = page
        .get_dict_inheritable("MediaBox")
        .ok()
        .flatten()
        .and_then(|media| {
            let values: Vec<f64> = items(&media)
                .ok()?
                .iter()
                .filter_map(|value| value.as_float().ok().map(f64::from))
                .collect();
            Some(Area::of(values.try_into().ok()?))
        })
        .unwrap_or(EVERYWHERE);
    let mut preparer = Preparer {
        document,
        index,
        page: clone(page)?,
        marked: Vec::new(),
        inside: Vec::new(),
    };
    let prepared = preparer.prepare(&content, &resources, &marks.areas, clip, None)?;
    let marked = preparer.marked;
    let redacted = (|| {
        if let Some((content, resources)) = prepared.changed {
            let content = document
                .add_stream(&buffer(&content)?, None, false)
                .map_err(engine_error)?;
            put(page, "Contents", content)?;
            put(page, "Resources", resources)?;
        }
        document
            .load_pdf_page(index)
            .and_then(|mut page| page.redact_with_options(PAGE))
            .map_err(engine_error)
    })();
    if let Err(error) = redacted {
        before.put_back(page)?;
        return Err(error);
    }
    let mut finisher = Finisher {
        marked: &marked,
        found: HashSet::new(),
        seen: HashSet::new(),
        outcome: Outcome::default(),
    };
    let resources = page_resources(document, page)?;
    let content = page_content(page)?;
    if let Some(content) = finisher.finish(&content, &resources, None)?.0
        && let Some(mut contents) = get(page, "Contents")?
    {
        contents
            .write_stream_buffer(&buffer(&content)?)
            .map_err(engine_error)?;
    }
    let Finisher {
        found, mut outcome, ..
    } = finisher;
    for (tag, marked) in marked.iter().enumerate() {
        let lost = marked.touched || !found.contains(&tag) && !marked.text.is_empty();
        if let Some(mcid) = marked.mcid.filter(|_| lost) {
            outcome.touched.insert((marked.form, mcid));
        }
    }
    Ok(outcome)
}

/// Reads the redacted content: compares the marked content with what it
/// was, and takes out the tags and the words of what lost something.
struct Finisher<'a> {
    marked: &'a [Marked],
    found: HashSet<usize>,
    seen: HashSet<i32>,
    outcome: Outcome,
}

impl Finisher<'_> {
    /// Returns the content when it changed, and the text shown in it.
    fn finish(
        &mut self,
        data: &[u8],
        resources: &PdfObject,
        form: Option<i32>,
    ) -> Result<(Option<Vec<u8>>, Vec<u8>)> {
        let mut edits = Edits::default();
        let mut text = Vec::new();
        // The marked content open here: its tag, where its text starts, and
        // its properties.
        let mut open: Vec<Option<(usize, usize, Vec<Entry>)>> = Vec::new();
        let mut close =
            |finisher: &mut Self,
             text: &[u8],
             (tag, start, entries): (usize, usize, Vec<Entry>)| {
                let Some(marked) = finisher.marked.get(tag) else {
                    return;
                };
                finisher.found.insert(tag);
                let lost = marked.touched || marked.text != text[start..];
                if let Some(mcid) = marked.mcid.filter(|_| lost) {
                    finisher.outcome.touched.insert((marked.form, mcid));
                }
                if let (Some(before), Some(after)) = (marked.form, form) {
                    finisher.outcome.replaced.entry(before).or_insert(after);
                }
                for entry in entries {
                    if entry.key == TAG.as_bytes() || lost && is_spoken(&entry.key) {
                        edits.replace(entry.range, Vec::new());
                    }
                }
            };
        for operation in Operations::new(data) {
            if let Some(shown) = operation.shown() {
                text.extend(shown);
                continue;
            }
            match operation.operator.as_slice() {
                b"BMC" => open.push(None),
                b"BDC" => open.push(match operation.operands.last() {
                    Some(Operand::Dict(entries)) => match entry(entries, TAG) {
                        Some(Operand::Number(tag)) => {
                            Some((*tag as usize, text.len(), entries.clone()))
                        }
                        _ => None,
                    },
                    _ => None,
                }),
                b"EMC" => {
                    if let Some(Some(marked)) = open.pop() {
                        close(self, &text, marked);
                    }
                }
                b"Do" => {
                    if let Some(name) = operation.name()
                        && let Some((_, object)) = resource(resources, "XObject", name)?
                        && self::name(&object, "Subtype") == b"Form"
                    {
                        text.extend(self.finish_stream(&object, resources)?);
                    }
                }
                b"scn" | b"SCN" => {
                    if let Some(name) = operation.name()
                        && let Some((_, pattern)) = resource(resources, "Pattern", name)?
                    {
                        self.finish_stream(&pattern, resources)?;
                    }
                }
                b"gs" => {
                    if let Some(name) = operation.name()
                        && let Some((_, settings)) = resource(resources, "ExtGState", name)?
                        && let Some(mask) = get(&settings, "SMask")?.filter(is_dict)
                        && let Some(group) = get(&mask, "G")?
                    {
                        self.finish_stream(&group, resources)?;
                    }
                }
                _ => {}
            }
        }
        for marked in open.into_iter().rev().flatten() {
            close(self, &text, marked);
        }
        let changed = (!edits.is_empty()).then(|| edits.apply(data));
        Ok((changed, text))
    }

    fn finish_stream(&mut self, object: &PdfObject, around: &PdfObject) -> Result<Vec<u8>> {
        // MuPDF made a drawing for each use, so one seen before is a
        // pattern or mask.
        if !is_stream(object) || !number(object).is_some_and(|own| self.seen.insert(own)) {
            return Ok(Vec::new());
        }
        let content = object.read_stream().map_err(engine_error)?;
        let resources = Preparer::resources_of(object, around)?;
        let (changed, text) = self.finish(&content, &resources, number(object))?;
        if let Some(content) = changed {
            clone(object)?
                .write_stream_buffer(&buffer(&content)?)
                .map_err(engine_error)?;
        }
        Ok(text)
    }
}

// The structure tree.

/// An element of the structure tree on the way to those under it.
struct Element {
    object: PdfObject,
    parent: Option<usize>,
    page: Option<i32>,
    touched: bool,
}

/// Takes the words out of the structure elements whose content lost
/// something, and out of the elements around them, which can repeat them.
fn silence_structure(
    document: &PdfDocument,
    pages: &HashMap<i32, Outcome>,
    removed: &HashSet<i32>,
) -> Result<()> {
    let Some(root) = document
        .catalog()
        .and_then(|catalog| catalog.get_dict("StructTreeRoot"))
        .map_err(engine_error)?
        .filter(is_dict)
    else {
        return Ok(());
    };
    let mut elements = vec![Element {
        object: root,
        parent: None,
        page: None,
        touched: false,
    }];
    let mut seen = HashSet::new();
    let mut at = 0;
    while at < elements.len() {
        let object = std::mem::replace(&mut elements[at].object, PdfObject::new_null());
        let page = match get(&object, "Pg")? {
            Some(page) => number(&page),
            None => elements[at].page,
        };
        elements[at].page = page;
        // Without a page, it could be any.
        let lost = |page: Option<i32>, form: Option<i32>, mcid: i32| match page {
            Some(page) => pages
                .get(&page)
                .is_some_and(|outcome| outcome.touched.contains(&(form, mcid))),
            None => pages
                .values()
                .any(|outcome| outcome.touched.contains(&(form, mcid))),
        };
        let kids = match get(&object, "K")? {
            Some(kids) if kids.is_array().map_err(engine_error)? => items(&kids)?,
            Some(kid) => vec![kid],
            None => Vec::new(),
        };
        for mut kid in kids {
            if kid.is_int().map_err(engine_error)? {
                let mcid = kid.as_int().map_err(engine_error)?;
                elements[at].touched |= lost(page, None, mcid);
                continue;
            }
            if !is_dict(&kid) {
                continue;
            }
            match name(&kid, "Type").as_slice() {
                b"MCR" => {
                    let page = match get(&kid, "Pg")? {
                        Some(page) => number(&page),
                        None => page,
                    };
                    let form = get(&kid, "Stm")?.and_then(|form| number(&form));
                    if let Some(mcid) = integer(&kid, "MCID") {
                        elements[at].touched |= lost(page, form, mcid);
                    }
                    // The drawing it is in was replaced.
                    if let Some(after) = page
                        .and_then(|page| pages.get(&page))
                        .and_then(|outcome| outcome.replaced.get(&form?))
                    {
                        let after = document.new_indirect(*after, 0).map_err(engine_error)?;
                        put(&mut kid, "Stm", after)?;
                    }
                }
                b"OBJR" => {
                    let object = get(&kid, "Obj")?.and_then(|object| number(&object));
                    elements[at].touched |= object.is_some_and(|object| removed.contains(&object));
                }
                _ => {
                    if number(&kid).is_none_or(|own| seen.insert(own)) {
                        elements.push(Element {
                            object: kid,
                            parent: Some(at),
                            page,
                            touched: false,
                        });
                    }
                }
            }
        }
        elements[at].object = object;
        at += 1;
    }
    // Elements come after the ones they are in.
    for at in (1..elements.len()).rev() {
        if !elements[at].touched {
            continue;
        }
        if let Some(parent) = elements[at].parent {
            elements[parent].touched = true;
        }
        let object = &mut elements[at].object;
        for key in SPOKEN.into_iter().chain(["T", "AF"]) {
            delete(object, key)?;
        }
        if let Some(attributes) = get(object, "A")? {
            let mut attributes = match attributes.is_array().map_err(engine_error)? {
                true => items(&attributes)?,
                false => vec![attributes],
            };
            for attributes in attributes
                .iter_mut()
                .filter(|attributes| is_dict(attributes))
            {
                // A table's summary and a form field's description.
                for key in ["Summary", "Desc"] {
                    delete(attributes, key)?;
                }
            }
        }
    }
    Ok(())
}

// Objects that must not stay in the file.

/// What the redacted pages used before, and what was removed from them.
/// Whatever nothing draws any more is erased, even when something else in
/// the file still names it.
#[derive(Default)]
struct Gone {
    /// Removed annotations and form fields.
    objects: HashSet<i32>,
    /// Drawings, images, patterns and content of the redacted pages.
    used: HashSet<i32>,
    /// Words named in the `/Properties` of a redacted page, by the number
    /// of the object they are in and their name.
    words: HashSet<(i32, Vec<u8>)>,
}

/// What a dictionary of resources names, and what that names in turn.
fn list(resources: &PdfObject, listed: &mut HashSet<i32>) -> Result<()> {
    for category in ["XObject", "Pattern", "ExtGState", "Font", "Properties"] {
        let Some(dict) = get(resources, category)? else {
            continue;
        };
        for (_, object) in entries(&dict)? {
            match category {
                "ExtGState" => {
                    if let Some(mask) = get(&object, "SMask")?.filter(is_dict)
                        && let Some(group) = get(&mask, "G")?
                    {
                        list_object(&group, listed)?;
                    }
                }
                // Fonts are not redacted, but a drawn letter can name
                // images of its own.
                "Font" => {
                    if name(&object, "Subtype") == b"Type3"
                        && let Some(own) = number(&object)
                        && listed.insert(-own)
                        && let Some(resources) = get(&object, "Resources")?
                    {
                        list(&resources, listed)?;
                    }
                }
                "Properties" => {
                    if speaks(&object)? {
                        listed.extend(number(&object));
                    }
                }
                _ => list_object(&object, listed)?,
            }
        }
    }
    Ok(())
}

fn speaks(properties: &PdfObject) -> Result<bool> {
    for key in SPOKEN {
        if get(properties, key)?.is_some() {
            return Ok(true);
        }
    }
    Ok(false)
}

fn list_object(object: &PdfObject, listed: &mut HashSet<i32>) -> Result<()> {
    let Some(own) = number(object).filter(|_| is_stream(object)) else {
        return Ok(());
    };
    if !listed.insert(own) {
        return Ok(());
    }
    if let Some(resources) = get(object, "Resources")? {
        list(&resources, listed)?;
    }
    list_image_parts(object, listed)
}

/// The mask and other versions that belong to an image.
fn list_image_parts(image: &PdfObject, listed: &mut HashSet<i32>) -> Result<()> {
    for key in ["SMask", "Mask"] {
        if let Some(mask) = get(image, key)?.filter(is_stream) {
            listed.extend(number(&mask));
        }
    }
    if let Some(alternates) = get(image, "Alternates")? {
        for alternate in items(&alternates)? {
            if let Some(image) = get(&alternate, "Image")? {
                listed.extend(number(&image));
            }
        }
    }
    Ok(())
}

/// The streams of a page's content.
fn list_contents(page: &PdfObject, listed: &mut HashSet<i32>) -> Result<()> {
    if let Some(contents) = get(page, "Contents")? {
        if is_stream(&contents) {
            listed.extend(number(&contents));
        } else {
            listed.extend(items(&contents)?.iter().filter_map(number));
        }
    }
    Ok(())
}

impl Gone {
    /// Notes what a page uses, before it is redacted.
    fn list_page(&mut self, page: &PdfObject) -> Result<()> {
        list_contents(page, &mut self.used)?;
        let Some(resources) = page
            .get_dict_inheritable("Resources")
            .map_err(engine_error)?
        else {
            return Ok(());
        };
        list(&resources, &mut self.used)?;
        if let Some(properties) = get(&resources, "Properties")?
            && let Some(own) = number(&properties).or(number(&resources))
        {
            for (key, words) in entries(&properties)? {
                if number(&words).is_none() && speaks(&words)? {
                    let key = key.as_name().map_err(engine_error)?;
                    self.words.insert((own, key));
                }
            }
        }
        Ok(())
    }

    /// Erases what is no longer drawn on any page.
    fn erase(mut self, document: &mut PdfDocument) -> Result<()> {
        let mut drawn = Drawn::default();
        for index in 0..document.page_count().map_err(engine_error)? {
            let page = document.find_page(index).map_err(engine_error)?;
            for annotation in annotations(&page)? {
                if let Some(own) = number(&annotation) {
                    self.objects.remove(&own);
                }
                if let Some(looks) = get(&annotation, "AP")? {
                    for (_, look) in entries(&looks)? {
                        if is_stream(&look) {
                            self.draw_object(&look, &look, &mut drawn)?;
                        } else {
                            for (_, look) in entries(&look)? {
                                self.draw_object(&look, &look, &mut drawn)?;
                            }
                        }
                    }
                }
            }
            list_contents(&page, &mut drawn.objects)?;
            let resources = page_resources(document, &page)?;
            if self.names_any(&resources)? {
                self.draw(&page_content(&page)?, &resources, &mut drawn)?;
            }
        }
        for own in self.used.iter().filter(|own| **own > 0) {
            if !drawn.objects.contains(own) {
                document.delete_object(*own).map_err(engine_error)?;
            }
        }
        for own in &self.objects {
            document.delete_object(*own).map_err(engine_error)?;
        }
        for (own, name) in self.words.difference(&drawn.words) {
            let holder = document.new_indirect(*own, 0).map_err(engine_error)?;
            // The dictionary itself, or the resources it is written out in.
            let mut properties = match get(&holder, "Properties")? {
                Some(properties) if is_dict(&properties) => properties,
                _ => holder,
            };
            let key = entries(&properties)?
                .into_iter()
                .map(|(key, _)| key)
                .find(|key| key.as_name().is_ok_and(|key| key == *name));
            if let Some(key) = key {
                properties.dict_delete(key).map_err(engine_error)?;
            }
        }
        Ok(())
    }

    /// Whether resources name anything a redacted page used, so that the
    /// content they are for must be read.
    fn names_any(&self, resources: &PdfObject) -> Result<bool> {
        let mut listed = HashSet::new();
        list(resources, &mut listed)?;
        Ok(!self.words.is_empty() || listed.iter().any(|own| *own > 0 && self.used.contains(own)))
    }

    fn draw_object(&self, object: &PdfObject, around: &PdfObject, drawn: &mut Drawn) -> Result<()> {
        let Some(own) = number(object).filter(|_| is_stream(object)) else {
            return Ok(());
        };
        if !drawn.objects.insert(own) {
            return Ok(());
        }
        list_image_parts(object, &mut drawn.objects)?;
        if name(object, "Subtype") == b"Image" {
            return Ok(());
        }
        let resources = Preparer::resources_of(object, around)?;
        if self.names_any(&resources)? {
            let content = object.read_stream().map_err(engine_error)?;
            self.draw(&content, &resources, drawn)?;
        }
        Ok(())
    }

    /// Notes everything a content stream draws.
    fn draw(&self, content: &[u8], resources: &PdfObject, drawn: &mut Drawn) -> Result<()> {
        // Each name is looked up once.
        let mut names = HashSet::new();
        for operation in Operations::new(content) {
            let (category, name) = match operation.operator.as_slice() {
                b"Do" => ("XObject", operation.name()),
                b"scn" | b"SCN" => ("Pattern", operation.name()),
                b"gs" => ("ExtGState", operation.name()),
                b"BDC" | b"DP" => ("Properties", operation.name()),
                b"Tf" => (
                    "Font",
                    match operation.operands.first() {
                        Some(Operand::Name(name)) => Some(name.as_slice()),
                        _ => None,
                    },
                ),
                _ => continue,
            };
            let Some(name) = name.filter(|name| names.insert((category, name.to_vec()))) else {
                continue;
            };
            let Some((_, object)) = resource(resources, category, name)? else {
                continue;
            };
            match category {
                "ExtGState" => {
                    if let Some(mask) = get(&object, "SMask")?.filter(is_dict)
                        && let Some(group) = get(&mask, "G")?
                    {
                        self.draw_object(&group, resources, drawn)?;
                    }
                }
                "Properties" => {
                    drawn.objects.extend(number(&object));
                    let holder = get(resources, "Properties")?
                        .as_ref()
                        .and_then(number)
                        .or(number(resources));
                    if let Some(holder) = holder {
                        drawn.words.insert((holder, name.to_vec()));
                    }
                }
                "Font" => {
                    if self::name(&object, "Subtype") == b"Type3"
                        && number(&object).is_none_or(|own| drawn.objects.insert(own))
                        && let Some(letters) = get(&object, "CharProcs")?
                    {
                        let resources = Preparer::resources_of(&object, resources)?;
                        for (_, letter) in entries(&letters)? {
                            if is_stream(&letter) {
                                let content = letter.read_stream().map_err(engine_error)?;
                                self.draw(&content, &resources, drawn)?;
                            }
                        }
                    }
                }
                _ => self.draw_object(&object, resources, drawn)?,
            }
        }
        Ok(())
    }
}

/// What the pages of the document still draw.
#[derive(Default)]
struct Drawn {
    objects: HashSet<i32>,
    words: HashSet<(i32, Vec<u8>)>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matrices_invert() {
        let matrix = Matrix([2.0, 1.0, -1.0, 3.0, 10.0, -5.0]);
        let there = matrix.point((4.0, 7.0));
        let (x, y) = matrix.inverse().unwrap().point(there);
        assert!((x - 4.0).abs() < 1e-9 && (y - 7.0).abs() < 1e-9);
        assert_eq!(Matrix([0.0; 6]).inverse(), None);
    }

    #[test]
    fn marks_fold_into_a_tile() {
        let tile = Area::of([0.0, 0.0, 10.0, 10.0]);
        let steps = (10.0, 10.0);
        let fold = |mark, painted| {
            tile_marks(
                tile,
                steps,
                Matrix::IDENTITY,
                &[Area::of(mark)],
                &[Area::of(painted)],
            )
        };
        // Across the edge of two repeats, with others clear of the mark.
        let (inside, repeated) = fold([18.0, 2.0, 23.0, 4.0], [0.0, 0.0, 100.0, 10.0]);
        assert!(inside.contains(&Area::of([8.0, 2.0, 10.0, 4.0])));
        assert!(inside.contains(&Area::of([0.0, 2.0, 3.0, 4.0])));
        assert!(repeated);
        // Painted once only.
        let (inside, repeated) = fold([2.0, 2.0, 4.0, 4.0], [0.0, 0.0, 10.0, 10.0]);
        assert_eq!(inside, [Area::of([2.0, 2.0, 4.0, 4.0])]);
        assert!(!repeated);
        // Painted elsewhere.
        let (inside, _) = fold([2.0, 2.0, 4.0, 4.0], [50.0, 0.0, 60.0, 10.0]);
        assert!(inside.is_empty());
    }
}
