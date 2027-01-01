//! How annotations look on the page: the drawing each has with it, so that
//! every viewer shows the same.

use std::borrow::Cow;
use std::fmt::Write;

use crate::annotation::{
    Align, Annotation, Font, Kind, LineEnd, REDACTION_SHADE, Rgb, StampContent, Style, TextMarkup,
    TextRun,
};
use crate::engine::Bitmap;
use crate::geometry::{Point, Quad, Rect};
use crate::object::{Object, PageSpace, Pdf, packed};
use crate::typeset::{self, LINE_HEIGHT, Setting, number};

/// The side of a note's icon, in points.
const NOTE_ICON: f32 = 16.0;
/// Puts the control points of a curve on a quarter circle.
const KAPPA: f32 = 0.552_284_8;

/// A drawing: content in points from the top left of the page as it is
/// shown, but with y going up, so mostly negative.
pub(crate) struct Look {
    pub content: String,
    pub resources: Object,
    /// What it takes up of the page.
    pub bounds: Rect,
}

/// Content under construction.
#[derive(Default)]
struct Pen(String);

impl Pen {
    fn put(&mut self, numbers: &[f32], operator: &str) {
        for value in numbers {
            let _ = write!(self.0, "{} ", number(*value));
        }
        self.0.push_str(operator);
        self.0.push('\n');
    }

    fn stroke_color(&mut self, color: Rgb) {
        self.put(&[color.red, color.green, color.blue], "RG");
    }

    fn fill_color(&mut self, color: Rgb) {
        self.put(&[color.red, color.green, color.blue], "rg");
    }

    fn width(&mut self, width: f32) {
        self.put(&[width], "w");
    }

    fn move_to(&mut self, point: Point) {
        self.put(&[point.x, -point.y], "m");
    }

    fn line_to(&mut self, point: Point) {
        self.put(&[point.x, -point.y], "l");
    }

    fn curve_to(&mut self, a: Point, b: Point, end: Point) {
        self.put(&[a.x, -a.y, b.x, -b.y, end.x, -end.y], "c");
    }

    fn path(&mut self, points: &[Point], closed: bool) {
        for (index, point) in points.iter().enumerate() {
            match index {
                0 => self.move_to(*point),
                _ => self.line_to(*point),
            }
        }
        if closed && !points.is_empty() {
            self.put(&[], "h");
        }
    }

    fn rect(&mut self, rect: Rect) {
        self.put(&[rect.x0, -rect.y1, rect.width(), rect.height()], "re");
    }

    fn ellipse(&mut self, rect: Rect) {
        let center = rect.center();
        let (rx, ry) = (rect.width() / 2.0, rect.height() / 2.0);
        let at = |x: f32, y: f32| Point::new(center.x + x * rx, center.y + y * ry);
        self.move_to(at(1.0, 0.0));
        self.curve_to(at(1.0, KAPPA), at(KAPPA, 1.0), at(0.0, 1.0));
        self.curve_to(at(-KAPPA, 1.0), at(-1.0, KAPPA), at(-1.0, 0.0));
        self.curve_to(at(-1.0, -KAPPA), at(-KAPPA, -1.0), at(0.0, -1.0));
        self.curve_to(at(KAPPA, -1.0), at(1.0, -KAPPA), at(1.0, 0.0));
        self.put(&[], "h");
    }

    fn dash(&mut self, width: f32) {
        let dash = number(dash(width));
        let _ = writeln!(self.0, "[{dash} {dash}] 0 d");
    }

    /// Paints the path: filled, outlined, both or not at all.
    fn paint(&mut self, fills: bool, strokes: bool) {
        self.put(
            &[],
            match (fills, strokes) {
                (true, true) => "B",
                (true, false) => "f",
                (false, true) => "S",
                (false, false) => "n",
            },
        );
    }
}

/// How long the dashes of a line are, and the gaps between them.
pub fn dash(width: f32) -> f32 {
    (width * 3.0).max(3.0)
}

pub(crate) fn expanded(rect: Rect, by: f32) -> Rect {
    Rect::new(rect.x0 - by, rect.y0 - by, rect.x1 + by, rect.y1 + by)
}

fn bounds(points: impl IntoIterator<Item = Point>) -> Option<Rect> {
    points
        .into_iter()
        .map(|point| Rect::new(point.x, point.y, point.x, point.y))
        .reduce(|all, one| all.union(&one))
}

