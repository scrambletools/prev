//! Documents prev edits in a copy, as Android gives it no path to the file: each change is saved on to the file.

use std::path::{Path, PathBuf};

use iced::Task;
use prev::original::{self, Original};
use prev_store::versions;
use scramble_system::files::{Dialog, File, Saved};

use super::{Content, Document, Message, Prev, TabId};

pub(super) struct Copy {
    /// None where the file can't take the edits.
    original: Option<Original>,
    /// Why the last edits are only in the copy.
    failed: Option<String>,
}

impl Document {
    pub(super) fn paths(&self) -> Vec<PathBuf> {
        match &self.images {
            Some(images) => images.paths().map(Path::to_owned).collect(),
            None => vec![self.path.clone()],
        }
    }

    fn writes(&self) -> u64 {
        let pdf = self.pdf.as_ref().map(|pdf| pdf.writes());
        let images = self.images.as_ref().map(|images| images.writes());
        let text = self.markdown.as_ref().map(|text| text.writes());
        pdf.or(images).or(text).unwrap_or(0)
    }

    /// Writes the edits to the copies before returning.
    fn write_now(&mut self) -> (Task<Message>, Result<(), String>) {
        if let Some(pdf) = &mut self.pdf {
            let (task, written) = pdf.flush_now();
            return (task.discard(), written);
        }
        if let Some(images) = &mut self.images {
            return (Task::none(), images.flush_now());
        }
        if let Some(text) = &mut self.markdown {
            text.flush_now();
            if text.is_unsaved() {
                let why = text.notice().unwrap_or_default().to_owned();
                return (Task::none(), Err(why));
            }
        }
        (Task::none(), Ok(()))
    }
}

impl Prev {
    /// Follows the file `path` is a copy of, if it is one.
    pub(super) fn follow_copy(&mut self, path: &Path) {
        if self.copies.contains_key(path) {
            return;
        }
        let Some(file) = original::file_of(path) else {
            return;
        };
        original::show(path, true);
        versions::know_as(path, &original::known_as(path));
        let original = original::takes_edits(&file, path)
            .then(|| Original::new(file, path).ok())
            .flatten();
        let failed = None;
        self.copies
            .insert(path.to_owned(), Copy { original, failed });
    }

    pub(super) fn takes_no_edits(&self, path: &Path) -> bool {
        self.copies
            .get(path)
            .is_some_and(|copy| copy.original.is_none())
    }

    fn document(&self, tab: TabId) -> Option<&Document> {
        match &self.tabs.get(&tab)?.content {
            Content::Document(document) => Some(document),
            Content::Start => None,
        }
    }

    /// The files `tab` shows copies of.
    pub(super) fn copied_in(&self, tab: TabId) -> Vec<PathBuf> {
        let paths = self.document(tab).map(Document::paths).unwrap_or_default();
        let copied = paths
            .into_iter()
            .filter(|path| self.copies.contains_key(path));
        copied.collect()
    }

    /// Saves the copies written since the last time on to their files.
    pub(super) fn keep_copies(&mut self) -> Task<Message> {
        if !self.one_window {
            return Task::none();
        }
        let tabs: Vec<TabId> = self.tabs.keys().copied().collect();
        let mut tasks = Vec::new();
        for tab in tabs {
            let paths = self.document(tab).map(Document::paths).unwrap_or_default();
            for path in paths {
                self.follow_copy(&path);
            }
            let writes = self.document(tab).map_or(0, Document::writes);
            let Some(shown) = self.tabs.get_mut(&tab) else {
                continue;
            };
            if std::mem::replace(&mut shown.writes, writes) == writes {
                continue;
            }
            for path in self.copied_in(tab) {
                let Some(original) = self
                    .copies
                    .get(&path)
                    .and_then(|copy| copy.original.clone())
                else {
                    continue;
                };
                let copy = path.clone();
                let saved = prev::image::editor::spawn(move || original.save(&copy));
                tasks.push(Task::perform(saved, move |saved| {
                    let failed = match saved {
                        Ok(saved) => saved.err().map(|failure| failure.to_string()),
                        Err(_) => Some(prev::fl!("export-stopped")),
                    };
                    Message::CopyKept(path.clone(), failed)
                }));
            }
        }
        Task::batch(tasks)
    }

    pub(super) fn copy_kept(&mut self, path: &Path, failed: Option<String>) {
        if let Some(copy) = self.copies.get_mut(path) {
            copy.failed = failed;
        }
    }

