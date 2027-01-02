//! Editing a file's text: saving a moment after the typing stops, and keeping the original for Revert To.

use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use iced::widget::text_editor::Position;
use iced::widget::{container, space};
use iced::{Center, Element, Fill, Font};
use prev_store::versions::VersionStore;

use crate::ui::source_editor::{Mode, SourceEditor};
use crate::ui::{self, Type, style};

/// How long after the last change the file is saved.
pub const SAVE_DELAY: Duration = Duration::from_millis(1000);
/// How long after the last change the preview loads new pictures.
pub const PREVIEW_DELAY: Duration = Duration::from_millis(300);
/// Larger files are not opened as text.
pub const LARGEST: u64 = 32 * 1024 * 1024;

/// How text looks and is edited, from Settings.
#[derive(Debug, Clone, PartialEq)]
pub struct Editing {
    /// A fixed width font, for raw text: the source, text files and code.
    pub font: Font,
    /// The font Markdown is shown in.
    pub document: Font,
    pub vim: bool,
    /// The source's share of the width beside the document that a window opens with.
    pub share: f32,
}

impl Default for Editing {
    fn default() -> Self {
        Self {
            font: Font::MONOSPACE,
            document: crate::ui::font::TEXT,
            vim: false,
            share: 0.5,
        }
    }
}

/// Writes the file's text one save at a time, never an older text over a newer one.
#[derive(Debug, Clone, Default)]
pub struct Writer(Arc<Mutex<u64>>);

impl Writer {
    /// Writes `text` unless `revision` or a later one is already written.
    pub fn write(&self, path: &Path, text: &str, revision: u64, keep: bool) -> Result<(), String> {
        let mut newest = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if *newest >= revision {
            return Ok(());
        }
        write_text(path, text, keep)?;
        *newest = revision;
        Ok(())
    }

    /// Runs `restore` with no save in between, then drops saves up to `revision`.
    pub fn restoring<T>(&self, revision: u64, restore: impl FnOnce() -> T) -> T {
        let mut newest = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        *newest = (*newest).max(revision);
        restore()
    }
}

/// Writes `text` to `path` in one step, first keeping the old file for Revert To when `keep`.
pub fn write_text(path: &Path, text: &str, keep: bool) -> Result<(), String> {
    if keep
        && path.exists()
        && let Some(store) = VersionStore::default_location()
    {
        store
            .keep(path)
            .map_err(|error| crate::fl!("editor-keep-failed", error = error.to_string()))?;
    }
    prev_store::atomic::write(path, &crate::encoding::for_file(path, text))
        .map_err(|error| crate::fl!("editor-save-failed", error = error.to_string()))
}

/// The file's text being edited, and where saving it stands.
pub struct Source {
    pub editor: SourceEditor,
    pub writer: Writer,
    /// The editor's revision the file has.
    saved: u64,
    /// The newest revision a save was started for.
    saving: Option<u64>,
    /// The last save failed; the next change tries again.
    failed: bool,
    /// Counts the saves started.
    saves: u64,
    /// The file was read while a save could change it, so it is read again after the save.
    read_early: bool,
    /// The text prev last wrote, to tell its own writes from changes made elsewhere.
    pub written: Option<String>,
    /// The file as it was is kept for Revert To.
    pub kept: bool,
    changed_at: Instant,
    /// The pictures the text names have not been loaded since it last changed.
    pub behind: bool,
    /// What vim last said, such as a search that found nothing, shown until the next key.
    pub said: Option<String>,
    /// Matches of the search, found for the revision and query in `matched`.
    matches: Vec<(Position, Position)>,
    matched: Option<(u64, String)>,
}

pub enum Early {
    No,
    ReadAgain,
    UntilSaved,
}

impl Source {
    pub fn new(text: &str, vim: bool) -> Self {
        let mut editor = SourceEditor::new(text);
        editor.set_vim(vim);
        Self {
            saved: editor.revision(),
            editor,
            writer: Writer::default(),
            saving: None,
            failed: false,
            saves: 0,
            read_early: false,
            written: None,
            kept: false,
            changed_at: Instant::now(),
            behind: false,
            said: None,
            matches: Vec::new(),
            matched: None,
        }
    }