/// The drawing of an annotation, of any kind but those with a picture of
/// their own.
pub(crate) fn look(pdf: &Pdf, annotation: &Annotation) -> Option<Look> {
    let resources = pdf.dict();
    let style = &annotation.style;
    let mut pen = Pen::default();
    let mut multiply = false;
    let line_width = style.line_width.max(0.0);
    let bounds = match &annotation.kind {
        Kind::Markup { style: kind, quads } => {
            multiply = *kind == TextMarkup::Highlight;
            let color = style.color.unwrap_or(Rgb::BLACK);
            pen.stroke_color(color);
            pen.fill_color(color);
            quads
                .iter()
                .map(|quad| markup(&mut pen, *kind, *quad))
                .reduce(|all, one| all.union(&one))?
        }
        Kind::Ink(strokes) => {
            pen.stroke_color(style.color.unwrap_or(Rgb::BLACK));
            pen.width(line_width);
            pen.put(&[], "1 J 1 j");
            if style.dashed {
                pen.dash(line_width);
            }
            for stroke in strokes {
                match stroke[..] {
                    // A line to where it starts is a dot.
                    [point] => pen.path(&[point, point], false),
                    _ => pen.path(stroke, false),
                }
                pen.paint(false, true);
            }
            expanded(bounds(strokes.iter().flatten().copied())?, line_width + 6.0)
        }
        Kind::Square | Kind::Circle => {
            let strokes = begin_shape(&mut pen, annotation);
            match annotation.kind {
                Kind::Square => pen.rect(annotation.rect),
                _ => pen.ellipse(annotation.rect),
            }
            pen.paint(style.fill.is_some(), strokes);
            expanded(annotation.rect, line_width)
        }
        Kind::Polygon(points) | Kind::PolyLine(points) => {
            let strokes = begin_shape(&mut pen, annotation);
            let closed = matches!(annotation.kind, Kind::Polygon(_));
            pen.path(points, closed);
            pen.paint(closed && style.fill.is_some(), strokes);
            expanded(bounds(points.iter().copied())?, line_width)
        }
        Kind::Line {
            start,
            end,
            endings,
        } => {
            let strokes = begin_shape(&mut pen, annotation);
            pen.path(&[*start, *end], false);
            pen.paint(false, strokes);
            if style.dashed {
                pen.put(&[], "[] 0 d");
            }
            let mut points = vec![*start, *end];
            for (ending, tip, from) in [(endings.0, *start, *end), (endings.1, *end, *start)] {
                let fills = style.fill.is_some();
                points.extend(line_end(&mut pen, ending, tip, from, line_width, fills));
            }
            expanded(bounds(points)?, line_width)
        }
        Kind::FreeText => {
            text_box(&mut pen, pdf, &resources, annotation);
            annotation.rect
        }
        Kind::Note => {
            let corner = Point::new(annotation.rect.x0, annotation.rect.y0);
            note(&mut pen, corner, style.color);
            Rect::new(
                corner.x,
                corner.y,
                corner.x + annotation.rect.width().max(NOTE_ICON),
                corner.y + annotation.rect.height().max(NOTE_ICON),
            )
        }
        Kind::Redact => return Some(redaction(pdf, annotation.rect)),
        Kind::Stamp => {
            let name = annotation.subject.as_deref().unwrap_or("Stamp");
            stamp(&mut pen, pdf, &resources, annotation, name);
            annotation.rect
        }
        Kind::Other(name) if name == "Caret" => {
            let rect = annotation.rect;
            let middle = Point::new(rect.center().x, rect.y0);
            let low = Point::new(middle.x, rect.y1 - rect.height() * 0.2);
            pen.fill_color(style.color.unwrap_or(Rgb::new(0.0, 0.0, 1.0)));
            pen.move_to(Point::new(rect.x0, rect.y1));
            pen.curve_to(Point::new(middle.x, rect.y1), low, middle);
            pen.curve_to(
                low,
                Point::new(middle.x, rect.y1),
                Point::new(rect.x1, rect.y1),
            );
            pen.paint(true, false);
            rect
        }
        Kind::Other(name) if name == "FileAttachment" => {
            let corner = Point::new(annotation.rect.x0, annotation.rect.y0);
            attachment(&mut pen, corner, style.color);
            annotation.rect
        }
        Kind::Other(_) => return None,
    };
    let mut content = String::from("q\n");
    if multiply || style.opacity < 1.0 {
        let opacity = number(style.opacity.clamp(0.0, 1.0));
        let blend = if multiply { "/BM/Multiply" } else { "" };
        resources.put(
            "ExtGState",
            pdf.parse(&format!(
                "<</G<</Type/ExtGState/CA {opacity}/ca {opacity}{blend}>>>>"
            )),
        );
        content.push_str("/G gs\n");
    }
    content.push_str(&pen.0);
    content.push_str("Q\n");
    Some(Look {
        content,
        resources,
        bounds,
    })
}

