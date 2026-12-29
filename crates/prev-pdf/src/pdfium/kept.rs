//! Which parts of a page keep their own colors when the rest is shown in
//! others: pictures, and boxes of a strong color with what is on them.
//!
//! PDFium finds them. A second copy of the page gets those parts painted
//! green and everything else taken out, or black where a plain box covers
//! them again, and then draws like the page itself, with its shapes and
//! clips in the same places.

use std::ffi::c_int;
use std::sync::{Arc, PoisonError};

use super::{Api, File, Ground, Handle, MatrixF, Page, Turn, api};
use crate::engine::{Error, Result};
use crate::geometry::PixelRect;
use crate::page_colors::{colorfulness, is_strong, lightness};

const PATH: c_int = 2;
const IMAGE: c_int = 3;
const SHADING: c_int = 4;
const FORM: c_int = 5;

/// How deep forms are looked into.
const DEPTH: usize = 12;

/// In points: anything smaller is not a box with something on it but a
/// letter, a line or part of a drawing.
const SMALLEST_SIDE: f32 = 6.0;
const SMALLEST_AREA: f32 = 300.0;
/// The part of its frame a box fills at least. Letters fill less.
const FULL: f32 = 0.7;

/// The most pixels along a side an image is looked at with, and the most a
/// see-through one is kept with.
const LOOK: f32 = 1200.0;
const KEEP: u32 = 256;

/// The parts of a page that keep their colors, to draw.
pub(crate) struct Kept(Page);

impl Kept {
    /// Finds them. `None` when the page has none.
    pub fn find(file: &Arc<File>, index: usize) -> Result<Option<Self>> {
        let file = file.copy()?;
        flatten(&file, index)?;
        let page = Page::open(&file, index)?;
        let turn = Turn::wait();
        let mut painter = Painter {
            api: api()?,
            document: file.raw,
            page: page.raw,
            turn: Some(turn),
            found: false,
            unsure: false,
        };
        // SAFETY: the page is open, and has the objects it counts.
        unsafe {
            let count = (painter.api.FPDFPage_CountObjects)(page.raw);
            for index in 0..count {
                let object = (painter.api.FPDFPage_GetObject)(page.raw, index);
                painter.paint(object, 1.0, 0);
            }
        }
        let (found, unsure) = (painter.found, painter.unsure);
        drop(painter);
        let kept = Self(page);
        // Small, but not too small for a box to show.
        const TRIAL: PixelRect = PixelRect {
            x: 0,
            y: 0,
            width: 256,
            height: 256,
        };
        let found = found
            || unsure
                && kept
                    .draw((TRIAL.width, TRIAL.height), TRIAL)?
                    .iter()
                    .any(|&kept| kept > 0);
        Ok(found.then_some(kept))
    }

    /// How much each pixel of `area` keeps, from 0 to 255, on the page at
    /// `size` pixels.
    pub fn draw(&self, size: (u32, u32), area: PixelRect) -> Result<Vec<u8>> {
        let drawn = self.0.draw(size, area, Ground::Black, false)?;
        let pixels = drawn.pixels.as_chunks::<4>().0;
        Ok(pixels
            .iter()
            .map(|&[red, green, blue, _]| match (red, green, blue) {
                (0, green, 0) => green,
                // The edge of a white box on what is kept.
                (red, 255, blue) if red == blue => 255 - red,
                // A gradient or pattern, which cannot be painted over.
                _ if colorfulness([red, green, blue]) > 0.04 => 255,
                _ => 0,
            })
            .collect())
    }
}

