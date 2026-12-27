//! Recent files and where each PDF was left, unless the settings turn that off.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use prev_store::recent::{self, Place, RecentStore};

use crate::filetype::{self, FileKind};

static REMEMBERING: AtomicBool = AtomicBool::new(true);

/// A file for the start window's list.
#[derive(Debug, Clone)]
pub struct Recent {
    pub path: PathBuf,
    pub kind: FileKind,
}

/// Sets whether files and places are remembered; turning it off forgets them.
pub fn set_remembering(remember: bool) {
    REMEMBERING.store(remember, Ordering::Relaxed);
    if !remember {
        forget();
    }
}

pub fn remembering() -> bool {
    REMEMBERING.load(Ordering::Relaxed)
}

/// Puts `path` at the top of the recent files, unless it is temporary.
pub fn opened(path: &Path) {
    if !remembering() || is_disposable(path) {
        return;
    }
    let path = path.to_path_buf();
    std::thread::spawn(move || change(|store| store.opened(&path)));
}

/// Keeps where the PDF at `path` was left. Waits for the disk, for a window that is closing.
pub fn left_at(path: &Path, place: Place) {
    if remembering() {
        change(|store| store.left_at(path, place));
    }
}

pub fn place(path: &Path) -> Option<Place> {
    if !remembering() {
        return None;
    }
    RecentStore::load_from(&recent::default_path()?).place(path)
}

/// The latest `count` files that are still there and that prev opens.
pub fn latest(count: usize) -> Vec<Recent> {
    let Some(store) = recent::default_path().filter(|_| remembering()) else {
        return Vec::new();
    };
    RecentStore::load_from(&store)
        .files()
        .filter_map(|path| {
            let kind = filetype::detect_path(path).ok()??;
            Some(Recent {
                path: path.to_path_buf(),
                kind,
            })
        })
        .take(count)
        .collect()
}

/// Forgets every file and place, and on macOS the system's list for prev.
pub fn clear() {
    forget();
    #[cfg(target_os = "macos")]
    crate::recents_macos::clear();
}

/// Forgets prev's own list.
pub fn forget() {
    change(|store| {
        let known = store.files().next().is_some();
        *store = RecentStore::default();
        known
    });
}

fn change(change: impl FnOnce(&mut RecentStore) -> bool) {
    if let Some(path) = recent::default_path()
        && let Err(error) = recent::update(&path, change)
    {
        eprintln!("prev: could not keep the recent files: {error}");
    }
}

/// Whether `path` is a temporary file, which would not be there later.
pub fn is_disposable(path: &Path) -> bool {
    [std::env::temp_dir(), crate::drag::drag_folder()]
        .into_iter()
        .any(|folder| path.starts_with(prev_store::paths::canonical(&folder)))
}
