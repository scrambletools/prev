//! What the trial needs of a system with no picker of its own to show here.

use std::path::PathBuf;

use iced::Padding;

pub fn start(_open: impl Fn(PathBuf) + Send + Sync + 'static) {}

pub fn pick() {}

pub fn pick_photo() {}

/// iced's own clipboard copies here.
pub fn copy(_text: &str) {}

/// Only Android has a Back button.
pub fn leave() {}

pub fn open_url(_url: &str) {}

pub fn font_folders() -> Vec<PathBuf> {
    Vec::new()
}

pub fn insets() -> Padding {
    Padding::ZERO
}
