//! Camera RAW: macOS develops it itself, elsewhere rawler does. Both then
//! give it the camera's own look, with a tone curve per channel matched to
//! the JPEG preview the camera embeds in the file.

#[cfg(target_vendor = "apple")]
mod core_image;
#[cfg(not(target_vendor = "apple"))]
mod rawler;

#[cfg(target_vendor = "apple")]
pub use self::core_image::decode;
#[cfg(not(target_vendor = "apple"))]
pub use self::rawler::decode;

use image::RgbImage;

use crate::tone::ToneCurve;

/// Pixels sampled from each image to build the histograms.
const SAMPLES: usize = 1 << 20;

/// The curves that give the developed `raw`, in linear light, the look of
/// the camera's `preview`. `None` when the preview says too little.
fn camera_look(raw: &[[f32; 3]], preview: &RgbImage) -> Option<[ToneCurve; 3]> {
    matched_curves(raw, &preview_pixels(preview)?)
}

/// A curve per channel, each matching the channel's histogram to the
/// camera's: they carry the camera's brightness, contrast and color
/// balance. Measured against the camera JPEGs of sample files, this comes
/// closer than one curve for all channels or a brightness curve alone.
fn matched_curves(raw: &[[f32; 3]], camera: &[[u8; 3]]) -> Option<[ToneCurve; 3]> {
    let curve = |channel: usize| {
        ToneCurve::matched_channel(
            raw.iter().map(|pixel| pixel[channel]),
            camera.iter().map(|pixel| pixel[channel]),
        )
    };
    Some([curve(0)?, curve(1)?, curve(2)?])
}

/// Every nth pixel, about `SAMPLES` of them.
fn sample<T: Copy>(pixels: &[T]) -> Vec<T> {
    let step = (pixels.len() / SAMPLES).max(1);
    pixels.iter().step_by(step).copied().collect()
}

/// The pixels of the camera's preview, without black bars around it.
fn preview_pixels(preview: &RgbImage) -> Option<Vec<[u8; 3]>> {
    let image = trim_black_bars(preview);
    let pixels: Vec<[u8; 3]> = image.pixels().map(|pixel| pixel.0).collect();
    // Tiny thumbnails say little about the curve.
    (pixels.len() >= 160 * 120).then(|| sample(&pixels))
}