    pub fn unsaved(&self) -> bool {
        self.editor.revision() != self.saved
    }

    pub fn saves(&self) -> u64 {
        self.saves
    }

    /// Whether a text read since `saves` may be older than the save that came after it.
    pub fn is_early(&mut self, saves: u64) -> Early {
        if self.saving.is_some() {
            self.read_early = true;
            Early::UntilSaved
        } else if self.saves != saves {
            Early::ReadAgain
        } else {
            Early::No
        }
    }

    pub fn take_read_early(&mut self) -> bool {
        self.saving.is_none() && std::mem::take(&mut self.read_early)
    }

    /// Takes in the file's text read again, which matches the editor's.
    pub fn reload(&mut self, text: &str) {
        self.editor.reload(text);
        self.saved = self.editor.revision();
        self.saving = None;
        self.matched = None;
    }

    pub fn changed(&mut self) {
        self.changed_at = Instant::now();
        self.behind = true;
        self.failed = false;
    }

    /// How long until the next save or catching up is due, if any waits.
    pub fn wait(&self) -> Option<Duration> {
        let since = self.changed_at.elapsed();
        let mut wait: Option<Duration> = None;
        // Past this delay the pictures load the next time the document is drawn.
        if self.behind && since < PREVIEW_DELAY {
            wait = Some(PREVIEW_DELAY - since);
        }
        if self.save_due_in().is_some() {
            let save = SAVE_DELAY.saturating_sub(since);
            wait = Some(wait.map_or(save, |wait| wait.min(save)));
        }
        wait
    }

    /// Whether the pictures the text names are due to load now.
    pub fn catch_up_due(&self) -> bool {
        self.behind && self.changed_at.elapsed() >= PREVIEW_DELAY
    }

    pub fn save_due(&self) -> bool {
        self.save_due_in().is_some_and(|wait| wait.is_zero())
    }

    fn save_due_in(&self) -> Option<Duration> {
        let revision = self.editor.revision();
        (self.unsaved() && !self.failed && self.saving != Some(revision))
            .then(|| SAVE_DELAY.saturating_sub(self.changed_at.elapsed()))
    }

    /// Starts a save, returning the text, its revision, and whether to keep the original first.
    pub fn start_save(&mut self) -> (String, u64, bool) {
        let text = self.editor.text();
        let revision = self.editor.revision();
        self.saving = Some(revision);
        self.saves += 1;
        self.written = Some(text.clone());
        (text, revision, !self.kept)
    }

    pub fn saved(&mut self, revision: u64, result: &Result<(), String>) {
        if self.saving == Some(revision) {
            self.saving = None;
        }
        match result {
            Ok(()) => {
                self.saved = self.saved.max(revision);
                self.kept = true;
            }
            Err(_) => self.failed = true,
        }
    }

    /// The matches of `query`, found again only when the text or the query changed.
    pub fn matches(&mut self, query: &str) -> &[(Position, Position)] {
        let revision = self.editor.revision();
        let current = self
            .matched
            .as_ref()
            .is_some_and(|(at, found)| *at == revision && found == query);
        if !current {
            self.matches = if query.trim().is_empty() {
                Vec::new()
            } else {
                (0..self.editor.line_count())
                    .flat_map(|line| {
                        super::find::find_all(&self.editor.line(line), query)
                            .into_iter()
                            .map(move |range| {
                                (position(line, range.start), position(line, range.end))
                            })
                    })
                    .collect()
            };
            self.matched = Some((revision, query.to_owned()));
        }
        &self.matches
    }

    /// The first match at or after the cursor, going round to the start.
    pub fn match_from_cursor(&mut self, query: &str) -> Option<usize> {
        let (line, _) = self.editor.cursor();
        let line = line - 1;
        let matches = self.matches(query);
        if matches.is_empty() {
            return None;
        }
        Some(
            matches
                .iter()
                .position(|(start, _)| start.line >= line)
                .unwrap_or(0),
        )
    }

