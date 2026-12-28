//! Finds the areas of a page that keep their colors when the page is shown
//! in others, from the display list that draws it. Adapted from Cove
//! (AGPL-3.0-or-later), by AOE-234.

use std::cell::RefCell;
use std::rc::Rc;

use mupdf::{
    BlendMode, ColorParams, Colorspace, Device, DisplayList, Error, Function, Image, Matrix,
    NativeDevice, Path, PathWalker, Pixmap, Rect, Shade, StrokeState, Text,
};

use crate::engine::{Kept, KeptArea};

/// A page with more areas than this keeps all its colors.
const MAX_AREAS: usize = 512;
/// How many of a page's images are looked at for ink on white; the rest count as pictures.
const MAX_SAMPLES: usize = 16;
/// Pixels across an image's sample, and across the blocks of it that tell solid areas from strokes.
const SAMPLE: usize = 512;
const BLOCK: usize = 32;
/// The darkest channel of white paper, scanned paper included.
const PAPER: u8 = 200;
/// Points across the smallest colored box that keeps its color, so that thin rules follow the ink.
const SMALLEST_FILL: f32 = 6.0;

pub(crate) fn kept(list: &DisplayList, bounds: Rect) -> Vec<KeptArea> {
    let whole = |kind| KeptArea {
        rect: crate::geometry::Rect::new(0.0, 0.0, bounds.width(), bounds.height()),
        kind,
    };
    let watch = Rc::new(RefCell::new(Watch {
        clips: vec![bounds],
        ..Watch::default()
    }));
    let run = Device::from_native(Rc::clone(&watch))
        .and_then(|device| list.run(&device, &Matrix::IDENTITY, bounds));
    let areas = std::mem::take(&mut watch.borrow_mut().areas);
    if run.is_err() || areas.len() > MAX_AREAS {
        return vec![whole(Kept::Picture)];
    }
    areas
        .into_iter()
        .map(|(rect, kind)| KeptArea {
            rect: crate::geometry::Rect::new(
                rect.x0 - bounds.x0,
                rect.y0 - bounds.y0,
                rect.x1 - bounds.x0,
                rect.y1 - bounds.y0,
            ),
            kind,
        })
        .collect()
}

#[derive(Default)]
struct Watch {
    areas: Vec<(Rect, Kept)>,
    clips: Vec<Rect>,
    /// Whether each open group multiplies its colors into the page.
    groups: Vec<bool>,
    /// Open soft masks, whose drawing is not seen itself.
    masks: usize,
    /// Open pattern tiles, drawn in many places.
    tiles: usize,
    samples: usize,
}

impl Watch {
    fn clip(&self) -> Rect {
        self.clips.last().copied().unwrap_or_default()
    }

    fn push_clip(&mut self, scissor: Rect) {
        self.clips.push(self.clip().intersect(&scissor));
    }

    fn keep(&mut self, rect: Rect, kind: Kept) {
        if self.masks > 0 || self.areas.len() > MAX_AREAS {
            return;
        }
        let rect = if self.tiles > 0 {
            self.clip()
        } else {
            rect.intersect(&self.clip())
        };
        if rect.width() > 0.0 && rect.height() > 0.0 {
            self.areas.push((rect, kind));
        }
    }
}

impl NativeDevice for Watch {
    fn clip_path(&mut self, _: &Path, _: bool, _: Matrix, scissor: Rect) {
        self.push_clip(scissor);
    }

    fn clip_stroke_path(&mut self, _: &Path, _: &StrokeState, _: Matrix, scissor: Rect) {
        self.push_clip(scissor);
    }

    fn clip_text(&mut self, _: &Text, _: Matrix, scissor: Rect) {
        self.push_clip(scissor);
    }

    fn clip_stroke_text(&mut self, _: &Text, _: &StrokeState, _: Matrix, scissor: Rect) {
        self.push_clip(scissor);
    }

    fn clip_image_mask(&mut self, _: &Image, _: Matrix, scissor: Rect) {
        self.push_clip(scissor);
    }

    fn pop_clip(&mut self) {
        self.clips.pop();
    }

    fn begin_mask(&mut self, _: Rect, _: bool, _: &Colorspace, _: &[f32], _: ColorParams) {
        self.masks += 1;
    }

    /// A finished mask clips what follows.
    fn end_mask(&mut self, _: &Function) {
        self.masks = self.masks.saturating_sub(1);
        self.clips.push(self.clip());
    }

    fn begin_group(&mut self, _: Rect, _: &Colorspace, _: bool, _: bool, blend: BlendMode, _: f32) {
        self.groups
            .push(blend == BlendMode::Multiply || self.groups.last() == Some(&true));
    }

    fn end_group(&mut self) {
        self.groups.pop();
    }

    fn begin_tile(
        &mut self,
        _: Rect,
        _: Rect,
        _: f32,
        _: f32,
        _: Matrix,
        _: Option<std::num::NonZero<i32>>,
        _: Option<std::num::NonZero<i32>>,
    ) -> Option<std::num::NonZero<i32>> {
        self.tiles += 1;
        None
    }

    fn end_tile(&mut self) {
        self.tiles = self.tiles.saturating_sub(1);
    }

