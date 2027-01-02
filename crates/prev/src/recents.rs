//! Recent files and where each PDF was left, unless the settings turn that off.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use prev_store::recent::{self, Place, RecentStore};
use prev_store::{paths, sandbox};
use scramble_system::files::File;

use crate::device;
use crate::filetype::{self, FileKind};
use crate::original;
use crate::ui::Icon;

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

/// A file as the start window lists it.
#[derive(Debug, Clone)]
pub enum Listed {
    Here(Recent),
    /// Android and iOS give prev no path to open.
    Elsewhere(PhoneRecent),
}

impl Listed {
    pub fn path(&self) -> &Path {
        match self {
            Self::Here(recent) => &recent.path,
            Self::Elsewhere(recent) => &recent.file.path,
        }
    }

    pub fn icon(&self) -> Icon {
        match self {
            Self::Here(recent) => crate::look::kind_icon(recent.kind),
            Self::Elsewhere(recent) => recent.icon(),
        }
    }

    pub fn name(&self) -> String {
        match self {
            Self::Here(recent) => {
                let name = recent.path.file_name().unwrap_or_default();
                name.to_string_lossy().into_owned()
            }
            Self::Elsewhere(recent) => recent.name.clone(),
        }
    }

    pub fn folder(&self) -> Option<&Path> {
        match self {
            Self::Here(recent) => recent.path.parent(),
            Self::Elsewhere(_) => None,
        }
    }

    /// Where prev can open it. Waits for the disk.
    pub fn reach(&self) -> Result<PathBuf, String> {
        match self {
            Self::Here(recent) => Ok(recent.path.clone()),
            Self::Elsewhere(recent) => {
                let Some(file) = recent.regain() else {
                    forget_on_phone(recent);
                    let name = recent.name.as_str();
                    return Err(crate::fl!("phone-recent-gone", name = name));
                };
                original::take(&file).map_err(|error| error.to_string())
            }
        }
    }
}

/// The latest `count` files for the start window.
pub fn listed(count: usize) -> Vec<Listed> {
    if crate::dialog::ON_PHONE {
        let recent = latest_on_phone(count).into_iter();
        recent.map(Listed::Elsewhere).collect()
    } else {
        latest(count).into_iter().map(Listed::Here).collect()
    }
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
    if let Some(file) = original::file_of(path) {
        if !original::is_from_library(&file) {
            std::thread::spawn(move || opened_on_phone(&file));
        }
        return;
    }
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
        change(|store| store.left_at(&original::known_as(path), place));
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

/// A phone's recent file, which may have no path and then no folder to show.
#[derive(Debug, Clone)]
pub struct PhoneRecent {
    pub file: File,
    pub name: String,
    access: String,
}

impl PhoneRecent {
    /// Goes by the name, as opening the file to look may take long.
    pub fn icon(&self) -> Icon {
        let extension = Path::new(&self.name).extension().unwrap_or_default();
        let extension = extension.to_string_lossy().to_lowercase();
        let is = |kinds: &[&str]| kinds.contains(&extension.as_str());
        let said = self.file.media_type.as_deref().unwrap_or_default();
        if extension == "pdf" || said == "application/pdf" {
            Icon::PictureAsPdf
        } else if is(filetype::MARKDOWN_EXTENSIONS) || is(filetype::TEXT_EXTENSIONS) {
            Icon::Draft
        } else if is(filetype::EXTENSIONS) || said.starts_with("image/") {
            Icon::Image
        } else {
            Icon::Draft
        }
    }

    /// The file where the system has it now; `None` if it is gone. Waits for the disk.
    pub fn regain(&self) -> Option<File> {
        let path = device::regain(&self.access)?;
        let file = File {
            path,
            ..self.file.clone()
        };
        if file.path != self.file.path {
            change(|store| {
                store.moved(&self.file.path, &file.path);
                true
            });
        }
        file.open().is_ok().then_some(file)
    }
}

/// Puts a phone's file at the top of the list, if prev may open it again later. Waits for the disk.
pub fn opened_on_phone(file: &File) {
    if !remembering() {
        return;
    }
    let Some(access) = device::keep_access(file) else {
        return;
    };
    change(|store| {
        store.opened(&file.path);
        store.keep_access(&file.path, Some(access));
        store.describe(&file.path, file.name.clone(), file.media_type.clone());
        true
    });
}

/// The latest `count` files opened on a phone, without looking whether they are still there, as one may be far away.
pub fn latest_on_phone(count: usize) -> Vec<PhoneRecent> {
    let Some(store) = recent::default_path().filter(|_| remembering()) else {
        return Vec::new();
    };
    let store = RecentStore::load_from(&store);
    let listed = store.with_access().filter_map(|(path, access)| {
        let (name, media_type) = store.description(path);
        let shown = name.clone().or_else(|| {
            let name = path.file_name()?;
            Some(name.to_string_lossy().into_owned())
        })?;
        Some(PhoneRecent {
            name: shown,
            file: File {
                path: path.to_owned(),
                name,
                size: None,
                media_type,
            },
            access: access?.to_owned(),
        })
    });
    listed.take(count).collect()
}

/// Takes one of a phone's files off the list.
pub fn forget_on_phone(file: &PhoneRecent) {
    device::let_go(&file.access);
    change(|store| store.forget(&file.file.path).is_some());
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
        if crate::dialog::ON_PHONE {
            let kept = store.with_access().filter_map(|(_, access)| access);
            kept.for_each(device::let_go);
        }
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