/// Crops rows and columns along the edges that are all but black, which
/// some cameras add to fit a preview to the screen's shape.
fn trim_black_bars(image: &RgbImage) -> RgbImage {
    let dark = |pixel: &image::Rgb<u8>| pixel.0.iter().all(|channel| *channel < 12);
    let (width, height) = image.dimensions();
    let row_dark = |y: u32| (0..width).all(|x| dark(image.get_pixel(x, y)));
    let column_dark =
        |x: u32, top: u32, bottom: u32| (top..bottom).all(|y| dark(image.get_pixel(x, y)));
    let mut top = 0;
    while top < height / 3 && row_dark(top) {
        top += 1;
    }
    let mut bottom = height;
    while bottom > height * 2 / 3 && row_dark(bottom - 1) {
        bottom -= 1;
    }
    let mut left = 0;
    while left < width / 3 && column_dark(left, top, bottom) {
        left += 1;
    }
    let mut right = width;
    while right > width * 2 / 3 && column_dark(right - 1, top, bottom) {
        right -= 1;
    }
    image::imageops::crop_imm(image, left, top, right - left, bottom - top).to_image()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decode::DecodeError;
    use crate::tone::srgb_encode;

    #[test]
    fn garbage_is_an_error() {
        assert!(matches!(
            decode(b"II*\0 not really a raw file"),
            Err(DecodeError::Invalid(_))
        ));
    }

    #[test]
    fn matched_curves_take_on_the_camera_color_balance() {
        // A RAW with a blue cast, and a camera JPEG of the same gray ramp
        // rendered neutral: after the curves, the channels agree.
        let raw: Vec<[f32; 3]> = (0..10_000)
            .map(|index| {
                let value = (index % 500) as f32 / 499.0 * 0.8;
                [value * 0.8, value, value * 1.2]
            })
            .collect();
        let camera: Vec<[u8; 3]> = raw
            .iter()
            .map(|pixel| {
                let byte = (srgb_encode(pixel[1]) * 255.0).round() as u8;
                [byte; 3]
            })
            .collect();
        let curves = matched_curves(&raw, &camera).unwrap();
        for pixel in raw.iter().step_by(97) {
            let out = [0, 1, 2].map(|channel| curves[channel].at(srgb_encode(pixel[channel])));
            assert!((out[0] - out[2]).abs() < 0.04, "{out:?} for {pixel:?}");
        }
    }

    #[test]
    fn black_bars_are_trimmed() {
        let mut image = RgbImage::from_pixel(100, 60, image::Rgb([0, 0, 0]));
        for y in 10..50 {
            for x in 0..100 {
                image.put_pixel(x, y, image::Rgb([200, 120, 40]));
            }
        }
        let trimmed = trim_black_bars(&image);
        assert_eq!(trimmed.dimensions(), (100, 40));
    }

    /// An uncompressed DNG from a sensor of 384 by 256 pixels: light on the
    /// left, dark on the right, stored with a quarter turn clockwise.
    fn dng() -> Vec<u8> {
        const WIDTH: u32 = 384;
        const HEIGHT: u32 = 256;
        let short = |values: &[u16]| {
            let data: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
            (3u16, values.len() as u32, data)
        };
        let long = |value: u32| (4u16, 1, value.to_le_bytes().to_vec());
        let bytes = |values: &[u8]| (1u16, values.len() as u32, values.to_vec());
        let text = |value: &str| {
            let data = [value.as_bytes(), &[0]].concat();
            (2u16, data.len() as u32, data)
        };
        let ratio = |kind: u16, values: &[i32]| {
            let data = values
                .iter()
                .flat_map(|value| [value.to_le_bytes(), 10_000i32.to_le_bytes()].concat())
                .collect();
            (kind, values.len() as u32, data)
        };
        // XYZ to a camera that sees in sRGB's primaries.
        let matrix = [
            32_405, -15_371, -4_985, -9_693, 18_760, 416, 556, -2_040, 10_572,
        ];
        let mut tags = vec![
            (254u16, long(0)),
            (256, long(WIDTH)),
            (257, long(HEIGHT)),
            (258, short(&[16])),
            (259, short(&[1])),
            (262, short(&[32_803])),
            (271, text("prev")),
            (272, text("prev test")),
            (273, long(0)),
            (274, short(&[6])),
            (277, short(&[1])),
            (278, long(HEIGHT)),
            (279, long(WIDTH * HEIGHT * 2)),
            (284, short(&[1])),
            (33_421, short(&[2, 2])),
            (33_422, bytes(&[0, 1, 1, 2])),
            (50_706, bytes(&[1, 4, 0, 0])),
            (50_707, bytes(&[1, 1, 0, 0])),
            (50_708, text("prev test")),
            (50_714, short(&[0])),
            (50_717, long(65_535)),
            (50_721, ratio(10, &matrix)),
            (50_728, ratio(5, &[10_000; 3])),
            (50_778, short(&[21])),
        ];
        let directory = 8 + 2 + tags.len() * 12 + 4;
        let extra: usize = tags
            .iter()
            .map(|(_, (_, _, data))| {
                if data.len() > 4 {
                    data.len().next_multiple_of(2)
                } else {
                    0
                }
            })
            .sum();
        let strip = (directory + extra) as u32;
        tags[8].1 = long(strip);
        let mut file = b"II*\0\x08\0\0\0".to_vec();
        file.extend((tags.len() as u16).to_le_bytes());
        let mut values = Vec::new();
        for (tag, (kind, count, mut data)) in tags {
            file.extend(tag.to_le_bytes());
            file.extend(kind.to_le_bytes());
            file.extend(count.to_le_bytes());
            if data.len() > 4 {
                file.extend(((directory + values.len()) as u32).to_le_bytes());
                data.resize(data.len().next_multiple_of(2), 0);
                values.extend(data);
            } else {
                data.resize(4, 0);
                file.extend(data);
            }
        }
        file.extend(0u32.to_le_bytes());
        file.extend(values);
        for _ in 0..HEIGHT {
            for x in 0..WIDTH {
                let value: u16 = if x < WIDTH / 2 { 40_000 } else { 1_000 };
                file.extend(value.to_le_bytes());
            }
        }
        file
    }

    #[test]
    fn a_turned_dng_is_developed_upright() {
        let decoded = decode(&dng()).unwrap();
        let frame = &decoded.frames[0];
        // Developing may leave out a few pixels along the edges.
        assert!(
            frame.width.abs_diff(256) <= 16 && frame.height.abs_diff(384) <= 16,
            "{frame:?}"
        );
        let gray = |x: u32, y: u32| {
            let at = ((y * frame.width + x) * 4) as usize;
            let pixel = &frame.pixels[at..at + 4];
            assert_eq!(pixel[3], 255);
            let (low, high) = (pixel[..3].iter().min(), pixel[..3].iter().max());
            assert!(high.unwrap() - low.unwrap() < 40, "a cast: {pixel:?}");
            u32::from(pixel[1])
        };
        for x in [40, 200] {
            let (top, bottom) = (gray(x, 60), gray(x, 320));
            assert!(top > 120 && bottom < 80, "{top} above {bottom}");
        }
    }
}
