//! Autosave, version history, settings and the signature library.

pub mod bookmarks;
pub mod paths;
pub mod recent;
pub mod sandbox;
pub mod settings;
pub mod signatures;
pub mod versions;

pub use scramble_system::{App, atomic, package};

/// Built by `scripts/install.sh` or for a release. Every other build keeps its own settings, data and sockets, so it
/// never disturbs the installed copy.
pub const APP: App = App::new("prev", option_env!("PREV_PRODUCTION").is_some());