/// Makes the page's annotations and form fields part of it, so they are
/// found like the rest. This is in the copy only.
fn flatten(file: &File, index: usize) -> Result<()> {
    const FOR_THE_SCREEN: c_int = 0;
    let _turn = Turn::wait();
    let api = api()?;
    let mut flattened = file
        .flattened
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    if !flattened.insert(index) {
        return Ok(());
    }
    // SAFETY: the file is open. The page is closed again, as it has to be
    // opened anew to have them.
    unsafe {
        let page = (api.FPDF_LoadPage)(file.raw, index as c_int);
        if page.is_null() {
            return Err(Error::Engine(format!("page {} does not load", index + 1)));
        }
        (api.FPDFPage_Flatten)(page, FOR_THE_SCREEN);
        (api.FPDF_ClosePage)(page);
    }
    Ok(())
}

struct Painter {
    api: &'static Api,
    document: Handle,
    page: Handle,
    turn: Option<Turn>,
    /// Whether anything keeps its colors, and whether anything may that
    /// only shows once drawn.
    found: bool,
    unsure: bool,
}

/// What an object does to the colors where it is.
#[derive(Clone, Copy, PartialEq)]
enum Colors {
    Keep,
    Change,
    /// They stay what they are below it.
    Below,
}

impl Colors {
    fn paint(self) -> [u8; 3] {
        match self {
            Self::Keep => [0, 255, 0],
            _ => [0; 3],
        }
    }
}

impl Painter {
    /// Lets others have a turn, between one object and the next.
    fn take_turns(&mut self) {
        self.turn = None;
        self.turn = Some(Turn::wait());
    }

    /// SAFETY: `object` must be one of the page's. `scale` is points per
    /// unit where it is.
    unsafe fn paint(&mut self, object: Handle, scale: f32, depth: usize) {
        let api = self.api;
        // SAFETY: the caller's.
        unsafe {
            let kind = (api.FPDFPageObj_GetType)(object);
            let shown = match kind {
                PATH => self.paint_path(object, scale),
                IMAGE => self.paint_image(object),
                // Drawn as it is; `draw` tells its colors apart.
                SHADING => {
                    self.unsure = true;
                    true
                }
                FORM if depth < DEPTH => {
                    let scale = scale * self.scale(object);
                    for index in 0..(api.FPDFFormObj_CountObjects)(object).max(0) {
                        let inner = (api.FPDFFormObj_GetObject)(object, index as _);
                        if !inner.is_null() {
                            self.paint(inner, scale, depth + 1);
                        }
                    }
                    true
                }
                _ => false,
            };
            if shown {
                (api.FPDFPageObj_SetBlendMode)(object, c"Normal".as_ptr());
            } else {
                (api.FPDFPageObj_SetIsActive)(object, 0);
            }
        }
    }

    /// How much larger the object's own matrix makes things.
    unsafe fn scale(&self, object: Handle) -> f32 {
        let mut matrix = MatrixF::default();
        // SAFETY: the caller's.
        unsafe { (self.api.FPDFPageObj_GetMatrix)(object, &mut matrix) };
        (matrix.a * matrix.d - matrix.b * matrix.c).abs().sqrt()
    }

    /// Paints a path if it is a box. Returns whether it is to be drawn.
    unsafe fn paint_path(&mut self, path: Handle, scale: f32) -> bool {
        let api = self.api;
        // SAFETY: the caller's.
        unsafe {
            let (mut fill, mut stroke) = (0, 0);
            (api.FPDFPath_GetDrawMode)(path, &mut fill, &mut stroke);
            if fill == 0 || !self.is_box(path, scale * self.scale(path)) {
                return false;
            }
            (api.FPDFPath_SetDrawMode)(path, fill, 0);
            let [mut red, mut green, mut blue, mut alpha] = [0; 4];
            (api.FPDFPageObj_GetFillColor)(path, &mut red, &mut green, &mut blue, &mut alpha);
            // White, which PDFium also says of a pattern. Either is drawn as
            // it is, and told apart by its colors like a gradient.
            if [red, green, blue] == [255; 3] {
                self.unsure = true;
                return alpha > 250;
            }
            let colors = if is_strong([red as u8, green as u8, blue as u8], alpha as u8) {
                self.found = true;
                Colors::Keep
            } else if alpha > 250 {
                Colors::Change
            } else {
                Colors::Below
            };
            let [red, green, blue] = colors.paint().map(u32::from);
            (api.FPDFPageObj_SetFillColor)(path, red, green, blue, 255);
            colors != Colors::Below
        }
    }

