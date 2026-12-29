//! Two fingers pinching on a Mac's trackpad. iced has no event for it, so
//! the vendored winit sends each step as a wheel event that moves by next
//! to nothing, which goes to the widget under the pointer like any other;
//! see `winit::platform::pinch`.

use iced::mouse::ScrollDelta;

/// winit's `SCALE`: a zoom's natural logarithm is a scroll of this much.
const SCALE: f32 = 1e-30;
/// What only a pinch scrolls by, far less than any wheel or touchpad.
const MOST: f32 = 1e-20;

/// How much a wheel event zooms by, if it is a step of a pinch.
pub fn zoom(delta: &ScrollDelta) -> Option<f32> {
    match *delta {
        ScrollDelta::Pixels { x: 0.0, y } if y != 0.0 && y.abs() < MOST => Some((y / SCALE).exp()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scrolling_is_no_pinch() {
        for y in [0.0, 0.01, -0.5, 40.0] {
            assert_eq!(zoom(&ScrollDelta::Pixels { x: 0.0, y }), None);
            assert_eq!(zoom(&ScrollDelta::Lines { x: 0.0, y }), None);
        }
        let twice = ScrollDelta::Pixels {
            x: 0.0,
            y: 2.0_f32.ln() * SCALE,
        };
        assert!((zoom(&twice).unwrap() - 2.0).abs() < 1e-4);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_pinch_zooms_as_far_as_the_fingers_spread() {
        let pinch = |steps: &[f64]| -> f32 {
            steps
                .iter()
                .enumerate()
                .map(|(index, by)| ScrollDelta::Pixels {
                    x: 0.0,
                    y: winit::platform::pinch::step(index == 0, *by) as f32,
                })
                .filter_map(|delta| zoom(&delta))
                .product()
        };
        let close = |zoom: f32, to: f32| (zoom - to).abs() < 1e-3;
        // Twice as far apart, however many steps it took.
        assert!(close(pinch(&[0.0, 1.0]), 2.0));
        assert!(close(pinch(&[0.0, 0.25, 0.25, 0.25, 0.25]), 2.0));
        assert!(close(pinch(&[0.0, 0.5, -0.5]), 1.0));
        assert!(close(pinch(&[0.0, -0.5]), 0.5));
        assert!(pinch(&[0.0, -3.0]) > 0.0);
    }
}