/// Sets the colors and line of a shape, and whether it has an outline.
fn begin_shape(pen: &mut Pen, annotation: &Annotation) -> bool {
    let style = &annotation.style;
    if let Some(color) = style.color {
        pen.stroke_color(color);
    }
    if let Some(fill) = style.fill {
        pen.fill_color(fill);
    }
    pen.width(style.line_width);
    if style.dashed {
        pen.dash(style.line_width);
    }
    style.color.is_some() && style.line_width > 0.0
}

/// Draws one quad of a text markup and returns what it takes up.
fn markup(pen: &mut Pen, kind: TextMarkup, quad: Quad) -> Rect {
    let mix = |a: Point, b: Point, share: f32| {
        Point::new(a.x + (b.x - a.x) * share, a.y + (b.y - a.y) * share)
    };
    let height = (quad.ul.x - quad.ll.x).hypot(quad.ul.y - quad.ll.y);
    let line = height / 16.0;
    match kind {
        TextMarkup::Highlight => {
            // Its ends are round, as a marker's.
            let along = Point::new(quad.lr.x - quad.ll.x, quad.lr.y - quad.ll.y);
            let length = along.x.hypot(along.y).max(0.01);
            let bulge = height * 0.236 / length;
            let out =
                |from: Point, by: f32| Point::new(from.x + along.x * by, from.y + along.y * by);
            pen.move_to(quad.ll);
            pen.line_to(quad.lr);
            pen.curve_to(
                out(mix(quad.lr, quad.ur, 0.25), bulge),
                out(mix(quad.lr, quad.ur, 0.75), bulge),
                quad.ur,
            );
            pen.line_to(quad.ul);
            pen.curve_to(
                out(mix(quad.ul, quad.ll, 0.25), -bulge),
                out(mix(quad.ul, quad.ll, 0.75), -bulge),
                quad.ll,
            );
            pen.paint(true, false);
            let bounds = quad.bounds();
            let (x, y) = (
                (along.x * bulge).abs().max(line),
                (along.y * bulge).abs().max(line),
            );
            return Rect::new(bounds.x0 - x, bounds.y0 - y, bounds.x1 + x, bounds.y1 + y);
        }
        TextMarkup::Underline | TextMarkup::StrikeOut => {
            let share = match kind {
                TextMarkup::Underline => 1.0 / 7.0,
                _ => 3.0 / 7.0,
            };
            pen.width(line);
            pen.path(
                &[mix(quad.ll, quad.ul, share), mix(quad.lr, quad.ur, share)],
                false,
            );
            pen.paint(false, true);
        }
        TextMarkup::Squiggly => {
            pen.width(line);
            let length = (quad.lr.x - quad.ll.x).hypot(quad.lr.y - quad.ll.y);
            let step = (height / 7.0).max(0.1);
            let steps = (length / step).ceil().min(10_000.0) as usize;
            let points: Vec<Point> = (0..=steps)
                .map(|index| {
                    let share = (index as f32 * step / length.max(0.01)).min(1.0);
                    let up = if index % 2 == 1 { 1.0 / 7.0 } else { 0.0 };
                    mix(
                        mix(quad.ll, quad.lr, share),
                        mix(quad.ul, quad.ur, share),
                        up,
                    )
                })
                .collect();
            pen.path(&points, false);
            pen.paint(false, true);
        }
    }
    expanded(quad.bounds(), line)
}

