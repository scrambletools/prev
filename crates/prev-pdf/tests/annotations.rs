//! Annotations and form fields written through the engine read back the
//! same, and render in Poppler, so other viewers see them.

mod common;

use std::path::Path;
use std::sync::Arc;

use prev_pdf::annotation::{
    Annotation, Field, FieldKind, Kind, LineEnd, Rgb, StampContent, TextMarkup, TextRun, new_id,
};
use prev_pdf::engine::{Bitmap, Document, Engine};
use prev_pdf::geometry::{PixelRect, Point, Quad, Rect};
use prev_pdf::ink::{Erase, Eraser, Move};
use prev_pdf::pdfium_engine::PdfiumEngine;

fn open(bytes: &[u8]) -> (tempfile::TempDir, Box<dyn Document>) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("fixture.pdf");
    std::fs::write(&path, bytes).unwrap();
    let document = PdfiumEngine.open(&path).unwrap();
    (dir, document)
}

fn reopen(document: &mut Box<dyn Document>) -> (tempfile::TempDir, Box<dyn Document>, Vec<u8>) {
    let bytes = document.save().unwrap();
    let (dir, reopened) = open(&bytes);
    (dir, reopened, bytes)
}

const RED: Rgb = Rgb::new(1.0, 0.0, 0.0);
const BLUE: Rgb = Rgb::new(0.0, 0.0, 1.0);

fn every_kind() -> Vec<Annotation> {
    let line = Quad::from(Rect::new(72.0, 72.0, 300.0, 97.0));
    let mut annotations = vec![
        Annotation::new(
            new_id(),
            Kind::Markup {
                style: TextMarkup::Highlight,
                quads: vec![line],
            },
            line.bounds(),
        ),
        Annotation::new(
            new_id(),
            Kind::Markup {
                style: TextMarkup::StrikeOut,
                quads: vec![line],
            },
            line.bounds(),
        ),
        Annotation::new(
            new_id(),
            Kind::Ink(vec![vec![
                Point::new(80.0, 300.0),
                Point::new(120.0, 340.0),
                Point::new(160.0, 300.0),
            ]]),
            Rect::new(80.0, 300.0, 160.0, 340.0),
        ),
        Annotation::new(
            new_id(),
            Kind::Square,
            Rect::new(400.0, 100.0, 500.0, 160.0),
        ),
        Annotation::new(
            new_id(),
            Kind::Circle,
            Rect::new(400.0, 200.0, 500.0, 260.0),
        ),
        Annotation::new(
            new_id(),
            Kind::Line {
                start: Point::new(400.0, 300.0),
                end: Point::new(500.0, 340.0),
                endings: (LineEnd::None, LineEnd::ClosedArrow),
            },
            Rect::new(400.0, 300.0, 500.0, 340.0),
        ),
        Annotation::new(
            new_id(),
            Kind::Polygon(vec![
                Point::new(420.0, 600.0),
                Point::new(480.0, 600.0),
                Point::new(450.0, 650.0),
            ]),
            Rect::new(420.0, 600.0, 480.0, 650.0),
        ),
        Annotation::new(
            new_id(),
            Kind::FreeText,
            Rect::new(72.0, 700.0, 300.0, 740.0),
        ),
        Annotation::new(new_id(), Kind::Note, Rect::new(560.0, 72.0, 580.0, 92.0)),
    ];
    for annotation in &mut annotations {
        annotation.contents = format!("{:?}", std::mem::discriminant(&annotation.kind));
        annotation.subject = Some("Test".into());
    }
    annotations[3].style.fill = Some(BLUE);
    annotations[3].style.dashed = true;
    annotations[7].contents = "Hello from prev".into();
    annotations[7].style.font_size = 18.0;
    annotations[7].style.text_color = BLUE;
    annotations
}

