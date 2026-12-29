//! Pages in other colors than their own: what changes, and what does not.

mod common;

use std::sync::Arc;

use prev_pdf::annotation::{Annotation, Kind, Rgb, TextMarkup, new_id};
use prev_pdf::engine::{Bitmap, Document, Engine, PageDisplay, page_pixels};
use prev_pdf::geometry::{PixelRect, Quad, Rect};
use prev_pdf::page_colors::PageColors;
use prev_pdf::pdfium_engine::PdfiumEngine;

/// A gray image 40 pixels across, with the brightness `at` gives.
fn image(at: impl Fn(usize, usize) -> u8) -> Vec<u8> {
    let pixels: Vec<u8> = (0..1600).map(|index| at(index % 40, index / 40)).collect();
    common::stream_object(
        "/Type /XObject /Subtype /Image /Width 40 /Height 40 /ColorSpace /DeviceGray \
/BitsPerComponent 8",
        &pixels,
    )
}

/// From the top: a line of text; a blue box with white text, and a white
/// box with black text in it; a photo and a drawing, each 100 points
/// across; and a box with a red to blue gradient.
fn fixture() -> Box<dyn Document> {
    let content = b"BT /F1 24 Tf 20 360 Td (Black on white) Tj ET\n\
0.1 0.3 0.7 rg 20 240 260 100 re f\n\
1 g BT /F1 24 Tf 30 310 Td (White on blue) Tj ET\n\
1 g 30 250 240 40 re f 0 g BT /F1 24 Tf 40 260 Td (Black again) Tj ET\n\
q 100 0 0 100 20 120 cm /Photo Do Q q 100 0 0 100 160 120 cm /Drawing Do Q\n\
q 20 20 260 80 re W n /Fade sh Q\n";
    let bytes = common::assemble_pdf(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 400] /Contents 4 0 R /Resources << \
/Font << /F1 5 0 R >> /XObject << /Photo 6 0 R /Drawing 7 0 R >> /Shading << /Fade << \
/ShadingType 2 /ColorSpace /DeviceRGB /Coords [20 0 280 0] /Function << /FunctionType 2 \
/Domain [0 1] /C0 [0.8 0 0] /C1 [0 0 0.8] /N 1 >> >> >> >> >>"
            .to_vec(),
        common::stream_object("", content),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        image(|x, y| (x * 3 + y * 2 + 30) as u8),
        image(|x, _| if x % 10 == 5 { 0 } else { 255 }),
    ]);
    PdfiumEngine.load(Arc::new(bytes)).unwrap()
}

fn draw(display: &dyn PageDisplay, colors: PageColors) -> Bitmap {
    let (width, height) = page_pixels(display.size(), 1.0);
    let area = PixelRect {
        x: 0,
        y: 0,
        width,
        height,
    };
    display.render_in(colors, 1.0, area).unwrap()
}

/// The pixel `y` points below the page's top.
fn at(bitmap: &Bitmap, x: u32, y: u32) -> [u8; 3] {
    let start = ((y * bitmap.width + x) * 4) as usize;
    bitmap.pixels[start..start + 3].try_into().unwrap()
}

/// The darkest and the lightest of a rectangle's pixels.
fn range(bitmap: &Bitmap, x: std::ops::Range<u32>, y: std::ops::Range<u32>) -> (u8, u8) {
    let greens = y.flat_map(|y| x.clone().map(move |x| at(bitmap, x, y)[1]));
    greens.fold((255, 0), |(low, high), green| {
        (low.min(green), high.max(green))
    })
}

#[test]
fn a_dark_page_changes_all_but_pictures_and_strong_boxes() {
    let document = fixture();
    let display = document.display(0).unwrap();
    let own = draw(&*display, PageColors::Original);
    let dark = draw(&*display, PageColors::Dark);
    // The page, and its text.
    assert!(at(&dark, 5, 5)[1] < 48);
    assert!(range(&dark, 20..200, 15..45).1 > 200);
    // The blue box with its white text, the photo and the gradient.
    for (x, y) in [(22..278, 62..100), (22..118, 182..278), (22..278, 302..378)] {
        for y in y.clone() {
            for x in x.clone() {
                assert_eq!(at(&dark, x, y), at(&own, x, y), "at {x}, {y}");
            }
        }
    }
    // The white box in the blue one goes with the page, as does the drawing.
    for (x, y) in [(40..260, 112..148), (162..258, 182..278)] {
        let (low, high) = range(&dark, x, y);
        assert!(low < 48 && high > 200, "{low} to {high}");
        assert!(at(&dark, 166, 190)[1] < 48);
    }
}

#[test]
fn paper_is_warm_and_its_text_dark() {
    let document = fixture();
    let display = document.display(0).unwrap();
    let paper = draw(&*display, PageColors::Paper);
    let [red, green, blue] = at(&paper, 5, 5);
    assert!(red > green && green > blue && blue > 180);
    assert!(range(&paper, 20..200, 15..45).0 < 64);
    let own = draw(&*display, PageColors::Original);
    assert_eq!(at(&paper, 70, 230), at(&own, 70, 230));
}

#[test]
fn what_is_drawn_elsewhere_stays_as_it_was() {
    let mut document = fixture();
    let display = document.display(0).unwrap();
    let before = draw(&*display, PageColors::Original);
    let exported = |document: &mut dyn Document| document.export(&Default::default()).unwrap();
    let file = exported(&mut *document);
    draw(&*display, PageColors::Dark);
    let area = PixelRect {
        x: 0,
        y: 0,
        width: before.width,
        height: before.height,
    };
    assert_eq!(display.render(1.0, area).unwrap(), before);
    let display = document.display(0).unwrap();
    assert_eq!(display.render(1.0, area).unwrap(), before);
    assert!(!document.has_changes());
    // But for the file's own id, which is new each time.
    assert_eq!(exported(&mut *document).len(), file.len());
}

#[test]
fn a_highlight_keeps_its_color_and_its_text() {
    let mut document = fixture();
    let line = Quad::from(Rect::new(20.0, 15.0, 200.0, 45.0));
    let mut highlight = Annotation::new(
        new_id(),
        Kind::Markup {
            style: TextMarkup::Highlight,
            quads: vec![line],
        },
        line.bounds(),
    );
    highlight.style.color = Some(Rgb::new(1.0, 0.86, 0.2));
    assert!(PageColors::Dark.keeps(&highlight));
    document.add_annotation(0, &highlight, None).unwrap();
    let display = document.display(0).unwrap();
    let own = draw(&*display, PageColors::Original);
    let dark = draw(&*display, PageColors::Dark);
    for (x, y) in [(22..198, 17..43)] {
        for y in y.clone() {
            for x in x.clone() {
                assert_eq!(at(&dark, x, y), at(&own, x, y), "at {x}, {y}");
            }
        }
    }
    let (low, high) = range(&dark, 22..198, 17..43);
    assert!(low < 60 && high > 180);
    assert!(at(&dark, 5, 30)[1] < 48);
}
