//! Finds the areas of a page that keep their colors when the page is shown
//! in others, from the content that draws it.

use std::collections::HashSet;
use std::sync::Arc;

use crate::content::{Operand, Operations};
use crate::engine::{Kept, KeptArea, Result};
use crate::functions::Color;
use crate::geometry::{PixelRect, Rect};
use crate::object::{Graft, Object, PageSpace, Pdf, WriteOptions};
use crate::pdf_annotations::{annots, subtype};
use crate::pdf_pages::{current_look, look_matrix};
use crate::pdfium::{File, Page};
use crate::pdfium_engine::Source;

/// A page with more areas than this keeps all its colors.
const MAX_AREAS: usize = 512;
/// How many of a page's images are looked at for ink on white; the rest
/// count as pictures.
const MAX_SAMPLES: usize = 16;
/// Pixels across an image's sample, and across the blocks of it that tell
/// solid areas from strokes.
const SAMPLE: usize = 512;
const BLOCK: usize = 32;
/// The darkest channel of white paper, scanned paper included.
const PAPER: u8 = 200;
/// Points across the smallest colored box that keeps its color, so that
/// thin rules follow the ink.
const SMALLEST_FILL: f32 = 6.0;
/// Forms inside forms deeper than this are not looked at.
const DEPTH: usize = 16;
/// Operators looked at on a page before it counts as a picture whole.
const MAX_OPERATIONS: usize = 5_000_000;

type Matrix = [f64; 6];

/// `a` first, then `b`.
fn product(a: Matrix, b: Matrix) -> Matrix {
    [
        a[0] * b[0] + a[1] * b[2],
        a[0] * b[1] + a[1] * b[3],
        a[2] * b[0] + a[3] * b[2],
        a[2] * b[1] + a[3] * b[3],
        a[4] * b[0] + a[5] * b[2] + b[4],
        a[4] * b[1] + a[5] * b[3] + b[5],
    ]
}

fn bounds(points: impl IntoIterator<Item = (f64, f64)>) -> Option<Rect> {
    points
        .into_iter()
        .map(|(x, y)| Rect::new(x as f32, y as f32, x as f32, y as f32))
        .reduce(|all, one| all.union(&one))
}

/// A box through a matrix.
fn placed([x0, y0, x1, y1]: [f64; 4], [a, b, c, d, e, f]: Matrix) -> Rect {
    let corners = [(x0, y0), (x1, y0), (x0, y1), (x1, y1)];
    bounds(corners.map(|(x, y)| (a * x + c * y + e, b * x + d * y + f))).unwrap_or_default()
}

fn shared(a: Rect, b: Rect) -> Rect {
    Rect::new(
        a.x0.max(b.x0),
        a.y0.max(b.y0),
        a.x1.min(b.x1),
        a.y1.min(b.y1),
    )
}

pub(crate) fn areas(source: &Source, annotations: bool) -> Option<Vec<KeptArea>> {
    let pdf = Pdf::open(Arc::clone(&source.bytes)).ok()?;
    if let Some(password) = &source.password {
        pdf.authenticate(password);
    }
    let page = pdf.page(source.index).ok()?;
    let space = PageSpace::of(&page);
    let size = space.size();
    let whole = Rect::new(0.0, 0.0, size.width, size.height);
    let mut watch = Watch {
        areas: Vec::new(),
        hidden: hidden_layers(&pdf),
        tiles: 0,
        samples: 0,
        operations: 0,
    };
    let state = State {
        matrix: space.matrix(),
        clip: whole,
        fill: Paint::default(),
        space: None,
        multiply: false,
    };
    let resources = page
        .get_inheritable("Resources")
        .unwrap_or_else(|| pdf.dict());
    let mut content = Vec::new();
    let contents = page.get("Contents");
    let parts = match contents {
        Some(contents) if contents.is_array() => contents.items(),
        Some(contents) => vec![contents],
        None => Vec::new(),
    };
    for part in parts {
        content.extend(part.stream().unwrap_or_default());
        content.push(b'\n');
    }
    watch.run(&content, &resources, &state, 0);
    if annotations {
        for annot in annots(&page) {
            const NOT_SHOWN: i32 = 1 << 1 | 1 << 5;
            let flags = annot.get("F").and_then(|flags| flags.int()).unwrap_or(0);
            if flags & NOT_SHOWN != 0 || matches!(subtype(&annot).as_str(), "Popup" | "Link") {
                continue;
            }
            if let Some(form) = current_look(&annot)
                && let Some(matrix) = look_matrix(&annot, &form)
            {
                let state = State {
                    matrix: product(matrix, state.matrix),
                    ..state.clone()
                };
                watch.form(&form, &resources, &state, 0);
            }
        }
    }
    if watch.is_full() {
        return Some(vec![KeptArea {
            rect: whole,
            kind: Kept::Picture,
        }]);
    }
    Some(watch.areas)
}