/// Draws the end of a line at `tip` and returns points around it.
fn line_end(
    pen: &mut Pen,
    ending: LineEnd,
    tip: Point,
    from: Point,
    width: f32,
    fills: bool,
) -> Vec<Point> {
    let (dx, dy) = (tip.x - from.x, tip.y - from.y);
    let length = dx.hypot(dy);
    let (dx, dy) = match length > 0.0 {
        true => (dx / length, dy / length),
        false => (1.0, 0.0),
    };
    let width = width.max(0.1);
    // Forward along the line and to its right, in line widths.
    let at = |forward: f32, right: f32| {
        let (forward, right) = (forward * width, right * width);
        Point::new(
            tip.x + dx * forward - dy * right,
            tip.y + dy * forward + dx * right,
        )
    };
    let around = |size: f32| {
        vec![
            at(-size, -size),
            at(size, -size),
            at(size, size),
            at(-size, size),
        ]
    };
    let points = match ending {
        LineEnd::None => return Vec::new(),
        LineEnd::OpenArrow | LineEnd::ClosedArrow => {
            vec![at(-8.66, -4.5), tip, at(-8.66, 4.5)]
        }
        LineEnd::Circle => {
            let radius = 3.0 * width;
            pen.ellipse(Rect::new(
                tip.x - radius,
                tip.y - radius,
                tip.x + radius,
                tip.y + radius,
            ));
            pen.paint(fills, true);
            return around(3.5);
        }
        LineEnd::Square => around(3.0),
        LineEnd::Diamond => vec![at(-3.0, 0.0), at(0.0, -3.0), at(3.0, 0.0), at(0.0, 3.0)],
        LineEnd::Butt => vec![at(0.0, -3.0), at(0.0, 3.0)],
        LineEnd::Slash => vec![at(-2.5, 4.33), at(2.5, -4.33)],
    };
    let closed = matches!(
        ending,
        LineEnd::ClosedArrow | LineEnd::Square | LineEnd::Diamond
    );
    pen.path(&points, closed);
    pen.paint(closed && fills, true);
    // Sharp corners stick out further than half a line.
    let mut points = points;
    points.push(at(1.5, 0.0));
    points
}

fn text_runs(annotation: &Annotation) -> Cow<'_, [TextRun]> {
    match annotation.runs.is_empty() {
        true => Cow::Owned(vec![TextRun {
            text: annotation.contents.clone(),
            ..TextRun::default()
        }]),
        false => Cow::Borrowed(&annotation.runs),
    }
}

fn text_setting(style: &Style, wrap: Option<f32>) -> Setting {
    Setting {
        font: style.font,
        own: None,
        size: style.font_size,
        color: style.text_color,
        align: style.align,
        line_height: LINE_HEIGHT,
        wrap,
    }
}

/// How wide and high a text box's text is, in lines no wider than `wrap`.
pub fn text_size(annotation: &Annotation, wrap: Option<f32>) -> (f32, f32) {
    let setting = text_setting(&annotation.style, wrap);
    typeset::measured(&text_runs(annotation), &setting)
}

fn text_box(pen: &mut Pen, pdf: &Pdf, resources: &Object, annotation: &Annotation) {
    let (style, rect) = (&annotation.style, annotation.rect);
    if let Some(color) = style.color {
        pen.fill_color(color);
        pen.rect(rect);
        pen.paint(true, false);
    }
    let border = style.line_width.max(0.0);
    if border > 0.0 {
        pen.stroke_color(style.text_color);
        pen.width(border);
        if style.dashed {
            pen.dash(border);
        }
        pen.rect(expanded(rect, -border / 2.0));
        pen.paint(false, true);
    }
    let inner = expanded(rect, -2.0 * border);
    let width = inner.width().max(1.0);
    let setting = text_setting(style, Some(width));
    let set = typeset::set(pdf, &text_runs(annotation), &setting, width);
    if set.content.is_empty() {
        return;
    }
    pen.rect(expanded(rect, -border));
    pen.put(&[], "W n");
    pen.put(&[1.0, 0.0, 0.0, 1.0, inner.x0, -inner.y0], "cm");
    pen.0.push_str(&set.content);
    resources.put("Font", set.fonts);
}

/// A speech bubble on a square of the note's color.
fn note(pen: &mut Pen, corner: Point, color: Option<Rgb>) {
    let at = |x: f32, y: f32| Point::new(corner.x + x, corner.y + y);
    icon_square(pen, corner, color);
    pen.path(
        &[
            at(4.0, 4.0),
            at(12.0, 4.0),
            at(12.0, 12.0),
            at(10.0, 10.0),
            at(4.0, 10.0),
        ],
        true,
    );
    pen.paint(true, false);
}