    fn fill_shade(&mut self, _: &Shade, _: Matrix, _: f32, _: ColorParams) {
        self.keep(self.clip(), Kept::Picture);
    }

    fn fill_image(&mut self, image: &Image, matrix: Matrix, _: f32, params: ColorParams) {
        if self.masks > 0 {
            return;
        }
        if self.samples < MAX_SAMPLES {
            self.samples += 1;
            if ink_on_white(image, params).unwrap_or(false) {
                return;
            }
        }
        self.keep(
            Rect::new(0.0, 0.0, 1.0, 1.0).transform(&matrix),
            Kept::Picture,
        );
    }

    fn fill_path(
        &mut self,
        path: &Path,
        _: bool,
        matrix: Matrix,
        space: &Colorspace,
        color: &[f32],
        _: f32,
        params: ColorParams,
    ) {
        let highlight = self.groups.last() == Some(&true);
        let mut shape = Shape::default();
        if path.walk(&mut shape).is_err() {
            return;
        }
        let Some(rect) = shape.bounds() else {
            return;
        };
        let boxed = shape.is_box();
        let rect = rect.transform(&matrix);
        if highlight {
            self.keep(rect, Kept::Highlight);
        } else if boxed
            && rect.width() >= SMALLEST_FILL
            && rect.height() >= SMALLEST_FILL
            && is_strong(space, color, params)
        {
            self.keep(rect, Kept::Fill);
        }
    }
}

/// Whether a fill's color stays bright or saturated on a dark page, so that
/// the text on it would no longer stand out.
fn is_strong(space: &Colorspace, color: &[f32], params: ColorParams) -> bool {
    let Ok(rgb) = space.convert_color(color, &Colorspace::device_rgb(), None, params) else {
        return false;
    };
    let high = rgb.iter().copied().fold(0.0, f32::max);
    let low = rgb.iter().copied().fold(1.0, f32::min);
    high - low > 0.12 && low < 0.8
}

/// Whether `image` is strokes on white or on nothing, as a scanned page, a
/// signature or a line drawing, rather than a picture: mostly white, with
/// hardly a solid area.
fn ink_on_white(image: &Image, params: ColorParams) -> Result<bool, Error> {
    let mut sample = Pixmap::new_with_w_h(
        &Colorspace::device_rgb(),
        SAMPLE as i32,
        SAMPLE as i32,
        false,
    )?;
    sample.clear_with(255)?;
    let matrix = Matrix::new_scale(SAMPLE as f32, SAMPLE as f32);
    {
        let device = Device::from_pixmap(&sample)?;
        let mask = image.mask();
        if let Some(mask) = &mask {
            device.clip_image_mask(mask, &matrix)?;
        }
        device.fill_image(image, &matrix, 1.0, params)?;
        if mask.is_some() {
            device.pop_clip()?;
        }
    }
    const BLOCKS: usize = SAMPLE / BLOCK;
    let mut white = [0_usize; BLOCKS * BLOCKS];
    for (index, pixel) in sample.samples().as_chunks::<3>().0.iter().enumerate() {
        if pixel.iter().all(|channel| *channel > PAPER) {
            let (x, y) = (index % SAMPLE, index / SAMPLE);
            white[y / BLOCK * BLOCKS + x / BLOCK] += 1;
        }
    }
    let solid = white.iter().filter(|white| **white == 0).count();
    Ok(solid <= 2 && white.iter().sum::<usize>() * 10 >= SAMPLE * SAMPLE * 6)
}

/// A path's points, to find its bounds and whether it is an upright box.
#[derive(Default)]
struct Shape {
    points: Vec<(f32, f32)>,
    curved: bool,
}

impl Shape {
    fn bounds(&self) -> Option<Rect> {
        let (&(x, y), rest) = self.points.split_first()?;
        Some(rest.iter().fold(Rect::new(x, y, x, y), |rect, &(x, y)| {
            Rect::new(
                rect.x0.min(x),
                rect.y0.min(y),
                rect.x1.max(x),
                rect.y1.max(y),
            )
        }))
    }

    fn is_box(&self) -> bool {
        let Some(bounds) = self.bounds() else {
            return false;
        };
        let near = |a: f32, b: f32| (a - b).abs() < 0.01;
        !self.curved
            && (4..=5).contains(&self.points.len())
            && self.points.iter().all(|&(x, y)| {
                (near(x, bounds.x0) || near(x, bounds.x1))
                    && (near(y, bounds.y0) || near(y, bounds.y1))
            })
    }
}

impl PathWalker for &mut Shape {
    fn move_to(&mut self, x: f32, y: f32) {
        self.points.push((x, y));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.points.push((x, y));
    }

    fn curve_to(&mut self, cx1: f32, cy1: f32, cx2: f32, cy2: f32, ex: f32, ey: f32) {
        self.curved = true;
        self.points.extend([(cx1, cy1), (cx2, cy2), (ex, ey)]);
    }

    fn close(&mut self) {}

    fn curve_to_y(&mut self, cx: f32, cy: f32, ex: f32, ey: f32) {
        self.curved = true;
        self.points.extend([(cx, cy), (ex, ey)]);
    }

    fn rect(&mut self, x1: f32, y1: f32, x2: f32, y2: f32) {
        self.points.extend([(x1, y1), (x2, y1), (x2, y2), (x1, y2)]);
    }
}