/// The numbers of the layers that are not shown.
fn hidden_layers(pdf: &Pdf) -> HashSet<i32> {
    let list = |layers: Option<Object>| -> Vec<i32> {
        let layers = layers.map(|layers| layers.items()).unwrap_or_default();
        layers.iter().filter_map(Object::number).collect()
    };
    let Some(layers) = pdf.catalog().get("OCProperties") else {
        return HashSet::new();
    };
    let Some(default) = layers.get("D") else {
        return HashSet::new();
    };
    let mut hidden = HashSet::new();
    if default
        .get("BaseState")
        .and_then(|state| state.name())
        .as_deref()
        == Some(b"OFF")
    {
        hidden.extend(list(layers.get("OCGs")));
        for shown in list(default.get("ON")) {
            hidden.remove(&shown);
        }
    }
    hidden.extend(list(default.get("OFF")));
    hidden
}

/// What a fill puts down.
#[derive(Clone, Default)]
enum Paint {
    #[default]
    Black,
    Rgb([f32; 3]),
    Pattern(Object),
    /// A color that cannot be told.
    Unknown,
}

#[derive(Clone)]
struct State {
    /// To the page as it is shown.
    matrix: Matrix,
    clip: Rect,
    fill: Paint,
    space: Option<Color>,
    /// Whether what is drawn multiplies its colors into the page.
    multiply: bool,
}

struct Watch {
    areas: Vec<KeptArea>,
    hidden: HashSet<i32>,
    /// Open pattern tiles, drawn in many places.
    tiles: usize,
    samples: usize,
    operations: usize,
}

/// A path's points in its own coordinates.
#[derive(Default)]
struct Shape {
    points: Vec<(f64, f64)>,
    curved: bool,
}

impl Shape {
    fn bounds(&self) -> Option<[f64; 4]> {
        let (&(x, y), rest) = self.points.split_first()?;
        Some(rest.iter().fold([x, y, x, y], |[x0, y0, x1, y1], &(x, y)| {
            [x0.min(x), y0.min(y), x1.max(x), y1.max(y)]
        }))
    }

    /// Whether it is an upright box.
    fn is_box(&self) -> bool {
        let Some([x0, y0, x1, y1]) = self.bounds() else {
            return false;
        };
        let near = |a: f64, b: f64| (a - b).abs() < 0.01;
        !self.curved
            && (4..=5).contains(&self.points.len())
            && self
                .points
                .iter()
                .all(|&(x, y)| (near(x, x0) || near(x, x1)) && (near(y, y0) || near(y, y1)))
    }
}

impl Watch {
    fn is_full(&self) -> bool {
        self.areas.len() > MAX_AREAS || self.operations > MAX_OPERATIONS
    }

    fn keep(&mut self, state: &State, rect: Rect, kind: Kept) {
        let rect = match self.tiles > 0 {
            true => state.clip,
            false => shared(rect, state.clip),
        };
        if rect.width() > 0.0 && rect.height() > 0.0 && !self.is_full() {
            self.areas.push(KeptArea { rect, kind });
        }
    }

    fn is_hidden(&self, layer: Option<Object>) -> bool {
        let Some(layer) = layer.filter(|_| !self.hidden.is_empty()) else {
            return false;
        };
        let is_off = |layer: &Object| {
            layer
                .number()
                .is_some_and(|number| self.hidden.contains(&number))
        };
        match layer.get("OCGs") {
            Some(layers) if layers.is_array() => {
                layers.len() > 0 && layers.items().iter().all(is_off)
            }
            Some(layer) => is_off(&layer),
            None => is_off(&layer),
        }
    }

    fn form(&mut self, form: &Object, resources: &Object, state: &State, depth: usize) {
        if depth > DEPTH || self.is_hidden(form.get("OC")) {
            return;
        }
        let Ok(content) = form.stream() else {
            return;
        };
        let mut state = state.clone();
        if let Some(matrix) = form.get("Matrix").and_then(|matrix| matrix.numbers()) {
            state.matrix = product(matrix, state.matrix);
        }
        if let Some(area) = form.get("BBox").and_then(|area| area.numbers()) {
            state.clip = shared(state.clip, placed(area, state.matrix));
        }
        let resources = form.get("Resources").unwrap_or_else(|| resources.clone());
        self.run(&content, &resources, &state, depth + 1);
    }

