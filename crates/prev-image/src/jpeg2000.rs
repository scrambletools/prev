//! JPEG 2000, which the `image` crate lacks.

use std::time::Duration;

use hayro_jpeg2000::{ColorSpace, DecodeSettings, DecoderContext, Image};

use crate::decode::{DecodeError, Decoded, Frame, Result};

pub fn decode(bytes: &[u8]) -> Result<Decoded> {
    let invalid =
        |error: hayro_jpeg2000::error::DecodeError| DecodeError::Invalid(error.to_string());
    let image = Image::new(bytes, &DecodeSettings::default()).map_err(invalid)?;
    let (width, height) = (image.width(), image.height());
    let has_alpha = image.has_alpha();
    let is_cmyk = matches!(image.color_space(), ColorSpace::CMYK);
    let mut context = DecoderContext::default();
    let decoded = image.decode(&mut context).map_err(invalid)?;
    let channels = decoded.components().len();
    let colors = channels - usize::from(has_alpha);
    let samples = decoded
        .data_u8()
        .map_err(|_| DecodeError::Invalid("decoding was stopped".into()))?;

    let mut pixels = Vec::with_capacity(width as usize * height as usize * 4);
    for sample in samples.chunks_exact(channels) {
        let [red, green, blue] = match colors {
            1 | 2 => [sample[0]; 3],
            3 => [sample[0], sample[1], sample[2]],
            // CMYK, converted naively.
            4 if is_cmyk => {
                let black = 255 - u16::from(sample[3]);
                [0, 1, 2].map(|channel| ((255 - u16::from(sample[channel])) * black / 255) as u8)
            }
            4 => [sample[0], sample[1], sample[2]],
            other => {
                return Err(DecodeError::Invalid(format!(
                    "unexpected {other} color components"
                )));
            }
        };
        let opacity = if has_alpha { sample[colors] } else { 255 };
        pixels.extend_from_slice(&[red, green, blue, opacity]);
    }
    Ok(Decoded {
        frames: vec![Frame {
            width,
            height,
            pixels,
            delay: Duration::ZERO,
        }],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_colors_and_opacity() {
        let decoded = decode(include_bytes!("../testdata/colors.jp2")).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (3, 2));
        let pixels = &decoded.frames[0].pixels;
        assert_eq!(pixels[..4], [10, 200, 30, 255]);
        assert_eq!(pixels[20..], [250, 40, 5, 128]);
    }

    #[test]
    fn decodes_a_bare_codestream() {
        let decoded = decode(include_bytes!("../testdata/gray.j2k")).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (2, 2));
        assert_eq!(decoded.frames[0].pixels, [77, 77, 77, 255].repeat(4));
    }

    #[test]
    fn junk_is_an_error() {
        assert!(decode(b"junk").is_err());
    }
}