    /// Saves the edits of `tab` to its files before returning. False if that fails, and the tab must stay.
    pub(super) fn settle(&mut self, tab: TabId) -> (Task<Message>, bool) {
        let paths = self.copied_in(tab);
        let Some(shown) = self.tabs.get_mut(&tab).filter(|_| !paths.is_empty()) else {
            return (Task::none(), true);
        };
        let Content::Document(document) = &mut shown.content else {
            return (Task::none(), true);
        };
        let (task, written) = document.write_now();
        shown.writes = document.writes();
        let front = shown_now(document);
        let mut settled = true;
        for path in paths {
            let Some(copy) = self.copies.get_mut(&path) else {
                continue;
            };
            copy.failed = match (&written, &copy.original) {
                (Err(why), _) if path == front => Some(why.clone()),
                (_, Some(original)) => original
                    .save(&path)
                    .err()
                    .map(|failure| failure.to_string()),
                _ => None,
            };
            settled &= copy.failed.is_none();
        }
        (task, settled)
    }

    /// Saves the edits of the tabs `among` picks, and returns those whose edits are not in their files.
    pub(super) fn settle_all(
        &mut self,
        among: impl Fn(&super::tabs::Tab) -> bool,
    ) -> (Task<Message>, Vec<TabId>) {
        let tabs = self.tabs.iter().filter(|(_, tab)| among(tab));
        let tabs: Vec<TabId> = tabs.map(|(id, _)| *id).collect();
        let mut tasks = Vec::new();
        let mut failing = Vec::new();
        for tab in tabs {
            let (task, settled) = self.settle(tab);
            tasks.push(task);
            if !settled {
                failing.push(tab);
            }
        }
        (Task::batch(tasks), failing)
    }

    /// Why a file of `tab` does not hold its edits.
    pub(super) fn not_kept(&self, tab: TabId) -> Option<(PathBuf, &str)> {
        let paths = self.document(tab)?.paths().into_iter();
        let mut failed = paths.filter_map(|path| {
            let why = self.copies.get(&path)?.failed.as_deref()?;
            Some((path, why))
        });
        failed.next()
    }

    /// Lets the edits of the copy at `path` go.
    pub(super) fn discard_copy(&mut self, tab: TabId, path: &Path) -> Task<Message> {
        self.let_copy_go(path);
        if self.not_kept(tab).is_some() {
            return Task::none();
        }
        self.drop_tab(tab)
    }

    pub(super) fn let_copy_go(&mut self, path: &Path) {
        self.copies.remove(path);
        original::show(path, false);
    }

    pub(super) fn save_copy_as(path: PathBuf) -> Task<Message> {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let name = name.into_owned();
        let kind = prev::dialog::phone::media_type(&path);
        let dialog = Dialog::new(prev::fl!("phone-save-copy")).kind("", &[], &[kind]);
        Task::perform(async move { dialog.save(&name).await }, move |saved| {
            Message::CopySaved(path.clone(), saved)
        })
    }

    pub(super) fn copy_saved(&mut self, path: &Path, saved: Result<Option<Saved>, String>) {
        let Some(copy) = self.copies.get_mut(path) else {
            return;
        };
        let moved = match (saved, &copy.original) {
            (Ok(None), _) | (_, None) => return,
            (Err(error), _) => Err(error),
            (Ok(Some(saved)), Some(original)) => original
                .move_to(saved.file, path)
                .map_err(|error| error.to_string()),
        };
        copy.failed = moved.err();
    }

    /// Opens files in windows of their own, where each is another activity. Gives back those to open here.
    pub(super) fn open_elsewhere(&mut self, paths: Vec<PathBuf>, here: bool) -> Vec<PathBuf> {
        let mut groups: Vec<(bool, Vec<PathBuf>)> = Vec::new();
        let mut stay = Vec::new();
        for path in paths {
            let path = prev_store::paths::canonical(&path);
            if self.tab_showing(&path).is_some() {
                stay.push(path);
                continue;
            }
            use prev::filetype::{FileKind, detect_path};
            let image = matches!(
                detect_path(&path),
                Ok(Some(FileKind::Image(_) | FileKind::Svg))
            );
            match groups.iter_mut().find(|(images, _)| image && *images) {
                Some((_, group)) => group.push(path),
                None => groups.push((image, vec![path])),
            }
        }
        let mut groups = groups.into_iter().map(|(_, group)| group);
        if here {
            stay.extend(groups.next().into_iter().flatten());
        }
        for group in groups {
            if open_in_window(&group) {
                group.iter().for_each(|path| original::show(path, false));
            } else {
                stay.extend(group);
            }
        }
        stay
    }
}

/// Opens the files `paths` are copies of in another window.
pub(super) fn open_in_window(paths: &[PathBuf]) -> bool {
    let files: Option<Vec<File>> = paths.iter().map(|path| original::file_of(path)).collect();
    files.is_some_and(|files| prev::device::laptop::open_window(&files))
}

fn shown_now(document: &Document) -> PathBuf {
    match &document.images {
        Some(images) => images.current_path().to_owned(),
        None => document.path.clone(),
    }
}