    fn run(&mut self, content: &[u8], resources: &Object, state: &State, depth: usize) {
        let mut state = state.clone();
        let mut saved = Vec::new();
        let mut shape = Shape::default();
        let mut clips = false;
        // Marked content, and whether each part of it is hidden.
        let mut marked: Vec<bool> = Vec::new();
        let named = |kind: &str, name: Option<&[u8]>| resources.get(kind)?.get(name?);
        for operation in Operations::new(content) {
            self.operations += 1;
            if self.is_full() {
                return;
            }
            let hidden = marked.contains(&true);
            match &operation.operator[..] {
                b"q" if saved.len() < 1000 => saved.push(state.clone()),
                b"Q" => {
                    if let Some(before) = saved.pop() {
                        state = before;
                    }
                }
                b"cm" => {
                    if let Some(matrix) = operation.numbers() {
                        state.matrix = product(matrix, state.matrix);
                    }
                }
                b"gs" => {
                    let blend = named("ExtGState", operation.name()).and_then(|set| set.get("BM"));
                    let blend = blend.and_then(|blend| match blend.is_array() {
                        true => blend.at(0)?.name(),
                        false => blend.name(),
                    });
                    if let Some(blend) = blend {
                        state.multiply = blend == b"Multiply";
                    }
                }
                b"g" | b"rg" | b"k" => {
                    let space = match &operation.operator[..] {
                        b"g" => Color::Gray,
                        b"rg" => Color::Rgb,
                        _ => Color::Cmyk,
                    };
                    state.fill = painted(&space, &operation.operands);
                    state.space = Some(space);
                }
                b"cs" => {
                    let name = operation.name().unwrap_or_default();
                    state.space = Color::named(name, resources);
                    state.fill = Paint::Black;
                }
                b"sc" | b"scn" => {
                    let pattern = named("Pattern", operation.name());
                    state.fill = match (pattern, &state.space) {
                        (Some(pattern), _) => Paint::Pattern(pattern),
                        (None, Some(space)) => painted(space, &operation.operands),
                        (None, None) => Paint::Unknown,
                    };
                }
                b"m" | b"l" => {
                    if let Some([x, y]) = operation.numbers() {
                        shape.points.push((x, y));
                    }
                }
                b"c" => {
                    if let Some([a, b, c, d, e, f]) = operation.numbers() {
                        shape.curved = true;
                        shape.points.extend([(a, b), (c, d), (e, f)]);
                    }
                }
                b"v" | b"y" => {
                    if let Some([a, b, c, d]) = operation.numbers() {
                        shape.curved = true;
                        shape.points.extend([(a, b), (c, d)]);
                    }
                }
                b"re" => {
                    if let Some([x, y, width, height]) = operation.numbers() {
                        let (right, top) = (x + width, y + height);
                        shape
                            .points
                            .extend([(x, y), (right, y), (right, top), (x, top)]);
                    }
                }
                b"W" | b"W*" => clips = true,
                b"f" | b"F" | b"f*" | b"B" | b"B*" | b"b" | b"b*" | b"S" | b"s" | b"n" => {
                    let fills = !matches!(&operation.operator[..], b"S" | b"s" | b"n");
                    if fills && !hidden {
                        self.fill(&shape, resources, &state, depth);
                    }
                    if std::mem::take(&mut clips) {
                        let area = shape.bounds().map(|area| placed(area, state.matrix));
                        state.clip = shared(state.clip, area.unwrap_or_default());
                    }
                    shape = Shape::default();
                }
                b"sh" if !hidden => self.keep(&state, state.clip, Kept::Picture),
                b"BI" if !hidden => {
                    // A stencil in the color of the ink follows the ink.
                    let is_mask = operation.operands.iter().any(|operand| {
                        matches!(operand, Operand::Name(name) if name == b"IM" || name == b"ImageMask")
                    });
                    if is_mask {
                        continue;
                    }
                    let area = placed([0.0, 0.0, 1.0, 1.0], state.matrix);
                    if area.width() > SMALLEST_FILL && area.height() > SMALLEST_FILL {
                        self.keep(&state, area, Kept::Picture);
                    }
                }
                b"Do" if !hidden => {
                    if let Some(object) = named("XObject", operation.name()) {
                        match object
                            .get("Subtype")
                            .and_then(|kind| kind.name())
                            .as_deref()
                        {
                            Some(b"Image") => self.image(&object, &state),
                            _ => self.form(&object, resources, &state, depth),
                        }
                    }
                }
                b"BMC" => marked.push(false),
                b"BDC" => {
                    let layer = match operation.operands.first() {
                        Some(Operand::Name(tag)) if tag == b"OC" => {
                            named("Properties", operation.name())
                        }
                        _ => None,
                    };
                    marked.push(self.is_hidden(layer));
                }
                b"EMC" => {
                    marked.pop();
                }
                _ => {}
            }
        }
    }