#[test]
fn every_kind_round_trips() {
    let (_dir, mut document) = open(&common::form_fixture());
    let written = every_kind();
    for annotation in &written {
        document.add_annotation(0, annotation, None).unwrap();
    }
    let (_dir, reopened, _) = reopen(&mut document);
    let read = reopened.annotations(0).unwrap();
    assert_eq!(read.len(), written.len());
    for expected in &written {
        let found = read
            .iter()
            .find(|annotation| annotation.id == expected.id)
            .unwrap_or_else(|| panic!("{:?} missing", expected.kind));
        assert_eq!(
            std::mem::discriminant(&found.kind),
            std::mem::discriminant(&expected.kind)
        );
        assert_eq!(found.contents, expected.contents);
        assert_eq!(found.subject.as_deref(), Some("Test"));
        if !matches!(expected.kind, Kind::Markup { .. } | Kind::Note) {
            assert_eq!(found.style.color, Some(Rgb::new(0.9, 0.1, 0.1)));
        }
    }
    let square = read.iter().find(|a| a.kind == Kind::Square).unwrap();
    assert_eq!(square.style.fill, Some(BLUE));
    assert!(square.style.dashed);
    let text = read.iter().find(|a| a.kind == Kind::FreeText).unwrap();
    assert_eq!(text.style.font_size, 18.0);
    assert_eq!(text.style.text_color, BLUE);
    let line = read
        .iter()
        .find(|a| matches!(a.kind, Kind::Line { .. }))
        .unwrap();
    let Kind::Line { endings, .. } = line.kind else {
        unreachable!()
    };
    assert_eq!(endings.1, LineEnd::ClosedArrow);
}

#[test]
fn updates_move_and_restyle() {
    let (_dir, mut document) = open(&common::form_fixture());
    let square = Annotation::new(
        new_id(),
        Kind::Square,
        Rect::new(100.0, 100.0, 200.0, 150.0),
    );
    document.add_annotation(0, &square, None).unwrap();
    let mut moved = square.translated(50.0, 200.0);
    moved.style.color = Some(BLUE);
    moved.style.line_width = 5.0;
    document.update_annotation(0, &moved, None).unwrap();
    let read = document.annotations(0).unwrap();
    let found = read.iter().find(|a| a.id == square.id).unwrap();
    let close = |a: f32, b: f32| (a - b).abs() < 3.0;
    assert!(
        close(found.rect.x0, 150.0) && close(found.rect.y0, 300.0),
        "{:?}",
        found.rect
    );
    assert_eq!(found.style.color, Some(BLUE));
    assert_eq!(found.style.line_width, 5.0);
}

#[test]
fn removal_can_be_undone_exactly() {
    let (_dir, mut document) = open(&common::form_fixture());
    let mut circle = Annotation::new(
        new_id(),
        Kind::Circle,
        Rect::new(100.0, 100.0, 200.0, 150.0),
    );
    circle.contents = "keep me".into();
    document.add_annotation(0, &circle, None).unwrap();
    let removed = document.remove_annotation(0, &circle.id).unwrap();
    assert!(document.annotations(0).unwrap().is_empty());
    document.restore_annotation(0, &removed).unwrap();
    let (_dir, reopened, _) = reopen(&mut document);
    let read = reopened.annotations(0).unwrap();
    assert_eq!(read.len(), 1);
    assert_eq!(read[0].id, circle.id);
    assert_eq!(read[0].contents, "keep me");
}

fn signature_bitmap() -> Arc<Bitmap> {
    // Opaque green on the left half, transparent on the right.
    let (width, height) = (40, 20);
    let mut pixels = Vec::new();
    for _ in 0..height {
        for x in 0..width {
            pixels.extend_from_slice(if x < width / 2 {
                &[0, 160, 0, 255]
            } else {
                &[0, 0, 0, 0]
            });
        }
    }
    Arc::new(Bitmap {
        width,
        height,
        pixels,
    })
}

fn pixel(document: &dyn Document, x: f32, y: f32) -> [u8; 4] {
    let display = document.display(0).unwrap();
    let bitmap = display
        .render(
            1.0,
            PixelRect {
                x: x as i32,
                y: y as i32,
                width: 1,
                height: 1,
            },
        )
        .unwrap();
    bitmap.pixels[..4].try_into().unwrap()
}

