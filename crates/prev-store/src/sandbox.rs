//! What prev keeps to open files again in the Mac's App Sandbox. Elsewhere, all of this does nothing.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use scramble_system::sandbox;
pub use scramble_system::sandbox::active;
use serde::Deserialize;

use crate::APP;

/// What gives prev access to `path` again after it quits, to be kept with the path.
pub fn bookmark(path: &Path) -> Option<String> {
    sandbox::bookmark(path).map(|bookmark| STANDARD.encode(bookmark))
}

/// Takes up the access `bookmark` keeps, until prev quits. Returns where the file is now.
pub fn regain(bookmark: &str) -> Option<PathBuf> {
    sandbox::regain(&STANDARD.decode(bookmark).ok()?)
}

/// Keeps prev's access to `folder`, which the user just chose.
pub fn keep_folder(folder: &Path) {
    if let Err(error) = sandbox::keep_folder(&APP, &folder.to_string_lossy(), folder) {
        eprintln!(
            "prev: could not keep access to {}: {error}",
            folder.display()
        );
    }
}

/// Takes up access to the folders kept, as prev starts.
pub fn regain_folders() {
    if !active() {
        return;
    }
    sandbox::regain_folders(&APP);
    let older = APP.state_dir().map(|dir| dir.join("folders.toml"));
    for bookmark in older.map(|file| older_folders(&file)).unwrap_or_default() {
        regain(&bookmark);
    }
}

/// The folders that versions up to 3.0.0 kept, in one file.
fn older_folders(file: &Path) -> Vec<String> {
    #[derive(Default, Deserialize)]
    struct Older {
        #[serde(default)]
        folders: BTreeMap<String, String>,
    }
    let older: Older = std::fs::read_to_string(file)
        .ok()
        .and_then(|text| toml::from_str(&text).ok())
        .unwrap_or_default();
    older.folders.into_values().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_from_older_versions_are_read() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("folders.toml");
        assert!(older_folders(&file).is_empty());
        let text = "[folders]\n\"/Users/me/My \\\"notes\\\"\" = \"Ym9vaw==\"\n";
        std::fs::write(&file, text).unwrap();
        assert_eq!(older_folders(&file), ["Ym9vaw=="]);
    }

    #[test]
    fn nothing_is_kept_outside_the_sandbox() {
        assert!(!active());
        assert_eq!(bookmark(Path::new("/tmp")), None);
        assert_eq!(regain("Ym9vaw=="), None);
    }
}
