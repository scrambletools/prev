//! Reads and writes the annotations of a page.

use crate::annotation::{
    Align, Annotation, Font, InkEntry, InkState, Kind, LineEnd, Removed, Rgb, StampContent, Style,
    TextMarkup,
};
use crate::appearance::{self, dash, expanded, put_look, put_rect};
use crate::engine::{Error, Result};
use crate::geometry::{Point, Quad, Rect};
use crate::ink::Eraser;
use crate::object::{Object, PageSpace, Pdf};
use crate::rich;
use crate::typeset::number;

/// How the operators of a `/DA` set text.
pub(crate) struct TextStyle {
    pub font: String,
    pub size: f32,
    pub color: Option<Rgb>,
}

pub(crate) fn text_style(source: &str) -> TextStyle {
    let mut style = TextStyle {
        font: String::new(),
        size: 0.0,
        color: None,
    };
    let mut operands: Vec<&str> = Vec::new();
    for word in source.split_ascii_whitespace() {
        let numbers: Vec<f32> = operands
            .iter()
            .filter_map(|operand| operand.parse().ok())
            .collect();
        match (word, &numbers[..]) {
            ("Tf", [.., size]) => {
                style.size = size.abs();
                let name = operands
                    .iter()
                    .rev()
                    .find_map(|operand| operand.strip_prefix('/'));
                style.font = name.unwrap_or_default().to_owned();
            }
            ("g", [.., gray]) => style.color = Some(Rgb::new(*gray, *gray, *gray)),
            ("rg", [.., red, green, blue]) => {
                style.color = Some(Rgb::new(*red, *green, *blue));
            }
            ("k", [.., cyan, magenta, yellow, key]) => {
                style.color = Some(from_cmyk([*cyan, *magenta, *yellow, *key]));
            }
            _ => {
                operands.push(word);
                continue;
            }
        }
        operands.clear();
    }
    style
}

fn from_cmyk([cyan, magenta, yellow, key]: [f32; 4]) -> Rgb {
    Rgb::new(
        (1.0 - cyan) * (1.0 - key),
        (1.0 - magenta) * (1.0 - key),
        (1.0 - yellow) * (1.0 - key),
    )
}

/// The color an array of one, three or four numbers is.
pub(crate) fn color(value: Option<Object>) -> Option<Rgb> {
    let numbers: Vec<f32> = value?
        .all_numbers()
        .iter()
        .map(|number| *number as f32)
        .collect();
    match numbers[..] {
        [gray] => Some(Rgb::new(gray, gray, gray)),
        [red, green, blue] => Some(Rgb::new(red, green, blue)),
        [cyan, magenta, yellow, key] => Some(from_cmyk([cyan, magenta, yellow, key])),
        _ => None,
    }
}

const LINE_ENDS: [(LineEnd, &str); 8] = [
    (LineEnd::None, "None"),
    (LineEnd::OpenArrow, "OpenArrow"),
    (LineEnd::ClosedArrow, "ClosedArrow"),
    (LineEnd::Circle, "Circle"),
    (LineEnd::Square, "Square"),
    (LineEnd::Diamond, "Diamond"),
    (LineEnd::Butt, "Butt"),
    (LineEnd::Slash, "Slash"),
];

fn line_end(annot: &Object, index: usize) -> LineEnd {
    let name = annot
        .get("LE")
        .and_then(|ends| ends.at(index)?.name())
        .unwrap_or_default();
    LINE_ENDS
        .iter()
        .find(|(_, known)| known.as_bytes() == name)
        .map_or(LineEnd::None, |(end, _)| *end)
}

fn string_entry(object: &Object, key: &str) -> Option<String> {
    object
        .get(key)
        .and_then(|value| value.text())
        .filter(|value| !value.is_empty())
}

/// The id prev uses: `/NM` when present, otherwise the object number.
fn annotation_id(annot: &Object) -> String {
    string_entry(annot, "NM").unwrap_or_else(|| format!("object-{}", annot.number().unwrap_or(0)))
}

pub(crate) fn subtype(annot: &Object) -> String {
    annot
        .get("Subtype")
        .and_then(|name| name.name())
        .map(|name| String::from_utf8_lossy(&name).into_owned())
        .unwrap_or_default()
}