    /// Whether a path is a box, or anything else as full and large.
    unsafe fn is_box(&self, path: Handle, scale: f32) -> bool {
        const LINE: c_int = 0;
        const BEZIER: c_int = 1;
        const MOVE: c_int = 2;
        const MANY: c_int = 2000;
        let api = self.api;
        let mut parts: Vec<Vec<(f32, f32)>> = Vec::new();
        // SAFETY: the caller's; the path has the segments it counts.
        unsafe {
            let count = (api.FPDFPath_CountSegments)(path);
            if !(3..MANY).contains(&count) {
                return false;
            }
            for index in 0..count {
                let segment = (api.FPDFPath_GetPathSegment)(path, index);
                let (mut x, mut y) = (0.0, 0.0);
                if (api.FPDFPathSegment_GetPoint)(segment, &mut x, &mut y) == 0 {
                    return false;
                }
                match (api.FPDFPathSegment_GetType)(segment) {
                    MOVE => parts.push(vec![(x, y)]),
                    // The points that bend a curve do for its shape here.
                    LINE | BEZIER => parts.last_mut().into_iter().for_each(|p| p.push((x, y))),
                    _ => return false,
                }
            }
        }
        let (mut filled, mut framed) = (0.0, 0.0);
        let mut has_box = false;
        for part in &parts {
            let first = part[0];
            let mut frame = [first.0, first.1, first.0, first.1];
            let mut area = 0.0;
            for (index, &(x, y)) in part.iter().enumerate() {
                let next = part[(index + 1) % part.len()];
                area += (x - first.0) * (next.1 - first.1) - (next.0 - first.0) * (y - first.1);
                frame = [
                    frame[0].min(x),
                    frame[1].min(y),
                    frame[2].max(x),
                    frame[3].max(y),
                ];
            }
            let sides = ((frame[2] - frame[0]) * scale, (frame[3] - frame[1]) * scale);
            filled += area.abs() / 2.0 * scale * scale;
            framed += sides.0 * sides.1;
            has_box |= sides.0.min(sides.1) >= SMALLEST_SIDE;
        }
        has_box && framed >= SMALLEST_AREA && filled >= framed * FULL
    }

    /// Paints an image. Returns whether it is to be drawn.
    unsafe fn paint_image(&mut self, image: Handle) -> bool {
        let api = self.api;
        // Images take a while to look at.
        self.take_turns();
        // SAFETY: the caller's. The bitmaps are destroyed once used.
        unsafe {
            let Some((width, height, pixels)) = self.look(image) else {
                return false;
            };
            let see_through = pixels.iter().any(|pixel| pixel[3] < 250);
            let colors = if is_picture(&pixels) {
                self.found = true;
                Colors::Keep
            } else if see_through {
                return false;
            } else {
                Colors::Change
            };
            let [red, green, blue] = colors.paint();
            let part = (width.max(height)).div_ceil(KEEP).max(1);
            let (small_width, small_height) = if see_through {
                (width.div_ceil(part), height.div_ceil(part))
            } else {
                (1, 1)
            };
            let mut small = Vec::with_capacity((small_width * small_height * 4) as usize);
            for y in 0..small_height {
                for x in 0..small_width {
                    let from = (y * part * width + x * part) as usize;
                    let alpha = if see_through { pixels[from][3] } else { 255 };
                    small.extend([blue, green, red, alpha]);
                }
            }
            const WITH_ALPHA: c_int = 4;
            let bitmap = (api.FPDFBitmap_CreateEx)(
                small_width as c_int,
                small_height as c_int,
                WITH_ALPHA,
                small.as_mut_ptr().cast(),
                small_width as c_int * 4,
            );
            if bitmap.is_null() {
                return false;
            }
            let mut page = self.page;
            let set = (api.FPDFImageObj_SetBitmap)(&mut page, 1, image, bitmap);
            (api.FPDFBitmap_Destroy)(bitmap);
            set != 0
        }
    }

