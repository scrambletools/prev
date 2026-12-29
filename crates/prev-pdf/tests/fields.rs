//! Forms whose boxes share their look in the file: filling one field, and
//! writing the file, must leave the others as they are.

mod common;

use std::sync::Arc;

use prev_pdf::annotation::{Align, Field};
use prev_pdf::engine::{Document, Engine, ExportOptions, Reduce, page_pixels};
use prev_pdf::geometry::PixelRect;
use prev_pdf::pdfium_engine::PdfiumEngine;

fn open(bytes: Vec<u8>) -> Box<dyn Document> {
    PdfiumEngine.load(Arc::new(bytes)).unwrap()
}

/// How the boxes of the fixture have their look.
#[derive(Clone, Copy, Debug)]
enum Look {
    /// The same stream for all.
    SharedStream,
    /// The same dictionary for all, with that stream.
    SharedDictionary,
    /// A stream each, with the same in it.
    Alike,
}

/// Three pages with a text box each. The first and last page have the
/// field "first", the page between them "second".
fn fixture(look: Look) -> Vec<u8> {
    let ap = |own: usize| match look {
        Look::SharedStream => "<< /N 12 0 R >>".to_owned(),
        Look::SharedDictionary => "15 0 R".to_owned(),
        Look::Alike => format!("<< /N {own} 0 R >>"),
    };
    let page = |widget: usize| {
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Annots [{widget} 0 R] \
/Resources << >> >>"
        )
        .into_bytes()
    };
    let widget = |parent: usize, page: usize, own: usize| {
        format!(
            "<< /Type /Annot /Subtype /Widget /Parent {parent} 0 R /Rect [50 100 250 124] \
/P {page} 0 R /F 4 /AP {} >>",
            ap(own)
        )
        .into_bytes()
    };
    let field = |name: &str, boxes: &str| {
        format!("<< /FT /Tx /T ({name}) /V () /DA (/Helv 12 Tf 0 g) /Kids [{boxes}] >>")
            .into_bytes()
    };
    let empty = || {
        common::stream_object(
            "/Type /XObject /Subtype /Form /BBox [0 0 200 24]",
            b"/Tx BMC EMC",
        )
    };
    common::assemble_pdf(&[
        b"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [9 0 R 10 0 R] \
/DA (/Helv 12 Tf 0 g) /DR << /Font << /Helv 11 0 R >> >> >> >>"
            .to_vec(),
        b"<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>".to_vec(),
        page(6),
        page(7),
        page(8),
        widget(9, 3, 12),
        widget(10, 4, 13),
        widget(9, 5, 14),
        field("first", "6 0 R 8 0 R"),
        field("second", "7 0 R"),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        empty(),
        empty(),
        empty(),
        b"<< /N 12 0 R >>".to_vec(),
    ])
}

/// How many dark pixels each page shows, which are the letters in its box.
fn ink(document: &dyn Document) -> [usize; 3] {
    [0, 1, 2].map(|page| {
        let display = document.display(page).unwrap();
        let (width, height) = page_pixels(display.size(), 2.0);
        let area = PixelRect {
            x: 0,
            y: 0,
            width,
            height,
        };
        let bitmap = display.render(2.0, area).unwrap();
        let pixels = bitmap.pixels.as_chunks::<4>().0;
        pixels.iter().filter(|pixel| pixel[0] < 128).count()
    })
}

fn field(document: &dyn Document, page: usize) -> Field {
    document.fields(page).unwrap().remove(0)
}

fn fill(document: &mut dyn Document, page: usize, value: &str) {
    let id = field(document, page).id;
    document.set_field(page, id, value).unwrap();
}

const LOOKS: [Look; 3] = [Look::SharedStream, Look::SharedDictionary, Look::Alike];

#[test]
fn filling_a_field_changes_only_its_boxes() {
    for look in LOOKS {
        let mut document = open(fixture(look));
        assert_eq!(ink(&*document), [0; 3], "{look:?}");
        fill(&mut *document, 0, "mine");
        let [first, second, third] = ink(&*document);
        assert!(first > 20, "{look:?}: the box shows its text");
        assert_eq!(second, 0, "{look:?}: the other field stays empty");
        assert_eq!(third, first, "{look:?}: the field's other box shows it");
        assert_eq!(field(&*document, 1).value, "");

        fill(&mut *document, 1, "another one");
        let after = ink(&*document);
        assert_eq!([after[0], after[2]], [first, third], "{look:?}");
        assert!(after[1] > first, "{look:?}");
        // Saved and opened again it is all the same.
        let saved = open(document.save().unwrap());
        assert_eq!(ink(&*saved), after, "{look:?}");
    }
}

