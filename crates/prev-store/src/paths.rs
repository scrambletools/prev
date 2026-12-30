//! Where prev keeps its own files: the XDG base directories, on Windows
//! `%APPDATA%` and `%LOCALAPPDATA%`, and on macOS `~/Library`.

use std::env;
use std::path::{Path, PathBuf};
use std::sync::RwLock;

/// Set when built by `scripts/install.sh`. Every other build is a
/// development build, which keeps its own settings, data and instance
/// socket so it never disturbs the installed copy.
pub const PRODUCTION: bool = option_env!("PREV_PRODUCTION").is_some();

const APP_DIR: &str = if PRODUCTION { "prev" } else { "prev-dev" };

#[cfg(not(any(windows, target_vendor = "apple")))]
fn xdg_dir(variable: &str, fallback_under_home: &str) -> Option<PathBuf> {
    env::var_os(variable)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| home().map(|home| home.join(fallback_under_home)))
}

/// A folder named by a Windows environment variable, such as `APPDATA`.
#[cfg(windows)]
fn known_dir(variable: &str) -> Option<PathBuf> {
    env::var_os(variable)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
}

/// The home folder: `$HOME`, or `%USERPROFILE%` on Windows. In the Mac's
/// App Sandbox this is prev's own; see [`user_home`].
pub fn home() -> Option<PathBuf> {
    let variable = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    env::var_os(variable).map(PathBuf::from)
}

/// The user's home folder, also in the Mac's App Sandbox, where `home` is
/// prev's own.
pub fn user_home() -> Option<PathBuf> {
    home().map(|home| crate::sandbox::outside_container(&home).to_path_buf())
}

/// `$XDG_CONFIG_HOME/prev`, where settings were kept before they moved
/// to `config_file`.
#[cfg(not(any(windows, target_vendor = "apple")))]
pub fn config_dir() -> Option<PathBuf> {
    xdg_dir("XDG_CONFIG_HOME", ".config").map(|dir| dir.join(APP_DIR))
}

/// `%APPDATA%\prev`, which also holds the settings file.
#[cfg(windows)]
pub fn config_dir() -> Option<PathBuf> {
    known_dir("APPDATA").map(|dir| dir.join(APP_DIR))
}

/// `$XDG_CONFIG_HOME/prev.toml`, the settings file (`prev-dev.toml` for
/// development builds).
#[cfg(not(any(windows, target_vendor = "apple")))]
pub fn config_file() -> Option<PathBuf> {
    xdg_dir("XDG_CONFIG_HOME", ".config").map(|dir| dir.join(format!("{APP_DIR}.toml")))
}

/// `%APPDATA%\prev\prev.toml` (`prev-dev` for development builds).
#[cfg(windows)]
pub fn config_file() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join(format!("{APP_DIR}.toml")))
}

/// Where prev keeps the user's data, as chosen in the settings.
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
        let data = data_dir()?;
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

/// Replaces a leading `~` with the home folder.
pub fn expand_home(path: &Path) -> PathBuf {
    match (path.strip_prefix("~"), user_home()) {
        (Ok(rest), Some(home)) => home.join(rest),
        _ => path.to_path_buf(),
    }
}

/// Writes paths under the home folder with `~`, for a readable file.
pub fn abbreviate_home(path: &Path) -> PathBuf {
    match user_home() {
        Some(home) if path.starts_with(&home) && home != Path::new("/") => {
            Path::new("~").join(path.strip_prefix(&home).unwrap_or(path))
        }
        _ => path.to_path_buf(),
    }
}

/// `$XDG_DATA_HOME/prev`, for version history and signatures.
#[cfg(not(any(windows, target_vendor = "apple")))]
pub fn data_dir() -> Option<PathBuf> {
    xdg_dir("XDG_DATA_HOME", ".local/share").map(|dir| dir.join(APP_DIR))
}

/// `$XDG_STATE_HOME/prev`, for recent files and window state.
#[cfg(not(any(windows, target_vendor = "apple")))]
pub fn state_dir() -> Option<PathBuf> {
    xdg_dir("XDG_STATE_HOME", ".local/state").map(|dir| dir.join(APP_DIR))
}

/// `$XDG_CACHE_HOME/prev`, for files made for other apps, such as pages
/// dragged out as a PDF.
#[cfg(not(any(windows, target_vendor = "apple")))]
pub fn cache_dir() -> Option<PathBuf> {
    xdg_dir("XDG_CACHE_HOME", ".cache").map(|dir| dir.join(APP_DIR))
}

