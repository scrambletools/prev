//! Files opened lately, newest first, and where each PDF was left, in
//! `$XDG_STATE_HOME/prev/recent.toml`.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::{APP, atomic};

const FILES_MAX: usize = 200;

/// Where a PDF was left and how it was shown.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Place {
    /// Zero-based page index.
    pub page: usize,
    /// The view's top left corner, in points from the page's.
    pub x: f32,
    pub y: f32,
    pub layout: Layout,
    pub fit: Fit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Layout {
    Continuous,
    SinglePage,
    TwoPages,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Fit {
    Width,
    Page,
    Zoom(f32),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct RecentFile {
    path: PathBuf,
    /// What lets prev open it again in the Mac's App Sandbox.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    access: Option<String>,
    /// The file's name, where its path does not end with it, as on Android.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    /// Such as `image/heic`, as the system has it.
    #[serde(
        default,
        rename = "media-type",
        skip_serializing_if = "Option::is_none"
    )]
    media_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    place: Option<Place>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct RecentStore {
    #[serde(default, rename = "file")]
    files: Vec<RecentFile>,
}

pub fn default_path() -> Option<PathBuf> {
    APP.state_dir().map(|dir| dir.join("recent.toml"))
}

/// Changes the store at `path`, one change at a time, writing it only when `change` says it did.
pub fn update(path: &Path, change: impl FnOnce(&mut RecentStore) -> bool) -> io::Result<()> {
    static TURN: Mutex<()> = Mutex::new(());
    let _turn = TURN.lock().unwrap_or_else(|poison| poison.into_inner());
    let mut store = RecentStore::load_from(path);
    if change(&mut store) {
        store.save_to(path)?;
    }
    Ok(())
}

impl RecentStore {
    /// A missing or unreadable file yields an empty store.
    pub fn load_from(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|text| toml::from_str(&text).ok())
            .unwrap_or_default()
    }

    fn save_to(&self, path: &Path) -> io::Result<()> {
        let text = toml::to_string(self).map_err(io::Error::other)?;
        atomic::write_in_folder(path, text.as_bytes())
    }

    pub fn files(&self) -> impl Iterator<Item = &Path> {
        self.files.iter().map(|file| file.path.as_path())
    }

    /// Every file with what lets prev open it again; see `sandbox`.
    pub fn with_access(&self) -> impl Iterator<Item = (&Path, Option<&str>)> {
        self.files
            .iter()
            .map(|file| (file.path.as_path(), file.access.as_deref()))
    }

    /// Keeps what lets prev open `path` again, if it is listed. Returns whether that changed anything.
    pub fn keep_access(&mut self, path: &Path, access: Option<String>) -> bool {
        match self.files.iter_mut().find(|file| file.path == path) {
            Some(file) if access.is_some() && file.access != access => {
                file.access = access;
                true
            }
            _ => false,
        }
    }

    /// Keeps the name and the media type of `path`, if it is listed.
    pub fn describe(&mut self, path: &Path, name: Option<String>, media_type: Option<String>) {
        if let Some(file) = self.files.iter_mut().find(|file| file.path == path) {
            (file.name, file.media_type) = (name, media_type);
        }
    }

    /// The name and the media type kept for `path`.
    pub fn description(&self, path: &Path) -> (Option<String>, Option<String>) {
        let file = self.files.iter().find(|file| file.path == path);
        file.map_or((None, None), |file| {
            (file.name.clone(), file.media_type.clone())
        })
    }

    /// The system has the file at `from` at `to` now.
    pub fn moved(&mut self, from: &Path, to: &Path) {
        self.files.retain(|file| file.path != to);
        if let Some(file) = self.files.iter_mut().find(|file| file.path == from) {
            file.path = to.to_owned();
        }
    }

    /// Takes `path` off the list. Returns what let prev open it again.
    pub fn forget(&mut self, path: &Path) -> Option<String> {
        let at = self.files.iter().position(|file| file.path == path)?;
        self.files.remove(at).access
    }

    pub fn place(&self, path: &Path) -> Option<Place> {
        self.files.iter().find(|file| file.path == path)?.place
    }

    /// Puts `path` first. Returns whether that changed anything.
    pub fn opened(&mut self, path: &Path) -> bool {
        // TOML holds only UTF-8, and one such path would keep the rest from being written.
        if path.to_str().is_none() {
            return false;
        }
        let file = match self.files.iter().position(|file| file.path == path) {
            Some(0) => return false,
            Some(index) => self.files.remove(index),
            None => RecentFile {
                path: path.to_path_buf(),
                access: None,
                name: None,
                media_type: None,
                place: None,
            },
        };
        self.files.insert(0, file);
        self.files.truncate(FILES_MAX);
        true
    }

    /// Keeps where `path` was left, if it is listed. Returns whether that changed anything.
    pub fn left_at(&mut self, path: &Path, place: Place) -> bool {
        match self.files.iter_mut().find(|file| file.path == path) {
            Some(file) if file.place != Some(place) => {
                file.place = Some(place);
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(page: usize, fit: Fit) -> Place {
        Place {
            page,
            x: -9.0,
            y: 120.5,
            layout: Layout::TwoPages,
            fit,
        }
    }

    fn listed(store: &RecentStore) -> Vec<&str> {
        store.files().filter_map(Path::to_str).collect()
    }

    #[test]
    fn the_latest_file_comes_first_and_keeps_its_place() {
        let mut store = RecentStore::default();
        assert!(store.opened(Path::new("/a.pdf")));
        assert!(store.left_at(Path::new("/a.pdf"), place(3, Fit::Width)));
        assert!(!store.left_at(Path::new("/a.pdf"), place(3, Fit::Width)));
        assert!(store.opened(Path::new("/b.pdf")));
        assert!(store.opened(Path::new("/a.pdf")));
        assert!(!store.opened(Path::new("/a.pdf")));
        assert_eq!(listed(&store), ["/a.pdf", "/b.pdf"]);
        assert_eq!(store.place(Path::new("/a.pdf")), Some(place(3, Fit::Width)));
        assert_eq!(store.place(Path::new("/b.pdf")), None);
    }

    #[test]
    fn access_stays_with_its_file() {
        let mut store = RecentStore::default();
        store.opened(Path::new("/a.pdf"));
        assert!(!store.keep_access(Path::new("/a.pdf"), None));
        assert!(store.keep_access(Path::new("/a.pdf"), Some("Ym9vaw==".into())));
        assert!(!store.keep_access(Path::new("/b.pdf"), Some("Ym9vaw==".into())));
        store.opened(Path::new("/b.pdf"));
        store.opened(Path::new("/a.pdf"));
        let text = toml::to_string(&store).unwrap();
        let store: RecentStore = toml::from_str(&text).unwrap();
        let kept: Vec<_> = store.with_access().collect();
        assert_eq!(
            kept,
            [
                (Path::new("/a.pdf"), Some("Ym9vaw==")),
                (Path::new("/b.pdf"), None)
            ]
        );
    }

    #[test]
    fn a_forgotten_file_stays_forgotten() {
        let mut store = RecentStore::default();
        assert!(!store.left_at(Path::new("/a.pdf"), place(1, Fit::Page)));
        assert_eq!(store, RecentStore::default());
    }

    #[test]
    fn old_files_drop_off_the_end() {
        let mut store = RecentStore::default();
        for number in 0..FILES_MAX + 1 {
            store.opened(Path::new(&format!("/{number}.pdf")));
        }
        assert_eq!(store.files().count(), FILES_MAX);
        assert!(!listed(&store).contains(&"/0.pdf"));
    }

    #[test]
    fn round_trip_and_tolerates_bad_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state/recent.toml");
        assert_eq!(RecentStore::load_from(&path), RecentStore::default());
        let mut kept = RecentStore::default();
        for (name, fit) in [
            ("/c.pdf", Fit::Width),
            ("/b.pdf", Fit::Zoom(1.25)),
            ("/a.pdf", Fit::Page),
        ] {
            kept.opened(Path::new(name));
            kept.left_at(Path::new(name), place(7, fit));
        }
        kept.opened(Path::new("/plain.txt"));
        update(&path, |store| {
            *store = kept.clone();
            true
        })
        .unwrap();
        assert_eq!(RecentStore::load_from(&path), kept);
        std::fs::write(&path, "not toml [").unwrap();
        assert_eq!(RecentStore::load_from(&path), RecentStore::default());
    }
}