/// The page's annotations as their objects, each of its own.
pub(crate) fn annots(page: &Object) -> Vec<Object> {
    let Some(array) = page.get("Annots") else {
        return Vec::new();
    };
    array.items().into_iter().filter(Object::is_dict).collect()
}

/// Gives annotations written out in the page's list objects of their own,
/// so they have numbers.
pub(crate) fn number_annots(page: &Object) {
    let Some(array) = page.get("Annots") else {
        return;
    };
    for (index, annot) in array.items().into_iter().enumerate() {
        if annot.number().is_none() && annot.is_dict() {
            let own = page.pdf().add(&annot);
            array.remove(index);
            array.insert(index, own);
        }
    }
}

/// Those prev shows as annotations.
fn shown(page: &Object) -> Vec<Object> {
    let mut annots = annots(page);
    annots.retain(|annot| !matches!(subtype(annot).as_str(), "" | "Popup" | "Widget" | "Link"));
    annots
}

pub(crate) fn read_annotations(page: &Object) -> Vec<Annotation> {
    let space = PageSpace::of(page);
    shown(page)
        .iter()
        .map(|annot| read_annotation(annot, space))
        .collect()
}

pub(crate) fn border_width(annot: &Object) -> f32 {
    let style = annot.get("BS").and_then(|style| style.get("W"));
    let border = || annot.get("Border")?.at(2);
    style
        .or_else(border)
        .and_then(|width| width.real())
        .map_or(1.0, |width| width.max(0.0) as f32)
}

pub(crate) fn is_dashed(annot: &Object) -> bool {
    match annot.get("BS") {
        Some(style) => style.get("S").and_then(|kind| kind.name()) == Some(b"D".to_vec()),
        None => annot
            .get("Border")
            .and_then(|border| border.at(3))
            .is_some_and(|dashes| dashes.len() > 0),
    }
}