#[test]
fn image_stamps_keep_transparency_and_survive_moves() {
    let (_dir, mut document) = open(&common::form_fixture());
    let mut stamp = Annotation::new(new_id(), Kind::Stamp, Rect::new(100.0, 300.0, 300.0, 400.0));
    stamp.subject = Some("Signature".into());
    let content = StampContent::Image {
        image: signature_bitmap(),
        round: false,
        border: None,
    };
    document.add_annotation(0, &stamp, Some(&content)).unwrap();
    let green = pixel(document.as_ref(), 150.0, 350.0);
    assert!(
        green[1] > 120 && green[0] < 60,
        "opaque half drawn: {green:?}"
    );
    assert_eq!(pixel(document.as_ref(), 250.0, 350.0), [255, 255, 255, 255]);

    let moved = stamp.translated(0.0, 200.0);
    document.update_annotation(0, &moved, None).unwrap();
    let (_dir, reopened, _) = reopen(&mut document);
    let green = pixel(reopened.as_ref(), 150.0, 550.0);
    assert!(
        green[1] > 120 && green[0] < 60,
        "appearance kept after a move: {green:?}"
    );
    assert_eq!(pixel(reopened.as_ref(), 150.0, 350.0), [255, 255, 255, 255]);
    let read = reopened.annotations(0).unwrap();
    assert_eq!(read[0].subject.as_deref(), Some("Signature"));
}

#[test]
fn masks_darken_all_but_the_hole() {
    let (_dir, mut document) = open(&common::form_fixture());
    let page = Rect::new(0.0, 0.0, 612.0, 792.0);
    let hole = Rect::new(100.0, 100.0, 300.0, 200.0);
    let mask = Annotation::new(new_id(), Kind::Stamp, page);
    let content = StampContent::Mask {
        hole,
        round: false,
        opacity: 0.5,
    };
    document.add_annotation(0, &mask, Some(&content)).unwrap();
    let inside = pixel(document.as_ref(), 200.0, 150.0);
    let outside = pixel(document.as_ref(), 400.0, 400.0);
    assert_eq!(inside, [255, 255, 255, 255]);
    assert!(
        outside[0] < 160 && outside[0] > 90,
        "half dark: {outside:?}"
    );
}

#[test]
fn redaction_marks_shade_without_an_outline() {
    let (_dir, mut document) = open(&common::form_fixture());
    let gray = |pixel: [u8; 4]| {
        let [red, green, blue, _] = pixel;
        red.abs_diff(green) <= 2 && red.abs_diff(blue) <= 2 && (150..=180).contains(&red)
    };
    let mark = Annotation::new(
        new_id(),
        Kind::Redact,
        Rect::new(100.0, 100.0, 300.0, 200.0),
    );
    document.add_annotation(0, &mark, None).unwrap();
    for (x, y) in [(200.0, 150.0), (101.0, 150.0), (200.0, 101.0)] {
        let shade = pixel(document.as_ref(), x, y);
        assert!(
            gray(shade),
            "shaded, with no red line, at {x}, {y}: {shade:?}"
        );
    }
    assert_eq!(pixel(document.as_ref(), 50.0, 50.0), [255, 255, 255, 255]);

    let resized = mark.resized(Rect::new(100.0, 100.0, 400.0, 250.0));
    document.update_annotation(0, &resized, None).unwrap();
    let (_dir, reopened, _) = reopen(&mut document);
    for (x, y) in [(350.0, 225.0), (101.0, 225.0)] {
        let shade = pixel(reopened.as_ref(), x, y);
        assert!(gray(shade), "kept after a resize at {x}, {y}: {shade:?}");
    }
}

fn field<'a>(fields: &'a [Field], name: &str) -> &'a Field {
    fields
        .iter()
        .find(|field| field.name == name)
        .unwrap_or_else(|| panic!("no field {name}"))
}

