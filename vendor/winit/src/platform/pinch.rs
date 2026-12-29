//! prev: two fingers pinching on a Mac's trackpad, told in a way that
//! passes through iced.
//!
//! winit has `WindowEvent::PinchGesture`, but iced drops it. It does hand
//! on every `MouseWheel`, to the widget under the pointer. So each step of
//! a pinch is also sent as a wheel event that moves by next to nothing:
//! far less than any wheel or touchpad reports, and nothing to a widget
//! that scrolls. One that zooms finds in it how much the pinch zooms by.

use std::sync::Mutex;

/// A zoom by `factor` is a scroll of its natural logarithm times this, so
/// that steps handled together add up to the right zoom.
pub const SCALE: f64 = 1e-30;

/// The least a pinch can leave of the zoom it began at.
const LEAST: f64 = 0.05;

/// The zoom of the pinch under way, of the one it began at.
static ZOOM: Mutex<f64> = Mutex::new(1.0);

/// The scroll for a step of a pinch. AppKit's magnifications are to be
/// added up, and their sum is what a pinch adds to a zoom of 1.
pub fn step(begins: bool, magnification: f64) -> f64 {
    let mut zoom = ZOOM.lock().unwrap_or_else(|e| e.into_inner());
    if begins {
        *zoom = 1.0;
    }
    let before = *zoom;
    *zoom = (before + magnification).max(LEAST);
    (*zoom / before).ln() * SCALE
}