/// A pushpin-like clip on a square of the attachment's color.
fn attachment(pen: &mut Pen, corner: Point, color: Option<Rgb>) {
    let at = |x: f32, y: f32| Point::new(corner.x + x, corner.y + y);
    icon_square(pen, corner, color);
    pen.path(
        &[
            at(10.5, 5.0),
            at(10.5, 11.0),
            at(9.0, 12.5),
            at(7.0, 12.5),
            at(5.5, 11.0),
            at(5.5, 4.5),
            at(6.5, 3.5),
            at(7.5, 3.5),
            at(8.5, 4.5),
            at(8.5, 10.0),
        ],
        false,
    );
    pen.paint(false, true);
}

fn icon_square(pen: &mut Pen, corner: Point, color: Option<Rgb>) {
    pen.fill_color(color.unwrap_or(Rgb::new(1.0, 1.0, 0.0)));
    pen.stroke_color(Rgb::BLACK);
    pen.width(1.0);
    pen.rect(Rect::new(
        corner.x + 0.5,
        corner.y + 0.5,
        corner.x + NOTE_ICON - 0.5,
        corner.y + NOTE_ICON - 0.5,
    ));
    pen.paint(true, true);
    pen.fill_color(Rgb::BLACK);
}

/// A rubber stamp with a name in capitals, for one without a drawing.
fn stamp(pen: &mut Pen, pdf: &Pdf, resources: &Object, annotation: &Annotation, name: &str) {
    let rect = annotation.rect;
    let color = annotation.style.color.unwrap_or(Rgb::new(0.8, 0.1, 0.1));
    let border = (rect.height() / 20.0).clamp(0.5, 4.0);
    pen.stroke_color(color);
    pen.width(border);
    pen.rect(expanded(rect, -border));
    pen.paint(false, true);
    let runs = [TextRun {
        text: name.to_uppercase(),
        bold: true,
        ..TextRun::default()
    }];
    let mut setting = Setting {
        font: Font::Times,
        own: None,
        size: 10.0,
        color,
        align: Align::Center,
        line_height: LINE_HEIGHT,
        wrap: None,
    };
    let width = typeset::set(pdf, &runs, &setting, rect.width()).width / 10.0;
    let room = rect.width() - 6.0 * border;
    setting.size = (rect.height() * 0.7).min(room / width.max(0.1)).max(1.0);
    let set = typeset::set(pdf, &runs, &setting, rect.width());
    // Capitals are 0.66 sizes high.
    let baseline = rect.center().y + setting.size * 0.33;
    let top = baseline - typeset::BASELINE * setting.size;
    pen.put(&[1.0, 0.0, 0.0, 1.0, rect.x0, -top], "cm");
    pen.0.push_str(&set.content);
    resources.put("Font", set.fonts);
}

/// A redaction mark's look: a see-through dark box with no outline, which
/// prev outlines itself as it does a selection, so the outline keeps its
/// width at every zoom.
fn redaction(pdf: &Pdf, rect: Rect) -> Look {
    let mut pen = Pen(String::from("/Shade gs 0 g\n"));
    pen.rect(rect);
    pen.paint(true, false);
    Look {
        content: pen.0,
        resources: pdf.parse(&format!(
            "<</ExtGState<</Shade<</ca {REDACTION_SHADE}>>>>>>"
        )),
        bounds: rect,
    }
}

/// The drawing of a stamp that prev makes, on `rect`.
pub(crate) fn stamp_look(pdf: &Pdf, rect: Rect, content: &StampContent) -> Look {
    let rect = Rect::new(
        rect.x0,
        rect.y0,
        rect.x0 + rect.width().max(1.0),
        rect.y0 + rect.height().max(1.0),
    );
    let resources = pdf.dict();
    let mut pen = Pen(String::from("q\n"));
    match content {
        StampContent::Image {
            image,
            round,
            border,
        } => {
            let images = pdf.dict();
            images.put("Im", add_image(pdf, image));
            resources.put("XObject", images);
            if *round {
                pen.ellipse(rect);
                pen.put(&[], "W n");
            }
            pen.put(
                &[rect.width(), 0.0, 0.0, rect.height(), rect.x0, -rect.y1],
                "cm",
            );
            pen.put(&[], "/Im Do Q q");
            if let Some((color, line_width)) = border {
                pen.stroke_color(*color);
                pen.width(*line_width);
                let line = expanded(rect, -line_width / 2.0);
                match round {
                    true => pen.ellipse(line),
                    false => pen.rect(line),
                }
                pen.paint(false, true);
            }
        }
        StampContent::Mask {
            hole,
            round,
            opacity,
        } => {
            resources.put(
                "ExtGState",
                pdf.parse(&format!("<</Mask<</ca {}>>>>", number(*opacity))),
            );
            pen.put(&[], "/Mask gs 0 g");
            pen.rect(rect);
            match round {
                true => pen.ellipse(*hole),
                false => pen.rect(*hole),
            }
            pen.put(&[], "f*");
        }
    }
    pen.put(&[], "Q");
    Look {
        content: pen.0,
        resources,
        bounds: rect,
    }
}