pub(crate) fn read_annotation(annot: &Object, space: PageSpace) -> Annotation {
    let points = |list: Option<Object>| -> Vec<Point> {
        let numbers = list.map(|list| list.all_numbers()).unwrap_or_default();
        let (pairs, _) = numbers.as_chunks::<2>();
        pairs.iter().map(|[x, y]| space.to_prev(*x, *y)).collect()
    };
    let markup = |style| {
        let corners = points(annot.get("QuadPoints"));
        let (quads, _) = corners.as_chunks::<4>();
        Kind::Markup {
            style,
            quads: quads
                .iter()
                .map(|[ul, ur, ll, lr]| Quad {
                    ul: *ul,
                    ur: *ur,
                    ll: *ll,
                    lr: *lr,
                })
                .collect(),
        }
    };
    let kind = match subtype(annot).as_str() {
        "Highlight" => markup(TextMarkup::Highlight),
        "Underline" => markup(TextMarkup::Underline),
        "StrikeOut" => markup(TextMarkup::StrikeOut),
        "Squiggly" => markup(TextMarkup::Squiggly),
        "Ink" => {
            let strokes = annot.get("InkList").map(|list| list.items());
            Kind::Ink(
                strokes
                    .unwrap_or_default()
                    .into_iter()
                    .map(|stroke| points(Some(stroke)))
                    .collect(),
            )
        }
        "Square" => Kind::Square,
        "Circle" => Kind::Circle,
        "Line" => {
            let ends = points(annot.get("L"));
            Kind::Line {
                start: ends.first().copied().unwrap_or_default(),
                end: ends.get(1).copied().unwrap_or_default(),
                endings: (line_end(annot, 0), line_end(annot, 1)),
            }
        }
        "Polygon" => Kind::Polygon(points(annot.get("Vertices"))),
        "PolyLine" => Kind::PolyLine(points(annot.get("Vertices"))),
        "FreeText" => Kind::FreeText,
        "Text" => Kind::Note,
        "Stamp" => Kind::Stamp,
        "Redact" => Kind::Redact,
        other => Kind::Other(other.to_owned()),
    };
    let mut rect = annot
        .get("Rect")
        .and_then(|rect| rect.numbers())
        .map(|[x0, y0, x1, y1]| {
            let mut own = [x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1)];
            // The shape itself may be smaller than the room its line takes.
            if matches!(kind, Kind::Square | Kind::Circle)
                && let Some([left, top, right, bottom]) =
                    annot.get("RD").and_then(|insets| insets.numbers())
                && left + right < own[2] - own[0]
                && top + bottom < own[3] - own[1]
            {
                own = [own[0] + left, own[1] + bottom, own[2] - right, own[3] - top];
            }
            space.rect_to_prev(own)
        })
        .unwrap_or_default();
    if rect.width() <= 0.0 && rect.height() <= 0.0 {
        let (all, extra): (Vec<Point>, f32) = match &kind {
            Kind::Line { start, end, .. } => (vec![*start, *end], 1.0),
            Kind::Polygon(points) | Kind::PolyLine(points) => (points.clone(), 1.0),
            _ => (Vec::new(), 0.0),
        };
        let bounds = all
            .iter()
            .map(|point| Rect::new(point.x, point.y, point.x, point.y))
            .reduce(|all, one| all.union(&one));
        rect = bounds.map_or(rect, |bounds| expanded(bounds, extra));
    }
    let opacity = annot.get("CA").and_then(|opacity| opacity.real());
    let mut style = Style {
        color: color(annot.get("C")),
        fill: color(annot.get("IC")),
        line_width: border_width(annot),
        dashed: is_dashed(annot),
        opacity: opacity.unwrap_or(1.0) as f32,
        ..Style::default()
    };
    if kind == Kind::FreeText {
        if let Some(source) = string_entry(annot, "DA") {
            let text = text_style(&source);
            style.font = Font::from_resource_name(&text.font);
            style.font_size = if text.size > 0.0 { text.size } else { 12.0 };
            style.text_color = text.color.unwrap_or(Rgb::BLACK);
        }
        style.align = match annot.get("Q").and_then(|align| align.int()) {
            Some(1) => Align::Center,
            Some(2) => Align::Right,
            _ => Align::Left,
        };
    }
    // Rich text only counts when it styles some of the text; its text
    // then stands, as the one Acrobat shows.
    let runs = match kind {
        Kind::FreeText => annot
            .get("RC")
            .and_then(|value| value.text())
            .and_then(|source| rich::from_xhtml(&source))
            .filter(|runs| rich::is_styled(runs))
            .unwrap_or_default(),
        _ => Vec::new(),
    };
    let contents = match runs.is_empty() {
        // Lines end in a carriage return in many files.
        true => string_entry(annot, "Contents")
            .unwrap_or_default()
            .replace("\r\n", "\n")
            .replace('\r', "\n"),
        false => rich::plain(&runs),
    };
    Annotation {
        id: annotation_id(annot),
        kind,
        rect,
        style,
        contents,
        runs,
        subject: string_entry(annot, "Subj"),
        author: string_entry(annot, "T").filter(|author| !author.trim().is_empty()),
    }
}

/// The drawing of an annotation whose file has none.
pub(crate) fn missing_look(annot: &Object, space: PageSpace) -> Option<appearance::Look> {
    let mut annotation = read_annotation(annot, space);
    if annotation.kind == Kind::Stamp {
        annotation.subject = annot.get("Name").and_then(|name| name.text());
    }
    if annotation.rect.width() <= 0.0 || annotation.rect.height() <= 0.0 {
        return None;
    }
    let mut look = appearance::look(annot.pdf(), &annotation)?;
    // Only what the annotation says it takes up, and that is where it goes.
    if matches!(annotation.kind, Kind::Note) {
        look.bounds = Rect::new(
            annotation.rect.x0,
            annotation.rect.y0,
            annotation.rect.x0 + 16.0,
            annotation.rect.y0 + 16.0,
        );
    }
    Some(look)
}

pub(crate) fn find(page: &Object, id: &str) -> Result<Object> {
    shown(page)
        .into_iter()
        .find(|annot| annotation_id(annot) == id)
        .ok_or_else(|| Error::Engine(format!("no annotation {id}")))
}

/// Adds an object to the page's annotations.
fn push(page: &Object, annot: Object) {
    match page.get("Annots").filter(Object::is_array) {
        Some(annots) => annots.push(annot),
        None => {
            let annots = page.pdf().array();
            annots.push(annot);
            page.put("Annots", annots);
        }
    }
}

