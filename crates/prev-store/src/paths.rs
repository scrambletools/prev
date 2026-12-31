//! Where prev keeps the user's data, as chosen in the settings.

use std::path::{Path, PathBuf};
use std::sync::RwLock;

use scramble_system::folders;
pub use scramble_system::folders::{canonical, home, user_home};

use crate::APP;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Locations {
    pub signatures: PathBuf,
    pub versions: PathBuf,
    pub bookmarks: PathBuf,
}

impl Locations {
    /// Under `$XDG_DATA_HOME/prev`: `signatures/`, `versions/` and
    /// `bookmarks.toml`.
    pub fn defaults() -> Option<Self> {
        let data = APP.data_dir()?;
        Some(Self {
            signatures: data.join("signatures"),
            versions: data.join("versions"),
            bookmarks: data.join("bookmarks.toml"),
        })
    }
}

static LOCATIONS: RwLock<Option<Locations>> = RwLock::new(None);

/// Sets where the stores keep their files, from the settings.
pub fn set_locations(locations: Locations) {
    *LOCATIONS
        .write()
        .unwrap_or_else(|poison| poison.into_inner()) = Some(locations);
}

/// The locations in use: those set from the settings, or the defaults.
pub fn locations() -> Option<Locations> {
    let set = LOCATIONS
        .read()
        .unwrap_or_else(|poison| poison.into_inner())
        .clone();
    set.or_else(Locations::defaults)
}

/// Replaces a leading `~` with the user's home folder.
pub fn expand_home(path: &Path) -> PathBuf {
    folders::expand_home(path, user_home().as_deref())
}

/// Writes a path under the user's home folder with `~`.
pub fn abbreviate_home(path: &Path) -> PathBuf {
    folders::abbreviate_home(path, user_home().as_deref())
}
