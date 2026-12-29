//! Applying redaction marks.
//!
//! `erase` takes text, image pixels and covered drawings out of the page's
//! content and out of the form drawings the page uses. Here go the places a
//! reader does not see under the mark:
//!
//! - form fields, notes and other annotations;
//! - text for screen readers and copying (`/ActualText`, `/Alt`), beside the
//!   content or in the structure tree;
//! - tiling patterns and soft masks, which have content of their own;
//! - drawings and images the page no longer uses but another page's
//!   resources still name, which would keep them in the file;
//! - the page's thumbnail and other programs' private copies of it.

use std::collections::{HashMap, HashSet};
use std::fmt::Write;

use crate::content::{Edits, Entry, Operand, Operation, Operations};
use crate::engine::Result;
use crate::erase::{Erased, Letter, What, erase, shown};
use crate::fonts;
use crate::object::{Object, Pdf};
use crate::pdf_annotations::annots;
use crate::pdf_pages::draw_over;

/// Text, images and drawings touching a mark are removed.
const ALL: What = What {
    images: true,
    drawings: true,
};

/// For a tile that also shows whole elsewhere on the page, where its
/// images and drawings can be seen anyway: a texture stays as it is.
const TEXT_ONLY: What = What {
    images: false,
    drawings: false,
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

/// Applies the marks on every page. Returns how many there were.
pub(crate) fn apply(pdf: &Pdf) -> Result<usize> {
    let mut applied = 0;
    let mut pages = HashMap::new();
    let mut gone = Gone::default();
    for index in 0..pdf.page_count() {
        let page = pdf.page(index)?;
        let marks = Marks::on(&page);
        if marks.count == 0 {
            continue;
        }
        gone.list_page(&page);
        let content = redact_page(pdf, &page, &marks)?;
        gone.objects.extend(remove_annotations(pdf, &page, &marks));
        for key in ["Thumb", "PieceInfo", "Metadata", "AF"] {
            page.delete(key);
        }
        if let Some(number) = page.number() {
            pages.insert(number, content);
        }
        applied += marks.count;
    }
    if applied > 0 {
        silence_structure(pdf, &pages, &gone.objects);
        gone.erase(pdf)?;
        let mut taken = fonts::Codes::new();
        for outcome in pages.into_values() {
            add_codes(&mut taken, outcome.taken);
        }
        fonts::trim(pdf, &taken)?;
    }
    Ok(applied)
}

fn add_codes(to: &mut fonts::Codes, from: fonts::Codes) {
    for (font, codes) in from {
        to.entry(font).or_default().extend(codes);
    }
}

fn name(object: &Object, key: &str) -> Vec<u8> {
    object
        .get(key)
        .and_then(|value| value.name())
        .unwrap_or_default()
}

fn integer(object: &Object, key: &str) -> Option<i32> {
    object.get(key)?.int()
}

fn real(object: &Object, key: &str) -> Option<f64> {
    object.get(key)?.real()
}

fn numbers<const N: usize>(object: &Object, key: &str) -> Option<[f64; N]> {
    object.get(key)?.numbers()
}

/// An entry of a resource dictionary.
pub(crate) fn resource(resources: &Object, category: &str, name: &[u8]) -> Option<Object> {
    resources.get(category)?.get(name)
}

/// The page's content, its streams joined.
pub(crate) fn page_content(page: &Object) -> Result<Vec<u8>> {
    let Some(contents) = page.get("Contents") else {
        return Ok(Vec::new());
    };
    if contents.is_stream() {
        return contents.stream();
    }
    let mut joined = Vec::new();
    for part in contents.items().iter().filter(|part| part.is_stream()) {
        joined.extend(part.stream()?);
        joined.push(b'\n');
    }
    Ok(joined)
}

pub(crate) fn page_resources(page: &Object) -> Object {
    page.get_inheritable("Resources")
        .filter(Object::is_dict)
        .unwrap_or_else(|| page.pdf().dict())
}

/// A box, `x0 <= x1` and `y0 <= y1`, in the space of some content.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Area {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

impl Area {
    pub fn around(points: &[(f64, f64)]) -> Self {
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

    pub fn of([a, b, c, d]: [f64; 4]) -> Self {
        Area::around(&[(a, b), (c, d)])
    }

    pub fn and(self, other: Area) -> Self {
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

    /// The area that has both in it.
    fn around_both(self, other: Area) -> Self {
        Area {
            x0: self.x0.min(other.x0),
            y0: self.y0.min(other.y0),
            x1: self.x1.max(other.x1),
            y1: self.y1.max(other.y1),
        }
    }

    /// Whether anything is between its lower and upper edge.
    fn is_high(self) -> bool {
        self.y0 < self.y1
    }

    pub fn covers(self, other: Area) -> bool {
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

    pub fn corners(self) -> [(f64, f64); 4] {
        [
            (self.x0, self.y0),
            (self.x1, self.y0),
            (self.x1, self.y1),
            (self.x0, self.y1),
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Matrix(pub [f64; 6]);

impl Matrix {
    pub const IDENTITY: Matrix = Matrix([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);

    /// The matrix under an object's `/Matrix`.
    pub fn of(object: &Object) -> Self {
        numbers(object, "Matrix").map_or(Matrix::IDENTITY, Matrix)
    }

    /// This matrix, then `next`.
    pub fn then(self, next: Matrix) -> Self {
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

    pub fn point(self, (x, y): (f64, f64)) -> (f64, f64) {
        let [a, b, c, d, e, f] = self.0;
        (a * x + c * y + e, b * x + d * y + f)
    }

    pub fn area(self, area: Area) -> Area {
        Area::around(&area.corners().map(|corner| self.point(corner)))
    }

    pub fn inverse(self) -> Option<Self> {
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
fn boxes(annotation: &Object) -> Vec<Area> {
    let mut boxes = Vec::new();
    if let Some(quads) = annotation.get("QuadPoints") {
        for quad in quads.all_numbers().as_chunks::<8>().0 {
            let [a, b, c, d, e, f, g, h] = *quad;
            let points = [(a, b), (c, d), (e, f), (g, h)];
            boxes.push(Area::around(&points));
        }
    }
    if boxes.is_empty() {
        boxes.extend(numbers(annotation, "Rect").map(Area::of));
    }
    boxes
}

fn is_mark(annotation: &Object) -> bool {
    name(annotation, "Subtype") == b"Redact"
}

impl Marks {
    fn on(page: &Object) -> Self {
        let mut marks = Marks {
            count: 0,
            areas: Vec::new(),
        };
        for annotation in annots(page).iter().filter(|annot| is_mark(annot)) {
            marks.count += 1;
            marks.areas.extend(boxes(annotation));
        }
        marks
    }
}

fn touch(marks: &[Area], area: Area) -> bool {
    marks.iter().any(|mark| area.touches(*mark))
}

// Annotations and form fields.

/// Entries of a note with its text, or what else says it.
const NOTE_TEXT: [&str; 4] = ["Contents", "RC", "Popup", "AF"];

/// Removes the marks, and the annotations and form fields under them. A
/// highlight, shape or drawing only partly under one stays, as it can still
/// be seen, but its note goes. Returns the numbers of the objects that must
/// not stay in the file.
fn remove_annotations(pdf: &Pdf, page: &Object, marks: &Marks) -> HashSet<i32> {
    let all = annots(page);
    let mut removed = HashSet::new();
    let mut fields = Vec::new();
    // Positions in `all` that go.
    let mut going = HashSet::new();
    // Those whose replies and pop-up windows go too.
    let mut silenced = HashSet::new();
    for (index, annotation) in all.iter().enumerate() {
        let subtype = name(annotation, "Subtype");
        if is_mark(annotation) {
            going.insert(index);
            silenced.extend(annotation.number());
            continue;
        }
        if subtype == b"Popup" {
            continue;
        }
        let boxes = boxes(annotation);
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
        silenced.extend(annotation.number());
        if drawn && !covered {
            if let Some(popup) = annotation.get("Popup") {
                removed.extend(popup.number());
            }
            for key in NOTE_TEXT {
                annotation.delete(key);
            }
            continue;
        }
        going.insert(index);
        if subtype == b"Widget" {
            fields.push(annotation.clone());
        }
    }
    // Replies to what went, replies to those, and their pop-up windows.
    loop {
        let before = going.len();
        for (index, annotation) in all.iter().enumerate() {
            if going.contains(&index) {
                continue;
            }
            let key = match name(annotation, "Subtype") == b"Popup" {
                true => "Parent",
                false => "IRT",
            };
            let about = annotation.get(key).and_then(|about| about.number());
            if about.is_some_and(|about| silenced.contains(&about)) {
                going.insert(index);
                silenced.extend(annotation.number());
            }
        }
        if going.len() == before {
            break;
        }
    }
    let kept = pdf.array();
    for (index, annotation) in all.iter().enumerate() {
        if going.contains(&index) {
            removed.extend(annotation.number());
            if let Some(popup) = annotation.get("Popup") {
                removed.extend(popup.number());
            }
        } else {
            kept.push(annotation.clone());
        }
    }
    page.put("Annots", kept);
    remove_fields(pdf, fields, &mut removed);
    removed
}

/// Whether a form field's box can be seen somewhere.
fn is_shown(widget: &Object) -> bool {
    const HIDDEN: i32 = 1 << 1;
    const NO_VIEW: i32 = 1 << 5;
    integer(widget, "F").unwrap_or(0) & (HIDDEN | NO_VIEW) == 0
}

/// Whether any of a field's boxes, or those of fields under it, shows.
fn any_shown(field: &Object, depth: usize) -> bool {
    match field.get("Kids") {
        Some(kids) => depth < DEPTH && kids.items().iter().any(|kid| any_shown(kid, depth + 1)),
        None => is_shown(field),
    }
}

/// Takes form boxes out of their form, with every field left without a box
/// that shows its value.
fn remove_fields(pdf: &Pdf, fields: Vec<Object>, removed: &mut HashSet<i32>) {
    if fields.is_empty() {
        return;
    }
    for field in fields {
        let mut field = field;
        for _ in 0..DEPTH {
            let own = field.number();
            removed.extend(own);
            let Some(parent) = field.get("Parent").filter(Object::is_dict) else {
                break;
            };
            if let (Some(kids), Some(own)) = (parent.get("Kids"), own) {
                remove_references(&kids, &HashSet::from([own]));
            }
            if any_shown(&parent, 0) {
                break;
            }
            // Only hidden boxes are left, if any: they go with the field.
            remove_kids(&parent, removed, 0);
            field = parent;
        }
    }
    let Some(form) = pdf.catalog().get("AcroForm") else {
        return;
    };
    for key in ["Fields", "CO"] {
        if let Some(list) = form.get(key) {
            remove_references(&list, removed);
        }
    }
    // Another copy of every value. Without it the form is a plain one.
    form.delete("XFA");
}

fn remove_kids(field: &Object, removed: &mut HashSet<i32>, depth: usize) {
    if let Some(kids) = field.get("Kids").filter(|_| depth < DEPTH) {
        for kid in kids.items() {
            removed.extend(kid.number());
            remove_kids(&kid, removed, depth + 1);
        }
    }
}

fn remove_references(list: &Object, removed: &HashSet<i32>) {
    for (index, item) in list.items().iter().enumerate().rev() {
        if item
            .number()
            .is_some_and(|number| removed.contains(&number))
        {
            list.remove(index);
        }
    }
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
    /// The codes taken out of its text, by font.
    taken: fonts::Codes,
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
    changed: Option<(Vec<u8>, Object)>,
    trace: Trace,
}

struct Preparer<'a> {
    pdf: &'a Pdf,
    /// The codes taken out of patterns and soft masks.
    taken: fonts::Codes,
    marked: Vec<Marked>,
    /// The form drawings and patterns being read, against loops.
    inside: Vec<i32>,
}

/// Puts entries into a copy of a resource dictionary, copying the
/// dictionaries in it as they change, so that other pages keep theirs.
pub(crate) struct Resources {
    pub dict: Object,
    copied: HashSet<&'static str>,
}

impl Resources {
    pub fn new(from: &Object) -> Self {
        Self {
            dict: from.copy(),
            copied: HashSet::new(),
        }
    }

    /// Makes `category` a copy of its own.
    pub fn take(&mut self, category: &'static str) {
        if self.copied.insert(category) {
            let own = match self.dict.get(category) {
                Some(shared) => shared.copy(),
                None => self.dict.pdf().dict(),
            };
            self.dict.put(category, own);
        }
    }

    pub fn set(&mut self, category: &'static str, name: impl AsRef<[u8]>, value: Object) {
        self.take(category);
        if let Some(entries) = self.dict.get(category) {
            entries.put(name, value);
        }
    }

    /// Adds `value` under a name nothing has, and returns the name.
    pub fn add(&mut self, category: &'static str, value: Object) -> String {
        let taken = |name: &String| resource(&self.dict, category, name.as_bytes()).is_some();
        let name = (1..)
            .map(|number| format!("X{number}"))
            .find(|name| !taken(name))
            .unwrap_or_default();
        self.set(category, &name, value);
        name
    }

    /// Takes out the drawings among `replaced` that `content` no longer
    /// shows.
    pub fn drop_unused(&self, replaced: &[Vec<u8>], content: &[u8]) {
        let Some(drawings) = self.dict.get("XObject") else {
            return;
        };
        let used: HashSet<Vec<u8>> = Operations::new(content)
            .filter(|operation| operation.operator == b"Do")
            .filter_map(|operation| operation.name().map(<[u8]>::to_vec))
            .collect();
        for name in replaced.iter().filter(|name| !used.contains(*name)) {
            drawings.delete(name);
        }
    }
}

/// Writes an operand found in a dictionary object the way content streams
/// have them. `None` for what they cannot hold.
fn written(value: &Object) -> Option<Vec<u8>> {
    if let Some(bytes) = value.bytes() {
        return Some(shown(&bytes).into_bytes());
    }
    Some(value.whole()?.to_string().into_bytes())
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

/// Other programs' own copies of a drawing.
const PRIVATE: [&str; 4] = ["PieceInfo", "Metadata", "OPI", "AF"];

/// The resources of a form drawing, pattern or soft mask: its own, or
/// those of the content around it.
fn resources_of(object: &Object, around: &Object) -> Object {
    object
        .get("Resources")
        .filter(Object::is_dict)
        .unwrap_or_else(|| around.clone())
}

impl Preparer<'_> {
    /// Gives marked content a tag to find it by, when it has a number or
    /// words of its own. Returns its place in `marked`.
    fn tag(
        &mut self,
        operation: &Operation,
        resources: &Object,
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
                let Some(properties) = resource(resources, "Properties", name) else {
                    return Ok(None);
                };
                let mcid = integer(&properties, "MCID");
                let mut inline = format!("<</{TAG} {tag}").into_bytes();
                let mut any = false;
                for key in SPOKEN.into_iter().chain(["MCID", "Lang"]) {
                    if let Some(value) = properties.get(key).as_ref().and_then(written) {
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
        resources: &Object,
        marks: &[Area],
        clip: Area,
        form: Option<i32>,
    ) -> Result<Prepared> {
        let mut own: Option<Resources> = None;
        // The drawings that others stand in for.
        let mut replaced = Vec::new();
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
                    let Some(object) = resource(resources, "XObject", name) else {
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
                        let own = match &mut own {
                            Some(own) => own,
                            none => none.insert(Resources::new(resources)),
                        };
                        replaced.push(name.to_vec());
                        let name = own.add("XObject", copy);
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
            let Some(pattern) = resource(resources, "Pattern", &name) else {
                continue;
            };
            if let Some(copy) = self.redact_pattern(&pattern, resources, marks, &painted.0)? {
                let own = match &mut own {
                    Some(own) => own,
                    none => none.insert(Resources::new(resources)),
                };
                own.set("Pattern", name, copy);
            }
        }
        for (name, used) in masks {
            let Some(settings) = resource(resources, "ExtGState", &name) else {
                continue;
            };
            if let Some(copy) = self.redact_mask(&settings, resources, marks, &used)? {
                let own = match &mut own {
                    Some(own) => own,
                    none => none.insert(Resources::new(resources)),
                };
                own.set("ExtGState", name, copy);
            }
        }

        let changed = if own.is_some() || !edits.is_empty() {
            let content = edits.apply(data);
            let resources = match own {
                Some(own) => {
                    own.drop_unused(&replaced, &content);
                    own.dict
                }
                None => resources.clone(),
            };
            Some((content, resources))
        } else {
            None
        };
        Ok(Prepared { changed, trace })
    }

    /// A copy of a stream object with other content and resources, without
    /// other programs' private copies of it.
    fn copy_stream(&self, object: &Object, content: Vec<u8>, resources: Object) -> Object {
        let copy = self.pdf.add_stream(content, Some(object));
        for key in PRIVATE {
            copy.delete(key);
        }
        copy.put("Resources", resources);
        copy
    }

    /// Makes a form drawing ready where it is drawn. Returns a copy when it
    /// had to change, and what it shows.
    fn prepare_form(
        &mut self,
        form: &Object,
        around: &Object,
        marks: &[Area],
        state: &State,
    ) -> Result<(Option<Object>, Trace)> {
        let own = form.number();
        let looped = own.is_some_and(|own| self.inside.contains(&own));
        if looped || self.inside.len() >= DEPTH || !form.is_stream() {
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
        let content = form.stream()?;
        let resources = resources_of(form, around);
        self.inside.push(own.unwrap_or(0));
        let prepared = self.prepare(&content, &resources, &marks, clip, own);
        self.inside.pop();
        let Prepared { changed, trace } = prepared?;
        let private = PRIVATE.iter().any(|key| form.get(key).is_some());
        let copy = match changed {
            Some((content, resources)) => Some(self.copy_stream(form, content, resources)),
            None if private => Some(self.copy_stream(form, content, resources)),
            None => None,
        };
        Ok((copy, trace))
    }

    /// A copy of a tiling pattern without what is under the marks where it
    /// is painted, or `None` when nothing is.
    fn redact_pattern(
        &mut self,
        pattern: &Object,
        around: &Object,
        marks: &[Area],
        painted: &[Area],
    ) -> Result<Option<Object>> {
        let own = pattern.number();
        if integer(pattern, "PatternType") != Some(1)
            || !pattern.is_stream()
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
        let what = if repeated { TEXT_ONLY } else { ALL };
        self.redact_stream(pattern, around, &inside, tile, what)
            .map(Some)
    }

    /// A copy of a graphics state whose soft mask has nothing under the
    /// marks, or `None` when it has no soft mask that could.
    fn redact_mask(
        &mut self,
        settings: &Object,
        around: &Object,
        marks: &[Area],
        used: &[Matrix],
    ) -> Result<Option<Object>> {
        let Some(mask) = settings.get("SMask").filter(Object::is_dict) else {
            return Ok(None);
        };
        let Some(group) = mask.get("G").filter(Object::is_stream) else {
            return Ok(None);
        };
        if group.number().is_some_and(|own| self.inside.contains(&own))
            || self.inside.len() >= DEPTH
        {
            return Ok(None);
        }
        // Most are a plain gradient, with nothing to read in it.
        let resources = resources_of(&group, around);
        let holds = ["Font", "XObject", "Pattern"]
            .into_iter()
            .any(|kind| resources.get(kind).is_some());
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
        let group = self.redact_stream(&group, around, &inside, clip, ALL)?;
        let mask = mask.copy();
        mask.put("G", group);
        let settings = settings.copy();
        settings.put("SMask", mask);
        Ok(Some(settings))
    }

    /// A copy of a pattern or soft mask, redacted at `marks` in its space.
    fn redact_stream(
        &mut self,
        object: &Object,
        around: &Object,
        marks: &[Area],
        clip: Area,
        what: What,
    ) -> Result<Object> {
        let content = object.stream()?;
        let resources = resources_of(object, around);
        self.inside.push(object.number().unwrap_or(0));
        let prepared = self.prepare(&content, &resources, marks, clip, None);
        self.inside.pop();
        let (content, resources) = prepared?.changed.unwrap_or((content, resources));
        let erased = erase(self.pdf, &content, &resources, marks, what)?;
        add_codes(&mut self.taken, erased.taken);
        let (content, resources) = erased.changed.unwrap_or((content, resources));
        Ok(self.copy_stream(object, content, resources))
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

/// Redacts a page's content with its marks, which become black boxes.
fn redact_page(pdf: &Pdf, page: &Object, marks: &Marks) -> Result<Outcome> {
    let content = page_content(page)?;
    let resources = page_resources(page);
    let clip = page
        .get_inheritable("MediaBox")
        .and_then(|media| media.numbers())
        .map_or(EVERYWHERE, Area::of);
    let mut preparer = Preparer {
        pdf,
        taken: fonts::Codes::new(),
        marked: Vec::new(),
        inside: Vec::new(),
    };
    let prepared = preparer.prepare(&content, &resources, &marks.areas, clip, None)?;
    let marked = preparer.marked;
    let mut taken = preparer.taken;
    let (content, resources) = prepared.changed.unwrap_or((content, resources));
    let erased = erase(pdf, &content, &resources, &marks.areas, ALL)?;
    let boxes = black_boxes(&marks.areas, &erased);
    add_codes(&mut taken, erased.taken);
    let (mut content, resources) = erased.changed.unwrap_or((content, resources));
    let mut finisher = Finisher {
        marked: &marked,
        found: HashSet::new(),
        seen: HashSet::new(),
        outcome: Outcome {
            taken,
            ..Outcome::default()
        },
    };
    if let Some(finished) = finisher.finish(&content, &resources, None)?.0 {
        content = finished;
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
    page.put("Contents", pdf.add_stream(content, None));
    page.put("Resources", resources);
    let mut drawn = String::from("0 g\n");
    for Area { x0, y0, x1, y1 } in &boxes {
        let _ = writeln!(drawn, "{x0} {y0} {} {} re f", x1 - x0, y1 - y0);
    }
    draw_over(page, &pdf.dict(), &drawn);
    Ok(outcome)
}

/// The boxes to draw for the marks. One made from selected text is just as
/// wide as the words, which can tell what they were, so where nothing is
/// beside it that shows as much, it grows a little, to the next of a few
/// places its edge can be. Edges well past the words stay as they are.
fn black_boxes(marks: &[Area], erased: &Erased) -> Vec<Area> {
    let turned = |area: Area| Area {
        x0: area.y0,
        y0: area.x0,
        x1: area.y1,
        y1: area.x1,
    };
    let mut boxes = marks.to_vec();
    for upright in [false, true] {
        let along = |area: Area| if upright { turned(area) } else { area };
        let on_page = |letters: &[Letter]| -> Vec<Area> {
            let letters = letters.iter().filter(|letter| letter.upright == upright);
            letters.map(|letter| along(letter.area)).collect()
        };
        let (kept, removed) = (on_page(&erased.kept), on_page(&erased.removed));
        for mark in &mut boxes {
            let own = along(*mark);
            let step = ((own.y1 - own.y0) / 2.0).clamp(4.0, 12.0);
            let under = removed.iter().filter(|letter| own.touches(**letter));
            let words = under.fold(None, |all: Option<Area>, letter| {
                Some(all.map_or(*letter, |all| all.around_both(*letter)))
            });
            let Some(words) = words else { continue };
            // Whether text is close to an area, on its line.
            let beside = |area: Area| {
                let near = Area {
                    x0: area.x0 - step,
                    x1: area.x1 + step,
                    ..area
                };
                let side = |from: f64, to: f64| {
                    kept.iter().chain(&removed).any(|letter| {
                        letter.and(near).is_high() && letter.x1 > from && letter.x0 < to
                    })
                };
                (side(near.x0, area.x0 - 0.01), side(area.x1 + 0.01, near.x1))
            };
            // Lines that begin or end where this one does tell as much.
            let lines = |starts: bool| {
                let edge = |area: &Area| if starts { area.x0 } else { area.x1 };
                kept.iter()
                    .chain(&removed)
                    .filter(|letter| !letter.and(own).is_high())
                    .filter(|letter| (edge(letter) - edge(&words)).abs() < 0.5)
                    .filter(|letter| match starts {
                        true => !beside(**letter).0,
                        false => !beside(**letter).1,
                    })
                    .count()
            };
            let mut wider = own;
            let (before, after) = beside(own.around_both(words));
            if (own.x1 - words.x1).abs() < step / 2.0 && !after && lines(false) < 2 {
                wider.x1 = (own.x1 / step).ceil() * step;
            }
            if (own.x0 - words.x0).abs() < step / 2.0 && !before && lines(true) < 1 {
                wider.x0 = (own.x0 / step).floor() * step;
            }
            *mark = along(wider);
        }
    }
    boxes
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
        resources: &Object,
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
                        && let Some(object) = resource(resources, "XObject", name)
                        && self::name(&object, "Subtype") == b"Form"
                    {
                        text.extend(self.finish_stream(&object, resources)?);
                    }
                }
                b"scn" | b"SCN" => {
                    if let Some(name) = operation.name()
                        && let Some(pattern) = resource(resources, "Pattern", name)
                    {
                        self.finish_stream(&pattern, resources)?;
                    }
                }
                b"gs" => {
                    if let Some(name) = operation.name()
                        && let Some(settings) = resource(resources, "ExtGState", name)
                        && let Some(mask) = settings.get("SMask").filter(Object::is_dict)
                        && let Some(group) = mask.get("G")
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

    fn finish_stream(&mut self, object: &Object, around: &Object) -> Result<Vec<u8>> {
        // Each use has a drawing of its own, so one seen before is a
        // pattern or mask, or lost nothing.
        if !object.is_stream() || !object.number().is_some_and(|own| self.seen.insert(own)) {
            return Ok(Vec::new());
        }
        let content = object.stream()?;
        let resources = resources_of(object, around);
        let (changed, text) = self.finish(&content, &resources, object.number())?;
        if let Some(content) = changed {
            object.set_stream(content);
        }
        Ok(text)
    }
}

// The structure tree.

/// An element of the structure tree on the way to those under it.
struct Element {
    object: Object,
    parent: Option<usize>,
    page: Option<i32>,
    touched: bool,
}

/// Takes the words out of the structure elements whose content lost
/// something, and out of the elements around them, which can repeat them.
fn silence_structure(pdf: &Pdf, pages: &HashMap<i32, Outcome>, removed: &HashSet<i32>) {
    let Some(root) = pdf.catalog().get("StructTreeRoot") else {
        return;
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
        let object = elements[at].object.clone();
        let page = match object.get("Pg") {
            Some(page) => page.number(),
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
        let kids = match object.get("K") {
            Some(kids) if kids.is_array() => kids.items(),
            Some(kid) => vec![kid],
            None => Vec::new(),
        };
        for kid in kids {
            if let Some(mcid) = kid.whole() {
                elements[at].touched |= lost(page, None, mcid);
                continue;
            }
            if !kid.is_dict() {
                continue;
            }
            match name(&kid, "Type").as_slice() {
                b"MCR" => {
                    let page = match kid.get("Pg") {
                        Some(page) => page.number(),
                        None => page,
                    };
                    let form = kid.get("Stm").and_then(|form| form.number());
                    if let Some(mcid) = integer(&kid, "MCID") {
                        elements[at].touched |= lost(page, form, mcid);
                    }
                    // The drawing it is in was replaced.
                    if let Some(after) = page
                        .and_then(|page| pages.get(&page))
                        .and_then(|outcome| outcome.replaced.get(&form?))
                    {
                        kid.put("Stm", pdf.object(*after));
                    }
                }
                b"OBJR" => {
                    let object = kid.get("Obj").and_then(|object| object.number());
                    elements[at].touched |= object.is_some_and(|object| removed.contains(&object));
                }
                _ => {
                    if kid.number().is_none_or(|own| seen.insert(own)) {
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
        let object = &elements[at].object;
        for key in SPOKEN.into_iter().chain(["T", "AF"]) {
            object.delete(key);
        }
        if let Some(attributes) = object.get("A") {
            let attributes = match attributes.is_array() {
                true => attributes.items(),
                false => vec![attributes],
            };
            for attributes in attributes {
                // A table's summary, a form field's description, and the
                // size of what was there.
                for key in ["Summary", "Desc", "BBox", "Width", "Height"] {
                    attributes.delete(key);
                }
            }
        }
    }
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
fn list(resources: &Object, listed: &mut HashSet<i32>) {
    for category in ["XObject", "Pattern", "ExtGState", "Font", "Properties"] {
        let Some(dict) = resources.get(category) else {
            continue;
        };
        for (_, object) in dict.entries() {
            match category {
                "ExtGState" => {
                    if let Some(group) = object.get("SMask").and_then(|mask| mask.get("G")) {
                        list_object(&group, listed);
                    }
                }
                // Fonts are not redacted, but a drawn letter can name
                // images of its own.
                "Font" => {
                    if name(&object, "Subtype") == b"Type3"
                        && let Some(own) = object.number()
                        && listed.insert(-own)
                        && let Some(resources) = object.get("Resources")
                    {
                        list(&resources, listed);
                    }
                }
                "Properties" => {
                    if speaks(&object) {
                        listed.extend(object.number());
                    }
                }
                _ => list_object(&object, listed),
            }
        }
    }
}

fn speaks(properties: &Object) -> bool {
    SPOKEN.iter().any(|key| properties.get(key).is_some())
}

fn list_object(object: &Object, listed: &mut HashSet<i32>) {
    let Some(own) = object.number().filter(|_| object.is_stream()) else {
        return;
    };
    if !listed.insert(own) {
        return;
    }
    if let Some(resources) = object.get("Resources") {
        list(&resources, listed);
    }
    list_image_parts(object, listed);
}

/// The mask and other versions that belong to an image.
fn list_image_parts(image: &Object, listed: &mut HashSet<i32>) {
    for key in ["SMask", "Mask"] {
        if let Some(mask) = image.get(key).filter(Object::is_stream) {
            listed.extend(mask.number());
        }
    }
    if let Some(alternates) = image.get("Alternates") {
        for alternate in alternates.items() {
            if let Some(image) = alternate.get("Image") {
                listed.extend(image.number());
            }
        }
    }
}

/// The streams of a page's content.
fn list_contents(page: &Object, listed: &mut HashSet<i32>) {
    if let Some(contents) = page.get("Contents") {
        if contents.is_stream() {
            listed.extend(contents.number());
        } else {
            listed.extend(contents.items().iter().filter_map(Object::number));
        }
    }
}

impl Gone {
    /// Notes what a page uses, before it is redacted.
    fn list_page(&mut self, page: &Object) {
        list_contents(page, &mut self.used);
        let Some(resources) = page.get_inheritable("Resources") else {
            return;
        };
        list(&resources, &mut self.used);
        if let Some(properties) = resources.get("Properties")
            && let Some(own) = properties.number().or(resources.number())
        {
            for (key, words) in properties.entries() {
                if words.number().is_none() && speaks(&words) {
                    self.words.insert((own, key));
                }
            }
        }
    }

    /// Erases what is no longer drawn on any page.
    fn erase(mut self, pdf: &Pdf) -> Result<()> {
        let mut drawn = Drawn::default();
        for page in pdf.pages().iter() {
            for annotation in annots(page) {
                if let Some(own) = annotation.number() {
                    self.objects.remove(&own);
                }
                if let Some(looks) = annotation.get("AP") {
                    for (_, look) in looks.entries() {
                        if look.is_stream() {
                            self.draw_object(&look, &look, &mut drawn)?;
                        } else {
                            for (_, look) in look.entries() {
                                self.draw_object(&look, &look, &mut drawn)?;
                            }
                        }
                    }
                }
            }
            list_contents(page, &mut drawn.objects);
            let resources = page_resources(page);
            if self.names_any(&resources) {
                self.draw(&page_content(page)?, &resources, &mut drawn)?;
            }
        }
        for own in self.used.iter().filter(|own| **own > 0) {
            if !drawn.objects.contains(own) {
                pdf.delete(*own);
            }
        }
        for own in &self.objects {
            pdf.delete(*own);
        }
        for (own, name) in self.words.difference(&drawn.words) {
            let holder = pdf.object(*own);
            // The dictionary itself, or the resources it is written out in.
            let properties = match holder.get("Properties") {
                Some(properties) if properties.is_dict() => properties,
                _ => holder,
            };
            properties.delete(name);
        }
        Ok(())
    }

    /// Whether resources name anything a redacted page used, so that the
    /// content they are for must be read.
    fn names_any(&self, resources: &Object) -> bool {
        let mut listed = HashSet::new();
        list(resources, &mut listed);
        !self.words.is_empty() || listed.iter().any(|own| *own > 0 && self.used.contains(own))
    }

    fn draw_object(&self, object: &Object, around: &Object, drawn: &mut Drawn) -> Result<()> {
        let Some(own) = object.number().filter(|_| object.is_stream()) else {
            return Ok(());
        };
        if !drawn.objects.insert(own) {
            return Ok(());
        }
        list_image_parts(object, &mut drawn.objects);
        if name(object, "Subtype") == b"Image" {
            return Ok(());
        }
        let resources = resources_of(object, around);
        if self.names_any(&resources) {
            self.draw(&object.stream()?, &resources, drawn)?;
        }
        Ok(())
    }

    /// Notes everything a content stream draws.
    fn draw(&self, content: &[u8], resources: &Object, drawn: &mut Drawn) -> Result<()> {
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
            let Some(object) = resource(resources, category, name) else {
                continue;
            };
            match category {
                "ExtGState" => {
                    if let Some(group) = object.get("SMask").and_then(|mask| mask.get("G")) {
                        self.draw_object(&group, resources, drawn)?;
                    }
                }
                "Properties" => {
                    drawn.objects.extend(object.number());
                    let holder = resources
                        .get("Properties")
                        .and_then(|properties| properties.number())
                        .or(resources.number());
                    if let Some(holder) = holder {
                        drawn.words.insert((holder, name.to_vec()));
                    }
                }
                "Font" => {
                    if self::name(&object, "Subtype") == b"Type3"
                        && object.number().is_none_or(|own| drawn.objects.insert(own))
                        && let Some(letters) = object.get("CharProcs")
                    {
                        let resources = resources_of(&object, resources);
                        for (_, letter) in letters.entries() {
                            if letter.is_stream() {
                                self.draw(&letter.stream()?, &resources, drawn)?;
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