#[test]
fn form_fields_fill_and_round_trip() {
    let (_dir, mut document) = open(&common::form_fixture());
    let fields = document.fields(0).unwrap();
    assert_eq!(fields.len(), 5, "{fields:#?}");
    let name = field(&fields, "name");
    assert!(matches!(name.kind, FieldKind::Text { .. }));
    assert_eq!(name.font_size, 12.0);
    let agree = field(&fields, "agree");
    assert_eq!(agree.kind, FieldKind::Checkbox);
    assert_eq!(agree.on_value.as_deref(), Some("Yes"));
    assert!(!agree.is_on());
    let color = field(&fields, "color");
    assert_eq!(
        color.kind,
        FieldKind::Choice {
            options: vec!["Red".into(), "Green".into(), "Blue".into()],
            combo: true
        }
    );
    let radios: Vec<&Field> = fields
        .iter()
        .filter(|f| f.kind == FieldKind::Radio)
        .collect();
    assert_eq!(radios.len(), 2);
    let large = radios
        .iter()
        .find(|radio| radio.on_value.as_deref() == Some("Large"))
        .unwrap();

    let (name_id, agree_id, color_id, large_id) = (name.id, agree.id, color.id, large.id);
    document.set_field(0, name_id, "Ada Lovelace").unwrap();
    document.set_field(0, agree_id, "Yes").unwrap();
    document.set_field(0, color_id, "Blue").unwrap();
    document.set_field(0, large_id, "Large").unwrap();

    let (dir, reopened, _) = reopen(&mut document);
    let fields = reopened.fields(0).unwrap();
    assert_eq!(field(&fields, "name").value, "Ada Lovelace");
    assert!(field(&fields, "agree").is_on());
    assert_eq!(field(&fields, "color").value, "Blue");
    let large = fields
        .iter()
        .find(|f| f.on_value.as_deref() == Some("Large"))
        .unwrap();
    assert!(large.is_on());
    let small = fields
        .iter()
        .find(|f| f.on_value.as_deref() == Some("Small"))
        .unwrap();
    assert!(!small.is_on());
    // Only the chosen radio button shows as on.
    let states = appearance_states(&dir.path().join("fixture.pdf"));
    assert!(states.contains(&"Large".to_owned()), "{states:?}");
    assert!(!states.contains(&"Small".to_owned()), "{states:?}");

    // Poppler sees the filled text.
    if let Some(text) = poppler_text(&dir.path().join("fixture.pdf")) {
        assert!(text.contains("Ada Lovelace"), "{text}");
    }
}

#[test]
fn a_checkbox_under_a_container_keeps_its_value_to_itself() {
    // A box that is a field of its own, under a node that only groups the
    // page's fields: its value goes on it, not on the node, which every
    // field under it would inherit.
    let (_dir, mut document) = open(&common::nested_form_fixture());
    let fields = document.fields(0).unwrap();
    assert_eq!(fields.len(), 3, "{fields:#?}");
    let button = |fields: &[Field], on: &str| {
        fields
            .iter()
            .find(|field| field.on_value.as_deref() == Some(on))
            .cloned()
            .unwrap()
    };
    let no = button(&fields, "2");
    document.set_field(0, no.id, "2").unwrap();

    let (_dir, reopened, _) = reopen(&mut document);
    let fields = reopened.fields(0).unwrap();
    assert!(button(&fields, "2").is_on());
    assert!(!button(&fields, "1").is_on());
    let first = fields
        .iter()
        .find(|field| matches!(field.kind, FieldKind::Text { .. }))
        .unwrap();
    assert_eq!(first.value, "", "the text field took the box's value");
}

/// Every `/AS` entry in the file.
fn appearance_states(path: &Path) -> Vec<String> {
    let document = lopdf::Document::load(path).unwrap();
    document
        .objects
        .values()
        .filter_map(|object| object.as_dict().ok()?.get(b"AS").ok()?.as_name().ok())
        .map(|name| String::from_utf8_lossy(name).into_owned())
        .collect()
}

