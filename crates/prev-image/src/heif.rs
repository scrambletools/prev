//! HEIC and AVIF: macOS decodes them itself, elsewhere libheif does.

#[cfg(target_vendor = "apple")]
mod image_io;
#[cfg(not(target_vendor = "apple"))]
mod libheif;

#[cfg(target_vendor = "apple")]
pub use image_io::decode;
#[cfg(not(target_vendor = "apple"))]
pub use libheif::{decode, is_available};

/// Turns premultiplied RGBA into straight RGBA.
fn unpremultiply(pixels: &mut [u8]) {
    for pixel in pixels.as_chunks_mut::<4>().0 {
        let alpha = u16::from(pixel[3]);
        if alpha != 0 && alpha != 255 {
            for channel in &mut pixel[..3] {
                *channel = (u16::from(*channel) * 255 / alpha).min(255) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decode::{DecodeError, Frame};

    /// The only frame of `bytes`; `None` where libheif, or its decoder for
    /// the format, is not installed. macOS has both formats built in.
    fn frame(bytes: &[u8]) -> Option<Frame> {
        match decode(bytes) {
            Ok(decoded) => Some(decoded.frames.into_iter().next().unwrap()),
            Err(error) if cfg!(not(target_vendor = "apple")) => {
                eprintln!("skipped: {error}");
                None
            }
            Err(error) => panic!("{error}"),
        }
    }

    fn assert_pixel(frame: &Frame, x: u32, y: u32, expected: [u8; 4]) {
        let at = ((y * frame.width + x) * 4) as usize;
        let pixel = &frame.pixels[at..at + 4];
        assert!(
            pixel.iter().zip(expected).all(|(a, b)| a.abs_diff(b) <= 6),
            "{pixel:?} at {x}, {y}, expected {expected:?}"
        );
    }

    /// Red on the left and blue on the right, stored with a quarter turn
    /// clockwise: red ends up on top.
    #[test]
    fn turned_photos_are_shown_upright() {
        for (name, bytes) in [
            ("HEIC", &include_bytes!("../tests/data/turned.heic")[..]),
            ("AVIF", &include_bytes!("../tests/data/turned.avif")[..]),
        ] {
            let Some(frame) = frame(bytes) else { continue };
            assert_eq!((frame.width, frame.height), (32, 64), "{name}");
            assert_pixel(&frame, 4, 4, [200, 30, 30, 255]);
            assert_pixel(&frame, 28, 4, [200, 30, 30, 255]);
            assert_pixel(&frame, 4, 60, [30, 30, 200, 255]);
        }
    }

    #[test]
    fn transparency_is_straight() {
        let Some(frame) = frame(include_bytes!("../tests/data/half-transparent.heic")) else {
            return;
        };
        assert_eq!((frame.width, frame.height), (64, 32));
        assert_pixel(&frame, 4, 4, [200, 30, 30, 255]);
        assert_pixel(&frame, 60, 28, [30, 30, 200, 128]);
    }

    #[test]
    fn garbage_is_an_error() {
        match decode(b"not a heif file") {
            Err(DecodeError::Invalid(_)) => {}
            Err(DecodeError::MissingLibrary(_)) if cfg!(not(target_vendor = "apple")) => {}
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn unpremultiplies_partial_alpha_only() {
        let mut pixels = vec![64, 32, 0, 128, 10, 20, 30, 255, 5, 5, 5, 0];
        unpremultiply(&mut pixels);
        assert_eq!(pixels, vec![127, 63, 0, 128, 10, 20, 30, 255, 5, 5, 5, 0]);
    }
}
