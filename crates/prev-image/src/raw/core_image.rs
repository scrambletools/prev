//! Camera RAW through macOS's Core Image, which knows the cameras Apple
//! supports in Photos and Preview.

#![allow(unsafe_code)]

use std::ptr::NonNull;

use image::RgbImage;
use objc2_core_foundation::CGRect;
use objc2_core_graphics::{CGColorSpace, kCGColorSpaceSRGB};
use objc2_core_image::{CIContext, CIImage, CIRAWFilter, kCIFormatRGBA16};
use objc2_foundation::NSData;

use super::{camera_look, sample};
use crate::decode::{DecodeError, Decoded, Frame};
use crate::tone::srgb_decode;

pub fn decode(bytes: &[u8]) -> Result<Decoded, DecodeError> {
    let unsupported =
        || DecodeError::Invalid("macOS does not support this camera's RAW files".into());
    // Frees the sensor data as soon as it is developed, as prev decodes on
    // threads that have no pool of their own.
    let (raw, preview) = objc2::rc::autoreleasepool(|_| {
        let data = NSData::with_bytes(bytes);
        // SAFETY: the filter is configured by the file alone, and used on
        // this thread only.
        unsafe {
            let filter = CIRAWFilter::filterWithImageData_identifierHint(&data, None)
                .ok_or_else(unsupported)?;
            // Developed, and turned as the camera was held.
            let output = filter.outputImage().ok_or_else(unsupported)?;
            let context = CIContext::context();
            let raw = Pixels::render(&context, &output).ok_or_else(unsupported)?;
            let preview = filter
                .previewImage()
                .and_then(|preview| Pixels::render(&context, &preview))
                .and_then(Pixels::into_rgb8);
            Ok::<_, DecodeError>((raw, preview))
        }
    })?;
    let linear: Vec<[f32; 3]> = sample(raw.rgba.as_chunks::<4>().0)
        .into_iter()
        .map(|[red, green, blue, _]| [red, green, blue].map(|value| srgb_decode(unit(value))))
        .collect();
    // Without a preview to match, Apple's own look stays.
    let curves = preview.and_then(|preview| camera_look(&linear, &preview));
    let mut pixels = Vec::with_capacity(raw.rgba.len());
    for pixel in raw.rgba.as_chunks::<4>().0 {
        for channel in 0..3 {
            let value = unit(pixel[channel]);
            let value = curves
                .as_ref()
                .map_or(value, |curves| curves[channel].at(value));
            pixels.push((value * 255.0 + 0.5) as u8);
        }
        pixels.push(255);
    }
    Ok(Decoded {
        frames: vec![Frame {
            width: raw.width,
            height: raw.height,
            pixels,
            delay: std::time::Duration::ZERO,
        }],
    })
}

fn unit(value: u16) -> f32 {
    f32::from(value) / f32::from(u16::MAX)
}

/// sRGB pixels, 16 bits a channel so that the curves leave no banding.
struct Pixels {
    width: u32,
    height: u32,
    rgba: Vec<u16>,
}

impl Pixels {
    fn render(context: &CIContext, image: &CIImage) -> Option<Self> {
        // SAFETY: a plain property; the image is not shared.
        let extent: CGRect = unsafe { image.extent() };
        let (width, height) = (extent.size.width.round(), extent.size.height.round());
        // An image that failed to load is empty, and an endless one has an
        // infinite size.
        let size = |value: f64| (value >= 1.0 && value <= f64::from(1 << 20)).then_some(value);
        let (width, height) = (size(width)? as usize, size(height)? as usize);
        let mut rgba = vec![0u16; width.checked_mul(height)?.checked_mul(4)?];
        // SAFETY: the name is a constant of Core Graphics.
        let space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB }))?;
        // SAFETY: `rgba` holds `height` rows of `width` pixels of four
        // 16-bit channels, as the row size and format say.
        unsafe {
            context.render_toBitmap_rowBytes_bounds_format_colorSpace(
                image,
                NonNull::from(rgba.as_mut_slice()).cast(),
                (width * 8) as isize,
                extent,
                kCIFormatRGBA16,
                Some(&space),
            );
        }
        // Rendering reports no failure, but it leaves nothing opaque.
        rgba.as_chunks::<4>()
            .0
            .iter()
            .any(|pixel| pixel[3] != 0)
            .then_some(Self {
                width: width as u32,
                height: height as u32,
                rgba,
            })
    }

    fn into_rgb8(self) -> Option<RgbImage> {
        let pixels = self
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|[red, green, blue, _]| {
                [red, green, blue].map(|value| (unit(*value) * 255.0 + 0.5) as u8)
            })
            .collect();
        RgbImage::from_raw(self.width, self.height, pixels)
    }
}
