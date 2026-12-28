//! HEIC and AVIF through macOS's Image I/O, in every macOS prev runs on.
//! Colors are converted to sRGB, as the frames carry no color profile.

#![allow(unsafe_code)]

use std::ptr::NonNull;

use image::metadata::Orientation;
use image::{DynamicImage, RgbaImage};
use objc2_core_foundation::{
    CFData, CFDictionary, CFNumber, CFRetained, CFString, CFType, CGPoint, CGRect, CGSize,
};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGColorSpace, CGContext, CGImage, CGImageAlphaInfo, kCGColorSpaceSRGB,
};
use objc2_image_io::{CGImageSource, kCGImagePropertyOrientation};

use super::unpremultiply;
use crate::decode::{DecodeError, Decoded, Result, to_frame};

pub fn decode(bytes: &[u8]) -> Result<Decoded> {
    let invalid = || DecodeError::Invalid("macOS cannot decode it".into());
    // Frees what Image I/O leaves to a pool, as prev decodes on threads
    // that have none.
    objc2::rc::autoreleasepool(|_| {
        let data = CFData::from_bytes(bytes);
        // SAFETY: no options are passed, and the index is the source's own.
        let (image, orientation) = unsafe {
            let source = CGImageSource::with_data(&data, None).ok_or_else(invalid)?;
            let index = source.primary_image_index();
            let image = source.image_at_index(index, None).ok_or_else(invalid)?;
            (image, orientation(&source, index))
        };
        let mut image = DynamicImage::ImageRgba8(srgb(&image).ok_or_else(invalid)?);
        image.apply_orientation(orientation);
        Ok(Decoded {
            frames: vec![to_frame(image)],
        })
    })
}

/// How the stored image is to be turned: Image I/O decodes it as stored.
fn orientation(source: &CGImageSource, index: usize) -> Orientation {
    // SAFETY: the properties of an image are keyed by strings, and their
    // values are Core Foundation objects.
    let value = unsafe {
        source.properties_at_index(index, None).and_then(|all| {
            CFRetained::cast_unchecked::<CFDictionary<CFString, CFType>>(all)
                .get(kCGImagePropertyOrientation)
        })
    };
    value
        .and_then(|value| value.downcast_ref::<CFNumber>()?.as_i32())
        .and_then(|value| Orientation::from_exif(u8::try_from(value).ok()?))
        .unwrap_or(Orientation::NoTransforms)
}

/// The image's pixels as straight sRGB.
fn srgb(image: &CGImage) -> Option<RgbaImage> {
    let (width, height) = (CGImage::width(Some(image)), CGImage::height(Some(image)));
    let (columns, rows) = (u32::try_from(width).ok()?, u32::try_from(height).ok()?);
    let row_bytes = width.checked_mul(4)?;
    let mut pixels = vec![0u8; row_bytes.checked_mul(height)?];
    // SAFETY: the name is a constant of Core Graphics.
    let space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB }))?;
    // SAFETY: `pixels` holds `height` rows of `row_bytes`, and outlives the
    // context, which is dropped at the end of this block.
    unsafe {
        let context = CGBitmapContextCreate(
            NonNull::from(pixels.as_mut_slice()).as_ptr().cast(),
            width,
            height,
            8,
            row_bytes,
            Some(&space),
            CGImageAlphaInfo::PremultipliedLast.0,
        )?;
        let bounds = CGRect::new(
            CGPoint::new(0.0, 0.0),
            CGSize::new(width as f64, height as f64),
        );
        CGContext::draw_image(Some(&context), bounds, Some(image));
    }
    unpremultiply(&mut pixels);
    RgbaImage::from_raw(columns, rows, pixels)
}
