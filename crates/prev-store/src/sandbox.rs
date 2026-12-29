//! The App Sandbox, which macOS runs the Mac App Store's prev in. There
//! prev has its own home folder, and of the user's files only those the
//! user opened in it, in a dialog, from Finder or by a drop. That access
//! ends when prev quits; [`bookmark`] keeps it for next time.
//!
//! Whether prev is sandboxed is asked at run time, so a development build
//! signed with the sandbox behaves as the store's does. Elsewhere, all of
//! this does nothing.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::{atomic, paths};

/// Whether macOS runs prev in the App Sandbox.
pub fn active() -> bool {
    cfg!(target_os = "macos") && std::env::var_os("APP_SANDBOX_CONTAINER_ID").is_some()
}

/// The user's own home folder for `home`, which is a folder inside
/// `~/Library/Containers` when prev is sandboxed.
pub(crate) fn outside_container(home: &Path) -> &Path {
    home.ancestors()
        .find(|folder| folder.ends_with("Library/Containers"))
        .and_then(|containers| containers.parent()?.parent())
        .unwrap_or(home)
}

/// What gives prev access to `path` again after it quits, to be kept
/// with the path; `None` outside the sandbox, where none is needed, and
/// for files prev has no access to itself.
pub fn bookmark(path: &Path) -> Option<String> {
    if !active() {
        return None;
    }
    platform::bookmark(path)
}

/// Takes up the access `bookmark` keeps, until prev quits. Returns where
/// the file is now, as it may have been moved or renamed.
pub fn regain(bookmark: &str) -> Option<PathBuf> {
    /// The bookmarks taken up, as each holds on to a system resource.
    static TAKEN: Mutex<BTreeMap<String, PathBuf>> = Mutex::new(BTreeMap::new());
    if !active() {
        return None;
    }
    let mut taken = TAKEN.lock().unwrap_or_else(|poison| poison.into_inner());
    if let Some(path) = taken.get(bookmark) {
        return Some(path.clone());
    }
    let path = platform::regain(bookmark)?;
    taken.insert(bookmark.to_owned(), path.clone());
    Some(path)
}

/// The folders the user gave prev for good: where it keeps signatures,
/// versions and bookmarks, and folders whose pictures documents show.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
struct Folders {
    #[serde(default)]
    folders: BTreeMap<String, String>,
}

impl Folders {
    fn load(file: &Path) -> Self {
        std::fs::read_to_string(file)
            .ok()
            .and_then(|text| toml::from_str(&text).ok())
            .unwrap_or_default()
    }

    fn save(&self, file: &Path) -> std::io::Result<()> {
        if let Some(parent) = file.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = toml::to_string(self).map_err(std::io::Error::other)?;
        atomic::write(file, text.as_bytes())
    }
}

fn folders_file() -> Option<PathBuf> {
    paths::state_dir().map(|dir| dir.join("folders.toml"))
}

/// Keeps prev's access to `folder`, which the user just chose.
pub fn keep_folder(folder: &Path) {
    let (Some(bookmark), Some(name), Some(file)) =
        (bookmark(folder), folder.to_str(), folders_file())
    else {
        return;
    };
    let mut folders = Folders::load(&file);
    folders.folders.insert(name.to_owned(), bookmark);
    if let Err(error) = folders.save(&file) {
        eprintln!("prev: could not keep access to {name}: {error}");
    }
}

/// Takes up access to the folders kept, as prev starts.
pub fn regain_folders() {
    if !active() {
        return;
    }
    let Some(file) = folders_file() else {
        return;
    };
    for bookmark in Folders::load(&file).folders.values() {
        regain(bookmark);
    }
}

#[cfg(target_os = "macos")]
mod platform {
    #![allow(unsafe_code)]

    use std::path::{Path, PathBuf};

    use objc2_foundation::{
        NSData, NSDataBase64DecodingOptions, NSDataBase64EncodingOptions, NSString, NSURL,
        NSURLBookmarkCreationOptions, NSURLBookmarkResolutionOptions,
    };

    pub fn bookmark(path: &Path) -> Option<String> {
        let url = NSURL::from_file_path(path)?;
        let data = url
            .bookmarkDataWithOptions_includingResourceValuesForKeys_relativeToURL_error(
                NSURLBookmarkCreationOptions::WithSecurityScope,
                None,
                None,
            )
            .ok()?;
        let text = data.base64EncodedStringWithOptions(NSDataBase64EncodingOptions::empty());
        Some(text.to_string())
    }

    pub fn regain(bookmark: &str) -> Option<PathBuf> {
        let data = NSData::initWithBase64EncodedString_options(
            <NSData as objc2::AllocAnyThread>::alloc(),
            &NSString::from_str(bookmark),
            NSDataBase64DecodingOptions::empty(),
        )?;
        // SAFETY: no pointer is given for whether the bookmark is stale.
        let url = unsafe {
            NSURL::URLByResolvingBookmarkData_options_relativeToURL_bookmarkDataIsStale_error(
                &data,
                NSURLBookmarkResolutionOptions::WithSecurityScope
                    | NSURLBookmarkResolutionOptions::WithoutUI,
                None,
                std::ptr::null_mut(),
            )
        }
        .ok()?;
        // SAFETY: the URL has a security scope. Access is held until prev
        // quits, once for each bookmark.
        if !unsafe { url.startAccessingSecurityScopedResource() } {
            return None;
        }
        url.to_file_path()
    }
}

#[cfg(not(target_os = "macos"))]
mod platform {
    use std::path::{Path, PathBuf};

    pub fn bookmark(_path: &Path) -> Option<String> {
        None
    }

    pub fn regain(_bookmark: &str) -> Option<PathBuf> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_users_home_is_outside_the_container() {
        assert_eq!(
            outside_container(Path::new("/Users/me/Library/Containers/run.prev/Data")),
            Path::new("/Users/me")
        );
        assert_eq!(
            outside_container(Path::new("/Users/me")),
            Path::new("/Users/me")
        );
    }

    #[test]
    fn folders_come_back_as_kept() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("state").join("folders.toml");
        assert_eq!(Folders::load(&file), Folders::default());
        let mut folders = Folders::default();
        folders
            .folders
            .insert("/Users/me/My \"notes\"".into(), "Ym9vaw==".into());
        folders.save(&file).unwrap();
        assert_eq!(Folders::load(&file), folders);
    }

    #[test]
    fn nothing_is_kept_outside_the_sandbox() {
        assert!(!active());
        assert_eq!(bookmark(Path::new("/tmp")), None);
        assert_eq!(regain("Ym9vaw=="), None);
    }
}