    /// An image's pixels, blue first, as they are without the page.
    unsafe fn look(&self, image: Handle) -> Option<(u32, u32, Vec<[u8; 4]>)> {
        let api = self.api;
        // SAFETY: the caller's. The bitmap is as large as it says, and is
        // destroyed after its pixels are copied. The image gets back the
        // matrix it had.
        unsafe {
            let (mut across, mut down) = (0, 0);
            if (api.FPDFImageObj_GetImagePixelSize)(image, &mut across, &mut down) == 0
                || across == 0
                || down == 0
            {
                return None;
            }
            let shrink = (LOOK / across.max(down) as f32).min(1.0);
            let look = MatrixF {
                a: (across as f32 * shrink).ceil(),
                d: (down as f32 * shrink).ceil(),
                ..MatrixF::default()
            };
            let mut place = MatrixF::default();
            (api.FPDFPageObj_GetMatrix)(image, &mut place);
            (api.FPDFPageObj_SetMatrix)(image, &look);
            let bitmap = (api.FPDFImageObj_GetRenderedBitmap)(self.document, self.page, image);
            (api.FPDFPageObj_SetMatrix)(image, &place);
            if bitmap.is_null() {
                return None;
            }
            let width = (api.FPDFBitmap_GetWidth)(bitmap).max(0) as u32;
            let height = (api.FPDFBitmap_GetHeight)(bitmap).max(0) as u32;
            let stride = (api.FPDFBitmap_GetStride)(bitmap).max(0) as usize;
            let start = (api.FPDFBitmap_GetBuffer)(bitmap).cast::<u8>().cast_const();
            let mut pixels = Vec::with_capacity(width as usize * height as usize);
            if !start.is_null() && stride >= width as usize * 4 {
                for row in 0..height as usize {
                    let row =
                        std::slice::from_raw_parts(start.add(row * stride), width as usize * 4);
                    pixels.extend_from_slice(row.as_chunks::<4>().0);
                }
            }
            (api.FPDFBitmap_Destroy)(bitmap);
            (!pixels.is_empty()).then_some((width, height, pixels))
        }
    }
}

/// Whether an image is a picture, rather than a scanned page or a drawing
/// in dark lines on white. Its pixels have blue first.
fn is_picture(pixels: &[[u8; 4]]) -> bool {
    /// Pixels looked at.
    const SAMPLE: usize = 20_000;
    let (mut seen, mut light, mut colorful, mut between) = (0u32, 0, 0, 0);
    let (mut green, mut opaque) = (0u32, 0);
    // A step that is no part of the width, or it would be a few columns.
    for &[b, g, r, alpha] in pixels.iter().step_by((pixels.len() / SAMPLE) | 1) {
        seen += 1;
        if alpha > 127 {
            opaque += 1;
            green += u32::from([r, g, b] == [0, 255, 0]);
        }
        let part = f32::from(alpha) / 255.0;
        let over_white =
            [r, g, b].map(|value| (255.0 + (f32::from(value) - 255.0) * part).round() as u8);
        match lightness(over_white) {
            _ if colorfulness(over_white) > 0.07 => colorful += 1,
            0.85.. => light += 1,
            0.35..0.8 => between += 1,
            _ => {}
        }
    }
    // An image that comes again has been painted already, as every place
    // that shows it shares it.
    if opaque > 0 && green == opaque {
        return true;
    }
    let is_painted = pixels.iter().all(|pixel| pixel[..3] == [0; 3]);
    let is_plain = light * 2 >= seen && colorful * 10 < seen && between * 100 < seen * 15;
    !is_plain && !is_painted
}