    /// Selects match `index`, which the editor scrolls to.
    pub fn select_match(&mut self, query: &str, index: usize) {
        if let Some(&(start, end)) = self.matches(query).get(index) {
            self.editor.select(start, end);
        }
    }

    /// The line under the editor: vim's mode, its `:` line or what it said, and where the cursor is.
    pub fn status_line<'a, Message: 'a>(&self) -> Element<'a, Message> {
        let _fixed = ui::dir::fixed();
        let (line, column) = self.editor.cursor();
        let place = crate::fl!("editor-position", line = line, column = column);
        let vim = self.editor.vim().map(|vim| {
            if let Some(prompt) = vim.prompt {
                return prompt;
            }
            if let Some(said) = &self.said {
                return said.clone();
            }
            let mode = match vim.mode {
                Mode::Normal => crate::fl!("editor-vim-normal"),
                Mode::Insert => crate::fl!("editor-vim-insert"),
                Mode::Visual => crate::fl!("editor-vim-visual"),
                Mode::VisualLine => crate::fl!("editor-vim-visual-line"),
            };
            if vim.pending.is_empty() {
                mode
            } else {
                format!("{mode}  {}", vim.pending)
            }
        });
        container(
            crate::row![
                ui::styled(vim.unwrap_or_default(), Type::LabelMedium)
                    .style(style::on_surface_variant)
                    .font(Font::MONOSPACE),
                space::horizontal(),
                ui::styled(place, Type::LabelMedium).style(style::on_surface_variant),
            ]
            .align_y(Center),
        )
        .width(Fill)
        .padding([4, 16])
        .style(style::surface)
        .into()
    }
}

fn position(line: usize, column: usize) -> Position {
    Position { line, column }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_wait_for_the_typing_to_stop() {
        let mut source = Source::new("one\ntwo", false);
        assert_eq!(source.wait(), None);
        source
            .editor
            .update(crate::ui::source_editor::Message::Action(
                iced::widget::text_editor::Action::Edit(iced::widget::text_editor::Edit::Insert(
                    'x',
                )),
            ));
        source.changed();
        assert!(source.unsaved());
        assert!(source.wait().is_some_and(|wait| wait <= PREVIEW_DELAY));
        assert!(!source.save_due());
        let (text, revision, keep) = source.start_save();
        assert_eq!(text, "xone\ntwo");
        assert!(keep);
        // A save under way is not started again.
        assert!(source.save_due_in().is_none());
        source.saved(revision, &Ok(()));
        assert!(!source.unsaved());
        assert!(source.kept);
    }

    #[test]
    fn a_failed_save_waits_for_the_next_change() {
        let mut source = Source::new("a", false);
        source
            .editor
            .update(crate::ui::source_editor::Message::Tab { back: false });
        source.changed();
        let (_, revision, _) = source.start_save();
        source.saved(revision, &Err("disk full".to_owned()));
        assert!(source.unsaved());
        assert!(source.save_due_in().is_none());
        source.changed();
        assert!(source.save_due_in().is_some());
    }

    #[test]
    fn matches_follow_the_text() {
        let mut source = Source::new("Alpha beta\nalpha", false);
        assert_eq!(source.matches("alpha").len(), 2);
        assert_eq!(source.matches("beta"), &[(position(0, 6), position(0, 10))]);
        assert!(source.matches("  ").is_empty());
        source.reload("gamma");
        assert!(source.matches("beta").is_empty());
    }

    #[test]
    fn writes_keep_the_newest_text() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("notes.txt");
        let writer = Writer::default();
        writer.write(&path, "second", 2, false).unwrap();
        writer.write(&path, "first", 1, false).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "second");
        writer.restoring(5, || std::fs::write(&path, "restored").unwrap());
        writer.write(&path, "stale", 4, false).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "restored");
    }
}
