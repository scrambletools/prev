//! Camera RAW through rawler: decode the sensor data, develop it to linear
//! light with demosaicing, white balance and camera calibration.

use image::metadata::Orientation;
use image::{DynamicImage, RgbImage, RgbaImage};
use rawler::decoders::RawDecodeParams;
use rawler::imgop::develop::{Intermediate, ProcessingStep, RawDevelop};
use rawler::rawsource::RawSource;

use super::{camera_look, sample};
use crate::decode::{DecodeError, Decoded, to_frame};
use crate::tone::{ToneCurve, srgb_encode};

pub fn decode(bytes: &[u8]) -> Result<Decoded, DecodeError> {
    let invalid = |error: rawler::RawlerError| DecodeError::Invalid(error.to_string());
    let source = RawSource::new_from_slice(bytes);
    let params = RawDecodeParams { image_index: 0 };
    let raw = rawler::decode(&source, &params).map_err(invalid)?;
    let orientation = orientation(raw.orientation);
    // Everything but the final sRGB encoding: the curve does that.
    let linear = RawDevelop::new_with(&[
        ProcessingStep::Rescale,
        ProcessingStep::Demosaic,
        ProcessingStep::FujiRotate,
        ProcessingStep::CropActiveArea,
        ProcessingStep::WhiteBalance,
        ProcessingStep::Calibrate,
        ProcessingStep::CropDefault,
    ])
    .develop_intermediate(&raw)
    .map_err(invalid)?;
    let (width, height, pixels) = match linear {
        Intermediate::ThreeColor(pixels) => (pixels.width, pixels.height, pixels.data),
        Intermediate::Monochrome(pixels) => (
            pixels.width,
            pixels.height,
            pixels.data.into_iter().map(|value| [value; 3]).collect(),
        ),
        Intermediate::FourColor(_) => {
            return Err(DecodeError::Invalid(
                "four color sensors are not supported".into(),
            ));
        }
    };
    let curves = camera_preview(&source, &params)
        .and_then(|preview| camera_look(&sample(&pixels), &preview))
        .unwrap_or_else(|| {
            [
                ToneCurve::standard(),
                ToneCurve::standard(),
                ToneCurve::standard(),
            ]
        });
    let mut rgba = Vec::with_capacity(pixels.len() * 4);
    for pixel in &pixels {
        let [red, green, blue] =
            [0, 1, 2].map(|channel| curves[channel].at(srgb_encode(pixel[channel])));
        let byte = |value: f32| (value * 255.0 + 0.5) as u8;
        rgba.extend_from_slice(&[byte(red), byte(green), byte(blue), 255]);
    }
    let image = RgbaImage::from_raw(width as u32, height as u32, rgba)
        .ok_or_else(|| DecodeError::Invalid("developed image has an unexpected size".into()))?;
    let mut image = DynamicImage::ImageRgba8(image);
    image.apply_orientation(orientation);
    Ok(Decoded {
        frames: vec![to_frame(image)],
    })
}

/// The largest JPEG the camera stored with the RAW.
fn camera_preview(source: &RawSource, params: &RawDecodeParams) -> Option<RgbImage> {
    let decoder = rawler::get_decoder(source).ok()?;
    [
        decoder.full_image(source, params),
        decoder.preview_image(source, params),
        decoder.thumbnail_image(source, params),
    ]
    .into_iter()
    .filter_map(|image| image.ok().flatten())
    .max_by_key(|image| u64::from(image.width()) * u64::from(image.height()))
    .map(DynamicImage::into_rgb8)
}

fn orientation(orientation: rawler::Orientation) -> Orientation {
    use rawler::Orientation as Raw;
    match orientation {
        Raw::Normal | Raw::Unknown => Orientation::NoTransforms,
        Raw::HorizontalFlip => Orientation::FlipHorizontal,
        Raw::Rotate180 => Orientation::Rotate180,
        Raw::VerticalFlip => Orientation::FlipVertical,
        Raw::Transpose => Orientation::Rotate90FlipH,
        Raw::Rotate90 => Orientation::Rotate90,
        Raw::Transverse => Orientation::Rotate270FlipH,
        Raw::Rotate270 => Orientation::Rotate270,
    }
}