/// Text Poppler extracts, or `None` when Poppler is not installed.
fn poppler_text(path: &Path) -> Option<String> {
    let output = std::process::Command::new("pdftotext")
        .arg(path)
        .arg("-")
        .output()
        .ok()?;
    Some(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Renders page one with Poppler at 72 dpi; `None` when not installed.
fn poppler_render(bytes: &[u8]) -> Option<image_rgb::Rgb> {
    let dir = tempfile::tempdir().ok()?;
    let path = dir.path().join("in.pdf");
    std::fs::write(&path, bytes).ok()?;
    let out = dir.path().join("out");
    let status = std::process::Command::new("pdftoppm")
        .args(["-r", "72", "-singlefile"])
        .arg(&path)
        .arg(&out)
        .status()
        .ok()?;
    status
        .success()
        .then(|| image_rgb::read_ppm(&dir.path().join("out.ppm")))
}

/// Just enough PPM reading for the Poppler checks.
mod image_rgb {
    pub struct Rgb {
        pub width: usize,
        pub pixels: Vec<u8>,
    }

    impl Rgb {
        pub fn at(&self, x: usize, y: usize) -> [u8; 3] {
            let offset = (y * self.width + x) * 3;
            self.pixels[offset..offset + 3].try_into().unwrap()
        }
    }

    pub fn read_ppm(path: &std::path::Path) -> Rgb {
        let bytes = std::fs::read(path).unwrap();
        // "P6\n<width> <height>\n255\n" then the pixels.
        let mut fields = Vec::new();
        let mut position = 0;
        while fields.len() < 4 {
            while bytes[position].is_ascii_whitespace() {
                position += 1;
            }
            let start = position;
            while !bytes[position].is_ascii_whitespace() {
                position += 1;
            }
            fields.push(String::from_utf8_lossy(&bytes[start..position]).into_owned());
        }
        Rgb {
            width: fields[1].parse().unwrap(),
            pixels: bytes[position + 1..].to_vec(),
        }
    }
}

#[test]
fn poppler_draws_prev_annotations() {
    let (_dir, mut document) = open(&common::form_fixture());
    let mut square = Annotation::new(
        new_id(),
        Kind::Square,
        Rect::new(300.0, 200.0, 400.0, 260.0),
    );
    square.style.color = Some(RED);
    square.style.fill = Some(BLUE);
    document.add_annotation(0, &square, None).unwrap();
    let mut stamp = Annotation::new(new_id(), Kind::Stamp, Rect::new(100.0, 300.0, 300.0, 400.0));
    stamp.subject = Some("Signature".into());
    let content = StampContent::Image {
        image: signature_bitmap(),
        round: false,
        border: None,
    };
    document.add_annotation(0, &stamp, Some(&content)).unwrap();
    let bytes = document.save().unwrap();
    let Some(page) = poppler_render(&bytes) else {
        eprintln!("pdftoppm not installed; skipping the Poppler check");
        return;
    };
    let fill = page.at(350, 230);
    assert!(fill[2] > 200 && fill[0] < 60, "square fill: {fill:?}");
    let signature = page.at(150, 350);
    assert!(
        signature[1] > 120 && signature[0] < 60,
        "signature: {signature:?}"
    );
    assert_eq!(page.at(250, 350), [255, 255, 255], "transparent half");
}

#[test]
fn saving_appends_to_the_original() {
    let original = common::form_fixture();
    let (_dir, mut document) = open(&original);
    assert!(!document.has_changes());
    let note = Annotation::new(new_id(), Kind::Note, Rect::new(10.0, 10.0, 30.0, 30.0));
    document.add_annotation(0, &note, None).unwrap();
    assert!(document.has_changes());
    let bytes = document.save().unwrap();
    assert!(bytes.starts_with(&original));
}

/// Counts the pixels of `area`, rendered at 1x, that `matches` picks.
fn count_pixels(
    document: &dyn Document,
    area: PixelRect,
    matches: impl Fn([u8; 4]) -> bool,
) -> usize {
    let display = document.display(0).unwrap();
    let bitmap = display.render(1.0, area).unwrap();
    bitmap
        .pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| matches(**pixel))
        .count()
}

fn reddish(pixel: [u8; 4]) -> bool {
    pixel[0] > 180 && pixel[1] < 90 && pixel[2] < 90
}

fn blackish(pixel: [u8; 4]) -> bool {
    pixel[0] < 70 && pixel[1] < 70 && pixel[2] < 70
}

#[test]
fn rich_text_boxes_keep_and_draw_their_runs() {
    let (_dir, mut document) = open(&common::form_fixture());
    let mut text = Annotation::new(
        new_id(),
        Kind::FreeText,
        Rect::new(72.0, 400.0, 540.0, 470.0),
    );
    text.style.color = None;
    text.style.font_size = 36.0;
    text.runs = vec![
        TextRun {
            text: "Black ".into(),
            ..TextRun::default()
        },
        TextRun {
            text: "RED".into(),
            bold: true,
            color: Some(RED),
            ..TextRun::default()
        },
    ];
    text.contents = prev_pdf::rich::plain(&text.runs);
    document.add_annotation(0, &text, None).unwrap();
    let (_dir, reopened, bytes) = reopen(&mut document);
    let read = reopened.annotations(0).unwrap();
    let found = read
        .iter()
        .find(|annotation| annotation.id == text.id)
        .unwrap();
    assert_eq!(found.contents, "Black RED");
    assert_eq!(found.runs, text.runs);

    let area = PixelRect {
        x: 72,
        y: 400,
        width: 468,
        height: 70,
    };
    let red = count_pixels(reopened.as_ref(), area, reddish);
    let black = count_pixels(reopened.as_ref(), area, blackish);
    assert!(red > 100, "red pixels: {red}");
    assert!(black > 100, "black pixels: {black}");

    if let Some(page) = poppler_render(&bytes) {
        let red = (400..470)
            .flat_map(|y| (72..540).map(move |x| (x, y)))
            .filter(|&(x, y)| {
                let [r, g, b] = page.at(x, y);
                r > 180 && g < 90 && b < 90
            })
            .count();
        assert!(red > 100, "red pixels in Poppler: {red}");
    }
}

#[test]
fn plain_text_boxes_drop_old_rich_text() {
    let (_dir, mut document) = open(&common::form_fixture());
    let mut text = Annotation::new(
        new_id(),
        Kind::FreeText,
        Rect::new(72.0, 400.0, 540.0, 470.0),
    );
    text.runs = vec![TextRun {
        text: "Styled".into(),
        italic: true,
        ..TextRun::default()
    }];
    text.contents = "Styled".into();
    document.add_annotation(0, &text, None).unwrap();
    // The runs taken away: the box is plain text again.
    let mut plain = text.clone();
    plain.runs.clear();
    plain.contents = "Plain now".into();
    document.update_annotation(0, &plain, None).unwrap();
    let (_dir, reopened, _) = reopen(&mut document);
    let found = reopened
        .annotations(0)
        .unwrap()
        .into_iter()
        .find(|annotation| annotation.id == text.id)
        .unwrap();
    assert_eq!(found.contents, "Plain now");
    assert!(found.runs.is_empty());
}

fn across(erase: Erase, y: f32) -> Eraser {
    let line = Move {
        from: Point::new(0.0, y),
        to: Point::new(620.0, y),
        radius: 5.0,
    };
    Eraser {
        erase,
        moves: vec![line],
    }
}

fn strokes(document: &dyn Document) -> Vec<Vec<Vec<Point>>> {
    let kinds = document.annotations(0).unwrap().into_iter();
    kinds
        .filter_map(|annotation| match annotation.kind {
            Kind::Ink(strokes) => Some(strokes),
            _ => None,
        })
        .collect()
}

/// A page with a drawing from another program, written out in the page's
/// list, with a look of its own and a note, between two boxes.
fn drawn_elsewhere() -> Vec<u8> {
    let look = common::stream_object(
        "/Type /XObject /Subtype /Form /BBox [100 100 300 300]",
        b"0 0 1 rg 100 100 200 200 re f",
    );
    common::assemble_pdf(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [ \
          << /Type /Annot /Subtype /Square /Rect [100 100 300 300] /C [1 0 0] /NM (under) >> \
          << /Type /Annot /Subtype /Ink /Rect [100 100 300 300] /C [0 0 1] /NM (drawing) \
             /InkList [[200 110 200 290] [110 110 110 290]] /BS << /W 4 >> \
             /Popup 5 0 R /Odd (kept) /AP << /N 4 0 R >> >> \
          5 0 R \
          << /Type /Annot /Subtype /Square /Rect [100 100 300 300] /C [1 0 0] /NM (over) >> ] >>"
            .to_vec(),
        look,
        b"<< /Type /Annot /Subtype /Popup /Rect [300 300 400 400] >>".to_vec(),
    ])
}