    fn fill(&mut self, shape: &Shape, resources: &Object, state: &State, depth: usize) {
        let Some(area) = shape.bounds() else {
            return;
        };
        let rect = placed(area, state.matrix);
        match &state.fill {
            Paint::Pattern(pattern) => {
                let state = State {
                    clip: shared(state.clip, rect),
                    fill: Paint::Black,
                    ..state.clone()
                };
                if pattern.is_stream() {
                    self.tiles += 1;
                    self.form(pattern, resources, &state, depth);
                    self.tiles -= 1;
                } else {
                    self.keep(&state, rect, Kept::Picture);
                }
            }
            _ if state.multiply => self.keep(state, rect, Kept::Highlight),
            Paint::Rgb(color) => {
                if shape.is_box()
                    && rect.width() >= SMALLEST_FILL
                    && rect.height() >= SMALLEST_FILL
                    && is_strong(*color)
                {
                    self.keep(state, rect, Kept::Fill);
                }
            }
            Paint::Black | Paint::Unknown => {}
        }
    }

    fn image(&mut self, image: &Object, state: &State) {
        let is_mask = image
            .get("ImageMask")
            .is_some_and(|mask| mask.bool() == Some(true));
        if is_mask || self.is_hidden(image.get("OC")) {
            return;
        }
        let area = placed([0.0, 0.0, 1.0, 1.0], state.matrix);
        if self.samples < MAX_SAMPLES {
            self.samples += 1;
            if is_ink_on_white(image).unwrap_or(false) {
                return;
            }
        }
        self.keep(state, area, Kept::Picture);
    }
}

fn painted(space: &Color, operands: &[Operand]) -> Paint {
    let values: Vec<f64> = operands
        .iter()
        .filter_map(|operand| match operand {
            Operand::Number(value) => Some(*value),
            _ => None,
        })
        .collect();
    space.rgb(&values).map_or(Paint::Unknown, Paint::Rgb)
}

/// Whether a fill's color stays bright or saturated on a dark page, so that
/// the text on it would no longer stand out.
fn is_strong(rgb: [f32; 3]) -> bool {
    let high = rgb.iter().copied().fold(0.0, f32::max);
    let low = rgb.iter().copied().fold(1.0, f32::min);
    high - low > 0.12 && low < 0.8
}

/// Whether `image` is strokes on white or on nothing, as a scanned page, a
/// signature or a line drawing, rather than a picture: mostly white, with
/// hardly a solid area.
fn is_ink_on_white(image: &Object) -> Result<bool> {
    let side = SAMPLE as f32;
    let pdf = Pdf::new();
    let page = pdf.new_page(0, crate::geometry::Size::new(side, side))?;
    let images = pdf.dict();
    images.put("Im", Graft::new(&pdf).copy(image));
    let resources = pdf.dict();
    resources.put("XObject", images);
    page.put("Resources", resources);
    let content = format!("{SAMPLE} 0 0 {SAMPLE} 0 0 cm /Im Do");
    page.put("Contents", pdf.add_stream(content.into_bytes(), None));
    let file = File::open(Arc::new(pdf.write(&WriteOptions::default())), None)?;
    let side = SAMPLE as u32;
    let area = PixelRect {
        x: 0,
        y: 0,
        width: side,
        height: side,
    };
    let sample = Page::open(&file, 0)?.draw((side, side), area, false, false)?;

    const BLOCKS: usize = SAMPLE / BLOCK;
    let mut white = [0_usize; BLOCKS * BLOCKS];
    for (index, [red, green, blue, _]) in sample.pixels.as_chunks::<4>().0.iter().enumerate() {
        if [red, green, blue]
            .into_iter()
            .all(|channel| *channel > PAPER)
        {
            let (x, y) = (index % SAMPLE, index / SAMPLE);
            white[y / BLOCK * BLOCKS + x / BLOCK] += 1;
        }
    }
    let solid = white.iter().filter(|white| **white == 0).count();
    Ok(solid <= 2 && white.iter().sum::<usize>() * 10 >= SAMPLE * SAMPLE * 6)
}
