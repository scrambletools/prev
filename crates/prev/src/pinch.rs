//! Which canvas a trackpad pinch zooms, told to the vendored winit on macOS.

use iced::{Event, mouse, window};

/// Whether the pointer is over the canvas that keeps this in its state.
#[derive(Default)]
pub struct PinchZoom {
    over: bool,
}

impl PinchZoom {
    /// Call with each event the canvas gets, and whether the pointer is over it.
    pub fn track(&mut self, event: &Event, over: bool) {
        let over = match event {
            Event::Mouse(mouse::Event::CursorLeft) => false,
            Event::Mouse(mouse::Event::CursorMoved { .. })
            | Event::Window(window::Event::RedrawRequested(_)) => over,
            _ => return,
        };
        if over || self.over {
            set_zooms(over);
        }
        self.over = over;
    }
}

impl Drop for PinchZoom {
    fn drop(&mut self) {
        if self.over {
            set_zooms(false);
        }
    }
}

#[cfg(target_os = "macos")]
fn set_zooms(zooms: bool) {
    winit::platform::pinch::set_zooms(zooms);
}

#[cfg(not(target_os = "macos"))]
fn set_zooms(_zooms: bool) {}

#[cfg(test)]
mod tests {
    use super::*;

    fn moved() -> Event {
        Event::Mouse(mouse::Event::CursorMoved {
            position: iced::Point::ORIGIN,
        })
    }

    #[test]
    fn follows_the_pointer_and_redraws() {
        let mut pinch = PinchZoom::default();
        let redraw = Event::Window(window::Event::RedrawRequested(std::time::Instant::now()));
        pinch.track(&redraw, true);
        assert!(pinch.over, "a canvas that appears under a still pointer");
        pinch.track(&moved(), false);
        assert!(!pinch.over);
        pinch.track(&moved(), true);
        pinch.track(&Event::Mouse(mouse::Event::CursorLeft), true);
        assert!(!pinch.over);
    }
}