fn picture(document: &dyn Document) -> Vec<u8> {
    let area = PixelRect {
        x: 0,
        y: 0,
        width: 400,
        height: 400,
    };
    let display = document.display(0).unwrap();
    display.render(1.0, area).unwrap().pixels
}

#[test]
fn erasing_takes_drawn_ink_and_nothing_else() {
    let (_dir, mut document) = open(&common::navigation_fixture());
    for annotation in every_kind() {
        document.add_annotation(0, &annotation, None).unwrap();
    }
    let others = document.annotations(0).unwrap().len() - 1;
    // The drawing goes from 80, 300 down to 120, 340 and up to 160, 300.
    let missed = document.erase_ink(0, &across(Erase::Part, 100.0)).unwrap();
    assert!(missed.is_empty());
    let before = document.erase_ink(0, &across(Erase::Part, 320.0)).unwrap();
    assert!(!before.is_empty());
    let left = strokes(document.as_ref());
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].len(), 3, "both arms cut in two, the bend still one");
    let (_dir, mut document, _) = reopen(&mut document);
    let kept = strokes(document.as_ref());
    assert_eq!(kept[0].len(), 3);
    for (kept, left) in kept
        .iter()
        .flatten()
        .flatten()
        .zip(left[0].iter().flatten())
    {
        assert!((kept.x - left.x).hypot(kept.y - left.y) < 0.01);
    }
    // Everything else is there still, wherever the eraser goes.
    let mut all = across(Erase::Whole, 0.0);
    all.moves = (0..80)
        .flat_map(|row| across(Erase::Whole, row as f32 * 10.0).moves)
        .collect();
    document.erase_ink(0, &all).unwrap();
    assert!(strokes(document.as_ref()).is_empty());
    assert_eq!(document.annotations(0).unwrap().len(), others);
}