pub(crate) fn add_annotation(
    page: &Object,
    annotation: &Annotation,
    content: Option<&StampContent>,
) -> Result<()> {
    let pdf = page.pdf();
    let subtype = match &annotation.kind {
        Kind::Markup { style, .. } => match style {
            TextMarkup::Highlight => "Highlight",
            TextMarkup::Underline => "Underline",
            TextMarkup::StrikeOut => "StrikeOut",
            TextMarkup::Squiggly => "Squiggly",
        },
        Kind::Ink(_) => "Ink",
        Kind::Square => "Square",
        Kind::Circle => "Circle",
        Kind::Line { .. } => "Line",
        Kind::Polygon(_) => "Polygon",
        Kind::PolyLine(_) => "PolyLine",
        Kind::FreeText => "FreeText",
        Kind::Note => "Text",
        Kind::Stamp => "Stamp",
        Kind::Redact => "Redact",
        Kind::Other(name) => {
            return Err(Error::Engine(format!("cannot create {name} annotations")));
        }
    };
    // 4 is to be printed; 24 keeps a note's icon upright and its size.
    let flags = if annotation.kind == Kind::Note { 28 } else { 4 };
    let annot = pdf.add(&pdf.parse(&format!("<</Type/Annot/Subtype/{subtype}/F {flags}>>")));
    if page.number().is_some() {
        annot.put("P", page.clone());
    }
    annot.put("NM", pdf.text(&annotation.id));
    match annotation.kind {
        Kind::Note => annot.put("Name", pdf.name("Comment")),
        Kind::Stamp => annot.put("Name", pdf.name("Draft")),
        _ => {}
    }
    write(&annot, PageSpace::of(page), annotation, content);
    push(page, annot);
    Ok(())
}

pub(crate) fn update_annotation(
    page: &Object,
    annotation: &Annotation,
    content: Option<&StampContent>,
) -> Result<()> {
    let annot = find(page, &annotation.id)?;
    write(&annot, PageSpace::of(page), annotation, content);
    Ok(())
}

fn put_or_delete(annot: &Object, key: &str, value: Option<Object>) {
    match value {
        Some(value) => annot.put(key, value),
        None => annot.delete(key),
    }
}

/// Makes `annot` what `annotation` describes, and look like it.
fn write(
    annot: &Object,
    space: PageSpace,
    annotation: &Annotation,
    content: Option<&StampContent>,
) {
    let mut annotation = annotation.clone();
    if annotation.kind == Kind::FreeText && annotation.style.color.is_none() {
        // Text boxes have a border only when given a color.
        annotation.style.line_width = 0.0;
    }
    let annotation = &annotation;
    let pdf = annot.pdf();
    annot.put("Contents", pdf.text(&annotation.contents));
    let subject = annotation.subject.as_ref();
    put_or_delete(annot, "Subj", subject.map(|subject| pdf.text(subject)));
    if let Some(author) = &annotation.author {
        annot.put("T", pdf.text(author));
    }
    match &annotation.kind {
        Kind::Stamp => {
            // It keeps its own drawing, which fits itself to the rect.
            match content {
                Some(content) => {
                    let look = appearance::stamp_look(pdf, annotation.rect, content);
                    put_look(annot, space, look);
                }
                None => put_rect(annot, space, annotation.rect),
            }
            if annot.get("AP").is_none()
                && let Some(look) = missing_look(annot, space)
            {
                put_look(annot, space, look);
            }
            return;
        }
        Kind::Other(_) => {
            put_rect(annot, space, annotation.rect);
            return;
        }
        _ => {}
    }
    write_geometry(annot, space, annotation);
    write_style(annot, annotation);
    if let Some(look) = appearance::look(pdf, annotation) {
        if matches!(annotation.kind, Kind::Square | Kind::Circle) {
            let room = annotation.rect.x0 - look.bounds.x0;
            annot.put("RD", pdf.numbers(&[room; 4]));
        }
        put_look(annot, space, look);
    }
}

