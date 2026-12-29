//! Camera RAW through macOS's Core Image, which knows the cameras Apple
//! supports in Photos and Preview.

#![allow(unsafe_code)]

use std::ptr::NonNull;

use image::RgbImage;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_core_foundation::CGRect;
use objc2_core_graphics::{CGColorSpace, kCGColorSpaceSRGB};
use objc2_core_image::{
    CIContext, CIContextOption, CIImage, CIRAWFilter, kCIContextUseSoftwareRenderer,
    kCIFormatRGBA16,
};
use objc2_foundation::{NSData, NSDictionary, NSNumber, NSString};

use super::{camera_look, sample};
use crate::decode::{DecodeError, Decoded, Frame};
use crate::tone::srgb_decode;

pub fn decode(bytes: &[u8]) -> Result<Decoded, DecodeError> {
    let unsupported =
        || DecodeError::Invalid("macOS does not support this kind of RAW file".into());
    // Frees the sensor data as soon as it is developed, as prev decodes on
    // threads that have no pool of their own.
    let (raw, preview) = objc2::rc::autoreleasepool(|_| {
        let data = NSData::with_bytes(bytes);
        // SAFETY: the filter is configured by the file alone, and used on
        // this thread only.
        unsafe {
            let filter = filter(&data, &hints(bytes)).ok_or_else(unsupported)?;
            // Developed, and turned as the camera was held.
            let output = filter.outputImage().ok_or_else(unsupported)?;
            let mut context = CIContext::context();
            let mut raw = Pixels::render(&context, &output);
            if raw.is_none() {
                // The graphics processor could not; the processor may.
                context = software_context();
                raw = Pixels::render(&context, &output);
            }
            let raw = raw.ok_or_else(|| {
                DecodeError::Invalid("macOS could not develop this RAW file".into())
            })?;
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

/// A context that draws without the graphics processor.
fn software_context() -> Retained<CIContext> {
    // SAFETY: the option takes a number, and its name is a constant of Core
    // Image.
    unsafe {
        let yes = NSNumber::new_bool(true);
        let options = NSDictionary::<CIContextOption, AnyObject>::from_slices(
            &[kCIContextUseSoftwareRenderer],
            &[&*yes],
        );
        CIContext::contextWithOptions(Some(&options))
    }
}

/// The filter for the RAW in `data`. Many are TIFF files, which Core Image
/// takes for ordinary ones and shows the thumbnail of, unless told what
/// they are: of the types they may be, the right one gives the full size.
///
/// # Safety
///
/// The filter must stay on this thread.
unsafe fn filter(data: &NSData, hints: &[&str]) -> Option<Retained<CIRAWFilter>> {
    let hints = hints.iter().map(|hint| Some(NSString::from_str(hint)));
    let (filter, area) = hints
        .chain([None])
        .filter_map(|hint| {
            // SAFETY: plain calls on a filter of this thread's own.
            unsafe {
                let filter =
                    CIRAWFilter::filterWithImageData_identifierHint(data, hint.as_deref())?;
                // What has no RAW decoder is a picture of another kind, such
                // as the camera's preview. Its version is then nil, which
                // the bindings do not expect.
                let version: Option<Retained<NSString>> =
                    objc2::msg_send![&*filter, decoderVersion];
                if version.is_none_or(|version| version.to_string() == NO_DECODER) {
                    return None;
                }
                let size = filter.nativeSize();
                Some((filter, size.width * size.height))
            }
        })
        .max_by(|(_, a), (_, b)| a.total_cmp(b))?;
    (area > THUMBNAIL_AREA).then_some(filter)
}

/// The value of `CIRAWDecoderVersionNone`, which macOS 13 may lack.
const NO_DECODER: &str = "None";

/// Nothing this small is a camera's full picture.
const THUMBNAIL_AREA: f64 = 320.0 * 240.0;

/// The types the file may have, as Image I/O names them, by its first bytes
/// or the camera's make. Empty where Core Image knows the file unaided, as
/// it does Canon's CR3 and CRW.
fn hints(bytes: &[u8]) -> Vec<&'static str> {
    const MAGIC: &[(&[u8], &[&str])] = &[
        (b"FUJIFILMCCD-RAW", &["com.fuji.raw-image"]),
        (
            b"IIRO",
            &["com.olympus.or-raw-image", "com.olympus.raw-image"],
        ),
        (
            b"IIRS",
            &["com.olympus.sr-raw-image", "com.olympus.raw-image"],
        ),
        (
            b"MMOR",
            &["com.olympus.or-raw-image", "com.olympus.raw-image"],
        ),
        (
            b"IIU\0",
            &[
                "com.panasonic.rw2-raw-image",
                "com.panasonic.raw-image",
                "com.leica.rwl-raw-image",
                "com.leica.raw-image",
            ],
        ),
        (b"\0MRM", &["com.konicaminolta.raw-image"]),
    ];
    const MAKES: &[(&str, &[&str])] = &[
        (
            "CANON",
            &["com.canon.cr2-raw-image", "com.canon.tif-raw-image"],
        ),
        ("EPSON", &["com.epson.raw-image"]),
        (
            "HASSELBLAD",
            &[
                "com.hasselblad.3fr-raw-image",
                "com.hasselblad.fff-raw-image",
            ],
        ),
        ("KODAK", &["com.kodak.raw-image"]),
        ("LEAF", &["com.leafamerica.raw-image"]),
        ("NIKON", &["com.nikon.raw-image", "com.nikon.nrw-raw-image"]),
        ("PENTAX", &["com.pentax.raw-image"]),
        ("PHASE ONE", &["com.phaseone.raw-image"]),
        ("RICOH", &["com.pentax.raw-image"]),
        ("SAMSUNG", &["com.samsung.raw-image"]),
        (
            "SONY",
            &[
                "com.sony.arw-raw-image",
                "com.sony.sr2-raw-image",
                "com.sony.raw-image",
            ],
        ),
    ];
    if let Some((_, types)) = MAGIC.iter().find(|(magic, _)| bytes.starts_with(magic)) {
        return types.to_vec();
    }
    if !bytes.starts_with(b"II*\0") && !bytes.starts_with(b"MM\0*") {
        return Vec::new();
    }
    let Ok(exif) = exif::Reader::new().read_raw(bytes.to_vec()) else {
        return Vec::new();
    };
    let dng_version = exif::Tag(exif::Context::Tiff, 50_706);
    if exif.get_field(dng_version, exif::In::PRIMARY).is_some() {
        return vec!["com.adobe.raw-image"];
    }
    let make = exif
        .get_field(exif::Tag::Make, exif::In::PRIMARY)
        .map(|field| field.display_value().to_string().to_uppercase())
        .unwrap_or_default();
    MAKES
        .iter()
        .find(|(name, _)| make.contains(name))
        .map_or_else(Vec::new, |(_, types)| types.to_vec())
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A photo of another kind must not pass for a RAW, as a RAW that macOS
    /// cannot develop would show its preview.
    #[test]
    fn ordinary_pictures_are_not_raw() {
        let picture = image::DynamicImage::new_rgb8(800, 600);
        for format in [image::ImageFormat::Tiff, image::ImageFormat::Jpeg] {
            let mut bytes = std::io::Cursor::new(Vec::new());
            picture.write_to(&mut bytes, format).unwrap();
            let bytes = bytes.into_inner();
            assert!(decode(&bytes).is_err(), "{format:?}");
        }
    }

    #[test]
    fn hints_go_by_the_first_bytes() {
        assert_eq!(hints(b"FUJIFILMCCD-RAW 0201"), ["com.fuji.raw-image"]);
        assert!(hints(b"\0\0\0\x18ftypcrx ").is_empty());
        assert!(hints(b"II*\0 not a TIFF").is_empty());
    }
}