#[test]
fn writing_the_file_keeps_boxes_apart() {
    let ways = [
        ExportOptions::default(),
        ExportOptions {
            reduce: Some(Reduce::DEFAULT),
            ..ExportOptions::default()
        },
        ExportOptions {
            pages: Some(vec![0, 1, 2]),
            ..ExportOptions::default()
        },
    ];
    for look in LOOKS {
        let mut written = vec![
            fixture(look),
            open(fixture(look)).extract_pages(&[0, 1, 2]).unwrap(),
        ];
        for options in &ways {
            // Both boxes say the same, so they look alike in the file too.
            let mut document = open(fixture(look));
            fill(&mut *document, 0, "same");
            fill(&mut *document, 1, "same");
            written.push(document.save().unwrap());
            written.push(document.export(options).unwrap());
        }
        for (index, bytes) in written.into_iter().enumerate() {
            let mut document = open(bytes);
            let before = ink(&*document);
            fill(&mut *document, 1, "something longer");
            let after = ink(&*document);
            assert!(after[1] > before[1], "{look:?}, file {index}");
            assert_eq!(after[0], before[0], "{look:?}, file {index}");
            assert_eq!(after[2], before[2], "{look:?}, file {index}");
            let first = field(&*document, 0).value;
            assert_ne!(first, "something longer", "{look:?}, file {index}");
        }
    }
}

/// A page with one text box, `width` points wide from 50, with 12 point
/// text and `more` in its dictionary.
fn one_box(width: usize, more: &str) -> Vec<u8> {
    common::assemble_pdf(&[
        b"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] \
/DR << /Font << /Helv 5 0 R >> >> >> >>"
            .to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Annots [4 0 R] \
/Resources << >> >>"
            .to_vec(),
        format!(
            "<< /Type /Annot /Subtype /Widget /FT /Tx /T (box) /Rect [50 100 {} 124] \
/P 3 0 R /F 4 /DA (/Helv 12 Tf 0 g) {more} >>",
            50 + width
        )
        .into_bytes(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
    ])
}

/// The room left and right of `value` in a box, in points.
fn room(width: usize, more: &str, value: &str) -> (f32, f32) {
    const SCALE: f32 = 8.0;
    let mut document = open(one_box(width, more));
    fill(&mut *document, 0, value);
    let display = document.display(0).unwrap();
    let (across, down) = page_pixels(display.size(), SCALE);
    let area = PixelRect {
        x: 0,
        y: 0,
        width: across,
        height: down,
    };
    let bitmap = display.render(SCALE, area).unwrap();
    let pixels = bitmap.pixels.as_chunks::<4>().0;
    let dark = |x: usize| {
        pixels
            .iter()
            .skip(x)
            .step_by(across as usize)
            .any(|pixel| pixel[0] < 128)
    };
    let columns: Vec<usize> = (0..across as usize).filter(|x| dark(*x)).collect();
    let (first, last) = (columns[0] as f32, (columns[columns.len() - 1] + 1) as f32);
    (first / SCALE - 50.0, (50 + width) as f32 - last / SCALE)
}

/// Whether the room is `points`, but for the gap beside a letter's stem.
fn near(room: f32, points: f32) -> bool {
    (points..points + 1.5).contains(&room)
}

#[test]
fn text_keeps_off_the_edge_of_its_box() {
    let left = room(200, "", "HHH").0;
    assert!(near(left, 4.0), "{left}");
    let left = room(200, "/Ff 4096", "HHH").0;
    assert!(near(left, 4.0), "several lines: {left}");
    let right = room(200, "/Q 2", "HHH").1;
    assert!(near(right, 4.0), "right-aligned: {right}");
    let (left, right) = room(200, "/Q 1", "HHH");
    assert!((left - right).abs() < 0.5, "centered: {left}, {right}");
    // Hebrew, which has its last letter on the left.
    let right = room(200, "/Q 2", "שלום").1;
    assert!(near(right, 4.0), "Hebrew: {right}");
    // A thick border has its own room.
    let left = room(200, "/BS << /W 3 /S /S >>", "HHH").0;
    assert!(near(left, 6.0), "thick border: {left}");
}

#[test]
fn narrow_boxes_keep_their_text_whole() {
    let left = room(24, "", "H").0;
    assert!(near(left, 2.4), "{left}");
    // Three letters are 26 points wide, which only fit with less room.
    for align in ["", "/Q 1", "/Q 2"] {
        let (left, right) = room(31, align, "HHH");
        assert!(
            near(left, 2.0) && near(right, 2.0),
            "{align}: {left}, {right}"
        );
    }
    // One box for each character has them in the middle, as ever.
    let (left, right) = room(80, "/Ff 16777216 /MaxLen 4", "HHHH");
    assert!((left - right).abs() < 0.5, "{left}, {right}");
    assert!(near(left, 5.6), "{left}");
}

#[test]
fn a_field_tells_where_its_text_goes() {
    let of = |width, more| field(&*open(one_box(width, more)), 0);
    assert_eq!((of(200, "").align, of(200, "").pad), (Align::Left, 4.0));
    assert_eq!(of(200, "/Q 1").align, Align::Center);
    assert_eq!(of(200, "/Q 2").align, Align::Right);
    assert_eq!(of(30, "").pad, 3.0);
    assert_eq!(of(10, "").pad, 2.0);
    // A box turned a quarter has its text along its height.
    assert_eq!(of(200, "/MK << /R 90 >>").pad, 2.4);
}
