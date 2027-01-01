//! Revert To in the inspector: puts an earlier version of the PDF back.

use super::*;

impl PdfWindow {
    /// Lists the versions kept, while the inspector shows them.
    pub(super) fn load_versions(&self) -> Task<Message> {
        if self.inspector.is_none() {
            return Task::none();
        }
        let path = self.path.clone();
        Task::perform(
            spawn(move || {
                VersionStore::default_location()
                    .map(|store| store.list(&path))
                    .unwrap_or_default()
            }),
            |versions| Message::Versions(versions.unwrap_or_default()),
        )
    }

    /// Whether an earlier version is being put back.
    pub fn is_reverting(&self) -> bool {
        self.reverting
    }

    /// Puts back `version` of the file, after saving the edits, which are
    /// kept as a version too.
    pub(super) fn revert(&mut self, version: Version) -> Task<Message> {
        if self.reverting {
            return Task::none();
        }
        let State::Ready(viewer) = &mut self.state else {
            return Task::none();
        };
        let Some(store) = VersionStore::default_location() else {
            self.notice = Some(crate::fl!("editor-no-versions"));
            return Task::none();
        };
        self.reverting = true;
        // Closing the window then waits for this, as it does for edits.
        self.save_generation += 1;
        let keep_original = !self.original_kept;
        let (saved, reverted) = (self.path.clone(), self.path.clone());
        let task = viewer.revert(
            store.file(&self.path, &version),
            Box::new(move |bytes| write_document(&saved, bytes, keep_original)),
            Box::new(move || {
                store
                    .restore(&reverted, &version)
                    .map_err(|error| error.to_string())
            }),
        );
        self.viewer_task(task)
    }

    pub(super) fn reverted(&mut self, result: Result<(), String>) -> Task<Message> {
        self.reverting = false;
        if let Err(error) = result {
            self.notice = Some(crate::fl!("editor-revert-failed", error = error));
            return self.load_versions();
        }
        // The contents replaced are kept as a version, and those put back
        // still are one.
        self.original_kept = true;
        self.writes += 1;
        let metadata = match &self.state {
            State::Ready(viewer) if self.inspector.is_some() => {
                Task::perform(viewer.handle.metadata(), |result| {
                    Message::MetadataLoaded(result.unwrap_or_default())
                })
            }
            _ => Task::none(),
        };
        Task::batch([metadata, self.load_notes(), self.load_versions()])
    }
}