fn write_geometry(annot: &Object, space: PageSpace, annotation: &Annotation) {
    let pdf = annot.pdf();
    let points = |points: &[Point]| {
        let numbers: Vec<f32> = points
            .iter()
            .flat_map(|point| {
                let (x, y) = space.to_page(*point);
                [x as f32, y as f32]
            })
            .collect();
        pdf.numbers(&numbers)
    };
    match &annotation.kind {
        Kind::Markup { quads, .. } => {
            let corners: Vec<Point> = quads
                .iter()
                .flat_map(|quad| [quad.ul, quad.ur, quad.ll, quad.lr])
                .collect();
            annot.put("QuadPoints", points(&corners));
        }
        Kind::Ink(strokes) => {
            let list = pdf.array();
            for stroke in strokes {
                list.push(points(stroke));
            }
            annot.put("InkList", list);
        }
        Kind::Line { start, end, .. } => annot.put("L", points(&[*start, *end])),
        Kind::Polygon(vertices) | Kind::PolyLine(vertices) => {
            annot.put("Vertices", points(vertices));
        }
        _ => {}
    }
}

fn write_style(annot: &Object, annotation: &Annotation) {
    let pdf = annot.pdf();
    let style = &annotation.style;
    let numbers = |color: Rgb| pdf.numbers(&[color.red, color.green, color.blue]);
    put_or_delete(annot, "C", style.color.map(numbers));
    if matches!(
        annotation.kind,
        Kind::Square | Kind::Circle | Kind::Polygon(_) | Kind::Line { .. }
    ) {
        put_or_delete(annot, "IC", style.fill.map(numbers));
    }
    let bordered = !matches!(
        annotation.kind,
        Kind::Markup { .. } | Kind::Note | Kind::Redact
    );
    if bordered {
        let border = pdf.parse("<</Type/Border>>");
        border.put("W", pdf.real(style.line_width));
        if style.dashed {
            let dash = dash(style.line_width);
            border.put("S", pdf.name("D"));
            border.put("D", pdf.numbers(&[dash, dash]));
        } else {
            border.put("S", pdf.name("S"));
        }
        annot.put("BS", border);
        annot.delete("Border");
    }
    let see_through = style.opacity < 1.0;
    put_or_delete(annot, "CA", see_through.then(|| pdf.real(style.opacity)));
    if let Kind::Line { endings, .. } = annotation.kind {
        let ends = pdf.array();
        for end in [endings.0, endings.1] {
            let name = LINE_ENDS.iter().find(|(known, _)| *known == end);
            ends.push(pdf.name(name.map_or("None", |(_, name)| name)));
        }
        annot.put("LE", ends);
    }
    if annotation.kind == Kind::FreeText {
        let text = style.text_color;
        annot.put(
            "DA",
            pdf.text(&format!(
                "/{} {} Tf {} {} {} rg",
                style.font.resource_name(),
                number(style.font_size),
                number(text.red),
                number(text.green),
                number(text.blue)
            )),
        );
        annot.put(
            "Q",
            pdf.int(match style.align {
                Align::Left => 0,
                Align::Center => 1,
                Align::Right => 2,
            }),
        );
        // The runs as /RC and the style they build on as /DS. Without
        // runs, those left behind would show an old text.
        let styled = rich::is_styled(&annotation.runs);
        let source = |source: String| styled.then(|| pdf.text(&source));
        put_or_delete(annot, "RC", source(rich::to_xhtml(&annotation.runs)));
        put_or_delete(annot, "DS", source(rich::default_style(style)));
        // Others' insets for a callout or border would no longer fit.
        annot.delete("RD");
    }
}

pub(crate) fn remove_annotation(page: &Object, id: &str) -> Result<Removed> {
    number_annots(page);
    let annot = find(page, id)?;
    let object = annot
        .number()
        .ok_or_else(|| Error::Engine("annotation without a number".into()))?;
    let popup = annot.get("Popup").and_then(|popup| popup.number());
    if let Some(list) = page.get("Annots") {
        // Its popup goes with it.
        for (index, other) in list.items().iter().enumerate().rev() {
            if other.number() == Some(object) || popup.is_some() && other.number() == popup {
                list.remove(index);
            }
        }
    }
    Ok(Removed { object })
}