/// Adds an image to the file, with what is see-through in it as its mask.
pub(crate) fn add_image(pdf: &Pdf, bitmap: &Bitmap) -> Object {
    let (pixels, _) = bitmap.pixels.as_chunks::<4>();
    let size = format!("/Width {}/Height {}", bitmap.width, bitmap.height);
    let add = |space: &str, samples: &[u8]| {
        let dict = pdf.parse(&format!(
            "<</Type/XObject/Subtype/Image{size}/ColorSpace/{space}/BitsPerComponent 8\
/Filter/FlateDecode>>"
        ));
        let image = pdf.add(&dict);
        image.set_raw_stream(packed(samples));
        image
    };
    let colors: Vec<u8> = pixels
        .iter()
        .flat_map(|[red, green, blue, _]| [*red, *green, *blue])
        .collect();
    let image = add("DeviceRGB", &colors);
    if pixels.iter().any(|pixel| pixel[3] != 0xff) {
        let alpha: Vec<u8> = pixels.iter().map(|pixel| pixel[3]).collect();
        image.put("SMask", add("DeviceGray", &alpha));
    }
    image
}

/// Gives an annotation the drawing `look`, in place of the one it had, and
/// the rect it takes up.
pub(crate) fn put_look(annot: &Object, space: PageSpace, look: Look) {
    let pdf = annot.pdf();
    let bounds = look.bounds;
    let form = pdf.parse("<</Type/XObject/Subtype/Form>>");
    form.put(
        "BBox",
        pdf.numbers(&[bounds.x0, -bounds.y1, bounds.x1, -bounds.y0]),
    );
    // Upright on the page as it is shown.
    let matrix = match space.turns() {
        0 => None,
        1 => Some([0.0, 1.0, -1.0, 0.0]),
        2 => Some([-1.0, 0.0, 0.0, -1.0]),
        _ => Some([0.0, -1.0, 1.0, 0.0]),
    };
    if let Some([a, b, c, d]) = matrix {
        form.put("Matrix", pdf.numbers(&[a, b, c, d, 0.0, 0.0]));
    }
    form.put("Resources", look.resources);
    put_form(annot, None, &form, look.content);
    put_rect(annot, space, bounds);
}

/// Sets the normal appearance, or the one for `state`. A drawing made here
/// before makes room for the new one.
pub(crate) fn put_form(annot: &Object, state: Option<&str>, form: &Object, content: String) {
    let pdf = annot.pdf();
    let old = annot.get("AP").and_then(|looks| looks.get("N"));
    let old = match state {
        Some(state) => old.and_then(|states| states.get(state)),
        None => old,
    };
    let new = match old.filter(|old| pdf.is_own(old)) {
        Some(old) => {
            pdf.replace(&old, form, content.into_bytes());
            return;
        }
        None => pdf.add_stream(content.into_bytes(), Some(form)),
    };
    pdf.keep_own(&new);
    // A new dictionary, as others may share the old one.
    let looks = pdf.dict();
    match state {
        Some(state) => {
            let states = pdf.dict();
            if let Some(old) = annot.get("AP").and_then(|looks| looks.get("N")) {
                for (name, look) in old.entries() {
                    states.put(name, look);
                }
            }
            states.put(state, new);
            looks.put("N", states);
        }
        None => looks.put("N", new),
    }
    annot.put("AP", looks);
}

pub(crate) fn put_rect(annot: &Object, space: PageSpace, rect: Rect) {
    let rect = space.rect_to_page(rect).map(|value| value as f32);
    annot.put("Rect", annot.pdf().numbers(&rect));
}
