//! Asks PDFium about parts of a file, on a page made for the question.

use std::fmt::Write;
use std::sync::Arc;

use crate::engine::{Bitmap, Error, Result};
use crate::geometry::{PixelRect, Size};
use crate::object::{Graft, Object, Pdf, WriteOptions};
use crate::pdfium::{File, Ground, Page};

/// Images with more pixels than this are not taken apart.
const MOST_PIXELS: u64 = 400_000_000;

/// Opens a page of `size` that has `object` under `kind` and `name` in its
/// resources and draws `content`.
fn open(size: Size, kind: &str, name: &str, object: &Object, content: String) -> Result<Page> {
    let pdf = Pdf::new();
    let page = pdf.new_page(0, size)?;
    let named = pdf.dict();
    named.put(name, Graft::new(&pdf).copy(object));
    let resources = pdf.dict();
    resources.put(kind, named);
    page.put("Resources", resources);
    page.put("Contents", pdf.add_stream(content.into_bytes(), None));
    let file = File::open(Arc::new(pdf.write(&WriteOptions::default())), None)?;
    Page::open(&file, 0)
}

/// How far each code in `font` moves on, across and up, for text of size 1.
pub(crate) fn advances(font: &Object, codes: &[Vec<u8>]) -> Result<Vec<(f64, f64)>> {
    const SIZE: f64 = 1000.0;
    let mut content = format!("BT /F {SIZE} Tf\n");
    for code in codes {
        let code: String = code.iter().map(|byte| format!("{byte:02x}")).collect();
        let _ = writeln!(content, "1 0 0 1 0 0 Tm <{code}> Tj <{code}> Tj");
    }
    content.push_str("ET");
    let starts = open(Size::new(100.0, 100.0), "Font", "F", font, content)?.text_starts()?;
    if starts.len() != codes.len() * 2 {
        return Err(Error::Engine("the font cannot be measured".into()));
    }
    let (pairs, _) = starts.as_chunks::<2>();
    Ok(pairs
        .iter()
        .map(|[from, to]| ((to.0 - from.0) / SIZE, (to.1 - from.1) / SIZE))
        .collect())
}

/// The widths of the 256 codes of a font that has no more.
pub(crate) fn widths(font: &Object) -> Result<Vec<f32>> {
    let codes: Vec<Vec<u8>> = (0..=255).map(|code| vec![code]).collect();
    let advances = advances(font, &codes)?;
    Ok(advances
        .into_iter()
        .map(|(width, _)| width as f32)
        .collect())
}

/// The file of the font `font` is drawn with.
pub(crate) fn font_file(font: &Object) -> Result<Vec<u8>> {
    let content = "BT /F 10 Tf <41> Tj ET".into();
    open(Size::new(100.0, 100.0), "Font", "F", font, content)?.font_data()
}

/// An image's own pixels, without its mask.
pub(crate) fn pixels(image: &Object) -> Result<Bitmap> {
    let side = |key: &str| {
        image
            .get(key)
            .and_then(|side| side.int())
            .and_then(|side| u32::try_from(side).ok())
            .filter(|side| *side > 0)
            .ok_or_else(|| Error::Engine("an image without a size".into()))
    };
    let (width, height) = (side("Width")?, side("Height")?);
    if u64::from(width) * u64::from(height) > MOST_PIXELS {
        return Err(Error::Engine("an image is too large to change".into()));
    }
    let pdf = image.pdf();
    let bare = pdf.dict();
    for (key, value) in image.entries() {
        if !matches!(
            &key[..],
            b"SMask" | b"Mask" | b"Metadata" | b"OC" | b"StructParent" | b"Alternates" | b"OPI"
        ) {
            bare.put(&key, value);
        }
    }
    // In a file of its own, so nothing is added to the image's.
    let own = Pdf::new();
    let copy = own.add(&Graft::new(&own).copy(&bare));
    copy.set_raw_stream(image.raw_stream()?);
    let content = format!("{width} 0 0 {height} 0 0 cm /Im Do");
    let size = Size::new(width as f32, height as f32);
    let area = PixelRect {
        x: 0,
        y: 0,
        width,
        height,
    };
    open(size, "XObject", "Im", &copy, content)?.draw((width, height), area, Ground::White, false)
}

/// How the letters of some codes in `font` look, as pixels in rows.
pub(crate) fn letters(font: &Object, codes: &[&[u8]]) -> Result<Vec<u8>> {
    /// Letters in a row, and the room for each.
    const ROW: usize = 32;
    const ROOM: usize = 48;
    let rows = codes.len().div_ceil(ROW).max(1);
    let (width, height) = ((ROW * ROOM) as u32, (rows * ROOM) as u32);
    let mut content = String::from("BT /F 24 Tf\n");
    for (at, code) in codes.iter().enumerate() {
        let (x, y) = (at % ROW * ROOM + 12, at / ROW * ROOM + 14);
        let code: String = code.iter().map(|byte| format!("{byte:02x}")).collect();
        let _ = writeln!(content, "1 0 0 1 {x} {y} Tm <{code}> Tj");
    }
    content.push_str("ET");
    let size = Size::new(width as f32, height as f32);
    let area = PixelRect {
        x: 0,
        y: 0,
        width,
        height,
    };
    let page = open(size, "Font", "F", font, content)?;
    Ok(page
        .draw((width, height), area, Ground::White, false)?
        .pixels)
}