/// `%APPDATA%\prev`, roaming with the user, for version history and
/// signatures.
#[cfg(windows)]
pub fn data_dir() -> Option<PathBuf> {
    config_dir()
}

/// `%LOCALAPPDATA%\prev`, kept on this computer.
#[cfg(windows)]
pub fn state_dir() -> Option<PathBuf> {
    known_dir("LOCALAPPDATA").map(|dir| dir.join(APP_DIR))
}

/// `%LOCALAPPDATA%\prev\cache`, or its like in the package's own folder, where other apps find it.
#[cfg(windows)]
pub fn cache_dir() -> Option<PathBuf> {
    let local = known_dir("LOCALAPPDATA")?;
    let local = match crate::package::family_name() {
        Some(family) => crate::package::own_local(&local, &family),
        None => local,
    };
    Some(local.join(APP_DIR).join("cache"))
}

/// `$XDG_RUNTIME_DIR/prev`, for the single instance socket. macOS has
/// no runtime folder; there it is under `$TMPDIR`, which macOS gives each
/// user; in the App Sandbox under prev's own home, as `prev --mcp`, which
/// an agent starts, may be given another `$TMPDIR` than the app.
pub fn runtime_dir() -> Option<PathBuf> {
    if crate::sandbox::active() {
        return home().map(|home| home.join("tmp").join(APP_DIR));
    }
    env::var_os("XDG_RUNTIME_DIR")
        .or_else(|| {
            cfg!(target_vendor = "apple")
                .then(|| env::var_os("TMPDIR"))
                .flatten()
        })
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .map(|dir| dir.join(APP_DIR))
}

/// `~/Library/Application Support/prev`, which holds the settings file,
/// data and state, as Mac apps keep theirs.
#[cfg(target_vendor = "apple")]
fn application_support() -> Option<PathBuf> {
    home().map(|home| home.join("Library/Application Support").join(APP_DIR))
}

/// The folder the settings file sits in; on macOS it never moved.
#[cfg(target_vendor = "apple")]
pub fn config_dir() -> Option<PathBuf> {
    application_support()
}

/// `~/Library/Application Support/prev/prev.toml`.
#[cfg(target_vendor = "apple")]
pub fn config_file() -> Option<PathBuf> {
    application_support().map(|dir| dir.join(format!("{APP_DIR}.toml")))
}

/// `~/Library/Application Support/prev`, for version history and
/// signatures.
#[cfg(target_vendor = "apple")]
pub fn data_dir() -> Option<PathBuf> {
    application_support()
}

/// `~/Library/Application Support/prev`, for recent files and window
/// state.
#[cfg(target_vendor = "apple")]
pub fn state_dir() -> Option<PathBuf> {
    application_support()
}

/// `~/Library/Caches/prev`.
#[cfg(target_vendor = "apple")]
pub fn cache_dir() -> Option<PathBuf> {
    home().map(|home| home.join("Library/Caches").join(APP_DIR))
}

/// `path` made absolute with links resolved, as `std::fs::canonicalize`
/// does, but in the form people know: on Windows without the `\\?\`
/// prefix it adds. `path` itself when it cannot be resolved.
pub fn canonical(path: &Path) -> PathBuf {
    let resolved = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    simplify(resolved)
}

#[cfg(windows)]
fn simplify(path: PathBuf) -> PathBuf {
    let text = path.to_string_lossy();
    if let Some(share) = text.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{share}"))
    } else if let Some(local) = text.strip_prefix(r"\\?\") {
        PathBuf::from(local)
    } else {
        path
    }
}

#[cfg(not(windows))]
fn simplify(path: PathBuf) -> PathBuf {
    path
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn canonical_paths_drop_the_verbatim_prefix() {
        assert_eq!(
            simplify(PathBuf::from(r"\\?\UNC\server\share\a.pdf")),
            PathBuf::from(r"\\server\share\a.pdf")
        );
        assert_eq!(
            simplify(PathBuf::from(r"\\?\C:\Users\me\a.pdf")),
            PathBuf::from(r"C:\Users\me\a.pdf")
        );
        assert_eq!(
            simplify(PathBuf::from(r"C:\a.pdf")),
            PathBuf::from(r"C:\a.pdf")
        );
    }
}
