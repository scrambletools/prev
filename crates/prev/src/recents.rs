//! Recent files and where each PDF was left, unless the settings turn that off.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use prev_store::recent::{self, Place, RecentStore};
use prev_store::{paths, sandbox};

use crate::filetype::{self, FileKind};

static REMEMBERING: AtomicBool = AtomicBool::new(true);

type Handler = Box<dyn Fn() + Send + Sync>;
static CHANGED: OnceLock<Handler> = OnceLock::new();

/// Calls `handler`, on any thread, whenever the list of files changed.
pub fn on_change(handler: impl Fn() + Send + Sync + 'static) {
    let _ = CHANGED.set(Box::new(handler));
}

fn changed() {
    if let Some(handler) = CHANGED.get() {
        handler();
    }
}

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
        clear();
    }
}

pub fn remembering() -> bool {
    REMEMBERING.load(Ordering::Relaxed)
}

/// Whether the file at `path`, with its links resolved, is there only for
/// a while: in the system's temporary folder, or where prev writes files
/// for dragging out.
fn passes_soon(path: &Path) -> bool {
    let shared = cfg!(unix).then(|| PathBuf::from("/tmp"));
    [
        Some(std::env::temp_dir()),
        shared,
        Some(crate::drag::folder()),
    ]
    .into_iter()
    .flatten()
    .any(|folder| path.starts_with(paths::canonical(&folder)))
}

/// Puts `path` at the top of the recent files, unless it will not last.
pub fn opened(path: &Path) {
    if !remembering() || passes_soon(path) {
        return;
    }
    let path = path.to_path_buf();
    std::thread::spawn(move || {
        let access = sandbox::bookmark(&path);
        change(|store| {
            let moved = store.opened(&path);
            store.keep_access(&path, access) || moved
        });
        changed();
    });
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
        .with_access()
        .filter_map(|(path, access)| {
            let path = access
                .and_then(sandbox::regain)
                .unwrap_or_else(|| path.to_path_buf());
            let kind = filetype::detect_path(&path).ok()??;
            // Versions before this one listed such files.
            (!passes_soon(&path)).then_some(Recent { path, kind })
        })
        .take(count)
        .collect()
}

/// Takes up access to `path` again in the Mac's App Sandbox, if it is a recent file.
pub fn regain(path: &Path) {
    let Some(store) = recent::default_path().filter(|_| sandbox::active()) else {
        return;
    };
    let store = RecentStore::load_from(&store);
    if let Some((_, Some(access))) = store.with_access().find(|(known, _)| *known == path) {
        sandbox::regain(access);
    }
}

/// Forgets every file and place.
pub fn clear() {
    change(|store| {
        let known = store.files().next().is_some();
        *store = RecentStore::default();
        known
    });
    changed();
}

fn change(change: impl FnOnce(&mut RecentStore) -> bool) {
    if let Some(path) = recent::default_path()
        && let Err(error) = recent::update(&path, change)
    {
        eprintln!("prev: could not keep the recent files: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_that_go_away_are_not_remembered() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("a.pdf");
        std::fs::write(&file, b"%PDF-1.7").unwrap();
        assert!(passes_soon(&paths::canonical(&file)));
        let dragged = crate::drag::folder().join("a.png");
        assert!(passes_soon(&paths::canonical(&dragged)));
        assert!(!passes_soon(&paths::canonical(Path::new(env!(
            "CARGO_MANIFEST_DIR"
        )))));
    }
}