pub(crate) fn restore_annotation(pdf: &Pdf, page: &Object, removed: &Removed) {
    let annot = pdf.object(removed.object);
    push(page, annot.clone());
    if let Some(popup) = annot.get("Popup").filter(|popup| popup.number().is_some()) {
        push(page, popup);
    }
}

/// The flags of an annotation that is not to be seen on screen.
const UNSEEN: i32 = 2 | 32;

/// The drawings an eraser takes from: what a pen drew, not a signature
/// kept as such by another program.
fn is_drawing(annot: &Object) -> bool {
    let flags = annot.get("F").and_then(|flags| flags.int()).unwrap_or(0);
    let signature = string_entry(annot, "Subj")
        .is_some_and(|subject| subject.eq_ignore_ascii_case("signature"));
    subtype(annot) == "Ink" && flags & UNSEEN == 0 && !signature
}

pub(crate) fn erase_ink(page: &Object, eraser: &Eraser) -> InkState {
    let space = PageSpace::of(page);
    let erased = |annot: &Object| {
        if !is_drawing(annot) {
            return None;
        }
        let mut drawing = read_annotation(annot, space);
        let Kind::Ink(strokes) = &drawing.kind else {
            return None;
        };
        let left = eraser.apply(strokes, drawing.style.line_width)?;
        drawing.kind = Kind::Ink(left);
        Some(drawing)
    };
    if !annots(page).iter().any(|annot| erased(annot).is_some()) {
        return InkState::default();
    }
    number_annots(page);
    let list: Vec<(Object, Annotation)> = annots(page)
        .into_iter()
        .filter_map(|annot| erased(&annot).map(|drawing| (annot, drawing)))
        .collect();
    let gone = |drawing: &Annotation| drawing.kind == Kind::Ink(Vec::new());
    // The note on a drawing goes with it.
    let notes = list
        .iter()
        .filter(|(_, drawing)| gone(drawing))
        .filter_map(|(annot, _)| annot.get("Popup")?.number());
    let drawings = list.iter().filter_map(|(annot, _)| annot.number());
    let before = ink_state(page, drawings.chain(notes));
    for (annot, drawing) in list {
        if gone(&drawing) {
            let note = annot.get("Popup").and_then(|note| note.number());
            for number in [annot.number(), note].into_iter().flatten() {
                unlist(page, number);
            }
            continue;
        }
        write_geometry(&annot, space, &drawing);
        // The drawing it had stays as it is, for putting it back.
        annot.delete("AP");
        if let Some(look) = appearance::look(page.pdf(), &drawing) {
            put_look(&annot, space, look);
        }
    }
    before
}

pub(crate) fn put_ink(page: &Object, state: &InkState) -> InkState {
    let pdf = page.pdf();
    let now = ink_state(page, state.drawings.iter().map(|entry| entry.object));
    for entry in &state.drawings {
        unlist(page, entry.object);
        let annot = pdf.object(entry.object);
        for (key, _) in annot.entries() {
            annot.delete(key);
        }
        for (key, value) in pdf.parse(&entry.source).entries() {
            annot.put(key, value);
        }
    }
    // From the front, so each comes to be where it was.
    let mut listed: Vec<_> = state
        .drawings
        .iter()
        .filter_map(|entry| Some((entry.place?, entry.object)))
        .collect();
    listed.sort_unstable();
    for (place, object) in listed {
        if let Some(list) = page.get("Annots") {
            list.insert(place, pdf.object(object));
        }
    }
    now
}

fn ink_state(page: &Object, objects: impl Iterator<Item = i32>) -> InkState {
    let list = page.get("Annots").map(|list| list.items());
    let list = list.unwrap_or_default();
    let place = |object| list.iter().position(|annot| annot.number() == Some(object));
    InkState {
        drawings: objects
            .map(|object| InkEntry {
                object,
                source: page.pdf().object(object).copy().source(),
                place: place(object),
            })
            .collect(),
    }
}

/// Takes an annotation off the page's list.
fn unlist(page: &Object, object: i32) {
    if let Some(list) = page.get("Annots") {
        for (index, annot) in list.items().iter().enumerate().rev() {
            if annot.number() == Some(object) {
                list.remove(index);
            }
        }
    }
}
