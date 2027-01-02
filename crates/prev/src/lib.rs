//! The prev application, which its program and the package for Android start.

// The interface names the rest of the library as a program would.
extern crate self as prev;

pub mod app;
pub mod assistant;
pub mod default_app;
pub mod device;
pub mod dialog;
pub mod dnd;
#[cfg(target_os = "android")]
#[allow(unsafe_code)]
mod dnd_android;
#[cfg(target_os = "macos")]
mod dnd_macos;
#[cfg(windows)]
mod dnd_windows;
pub mod drag;
pub mod encoding;
pub mod filetype;
pub mod grab;
pub mod i18n;
pub mod icons;
pub mod image;
pub mod info;
pub mod look;
pub mod markdown;
#[cfg(target_os = "macos")]
pub mod menu_macos;
pub mod original;
pub mod paste;
pub mod pdf;
pub mod portal;
pub mod print;
#[cfg(target_os = "macos")]
mod print_macos;
#[cfg(windows)]
mod print_windows;
pub mod recents;
pub mod recognition;
pub mod shortcuts;
#[cfg(test)]
mod stage;
pub mod tools;
pub mod ui;
pub mod update;
// scramble-ui's layout macros, which follow the interface's direction,
// where prev's own were.
pub use scramble_ui::{column, line, row};