#[test]
fn erasing_can_be_undone_exactly() {
    let (_dir, mut document) = open(&drawn_elsewhere());
    let annotations = document.annotations(0).unwrap();
    let whole = picture(document.as_ref());
    // Part of it, then all of it, as one swipe would.
    let mut before = document.erase_ink(0, &across(Erase::Part, 200.0)).unwrap();
    let cut = picture(document.as_ref());
    assert_ne!(cut, whole);
    assert_eq!(strokes(document.as_ref())[0].len(), 4);
    let names = |document: &dyn Document| -> Vec<String> {
        let annotations = document.annotations(0).unwrap().into_iter();
        annotations.map(|annotation| annotation.id).collect()
    };
    assert_eq!(names(document.as_ref()), ["under", "drawing", "over"]);
    for y in [150.0, 250.0] {
        let more = document.erase_ink(0, &across(Erase::Whole, y)).unwrap();
        before.extend(more);
    }
    assert_eq!(names(document.as_ref()), ["under", "over"]);
    // Also once it was saved, as prev does by itself.
    let (_dir, mut document, _) = reopen(&mut document);
    let after = document.put_ink(0, &before).unwrap();
    assert_eq!(document.annotations(0).unwrap(), annotations);
    assert_eq!(picture(document.as_ref()), whole);
    let bytes = document.save().unwrap();
    let last = bytes.windows(5).rposition(|part| part == b"/Odd(").unwrap();
    assert!(bytes[last..].starts_with(b"/Odd(kept)"));
    // And erased again.
    let again = document.put_ink(0, &after).unwrap();
    assert_eq!(names(document.as_ref()), ["under", "over"]);
    document.put_ink(0, &again).unwrap();
    assert_eq!(document.annotations(0).unwrap(), annotations);
    assert_eq!(picture(document.as_ref()), whole);
}
