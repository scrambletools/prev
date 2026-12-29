//! Forms whose boxes share their look in the file: filling one field, and
//! writing the file, must leave the others as they are.

mod common;

use std::sync::Arc;

use prev_pdf::annotation::Field;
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
