//! Undo and redo for annotation, form and page edits. Changes are undone
//! strictly in order, so the page numbers each one holds are right again
//! by the time it is undone.

use std::sync::Arc;

use prev_pdf::annotation::{Annotation, Removed, StampContent};
use prev_pdf::engine::{CropBox, RemovedPage};
use prev_pdf::geometry::{Rect, Size};
use prev_pdf::pages;
use prev_pdf::worker::{Edit, PageEdit, PageOutcome};

/// A change to the document's pages, with what undoing it needs.
#[derive(Debug, Clone)]
pub enum PageChange {
    Rotated {
        pages: Vec<usize>,
        quarter_turns: i32,
    },
    Reordered(Vec<usize>),
    Removed {
        pages: Vec<usize>,
        /// Set once the document thread has the pages, to put them back.
        removed: Option<Vec<(usize, RemovedPage)>>,
    },
    Inserted {
        at: usize,
        /// Set once the pages are in.
        count: usize,
        source: Insertion,
        /// Set once undone, to put the very same pages back on redo.
        removed: Option<Vec<(usize, RemovedPage)>>,
    },
    Cropped {
        pages: Vec<usize>,
        rect: Rect,
        /// The crop boxes the pages had, once cropped.
        before: Option<Vec<(usize, CropBox)>>,
    },
}

/// Where inserted pages come from.
#[derive(Debug, Clone)]
pub enum Insertion {
    Blank(Size),
    Document(Arc<Vec<u8>>),
}

impl PageChange {
    /// The edit that makes this change (again).
    pub fn forward(&self) -> PageEdit {
        match self {
            PageChange::Rotated {
                pages,
                quarter_turns,
            } => PageEdit::Rotate {
                pages: pages.clone(),
                quarter_turns: *quarter_turns,
            },
            PageChange::Reordered(order) => PageEdit::Reorder(order.clone()),
            PageChange::Removed { pages, .. } => PageEdit::Remove(pages.clone()),
            PageChange::Inserted {
                removed: Some(removed),
                ..
            } => PageEdit::Restore(removed.clone()),
            PageChange::Inserted { at, source, .. } => match source {
                Insertion::Blank(size) => PageEdit::InsertBlank {
                    at: *at,
                    size: *size,
                },
                Insertion::Document(bytes) => PageEdit::Insert {
                    at: *at,
                    bytes: Arc::clone(bytes),
                },
            },
            PageChange::Cropped { pages, rect, .. } => PageEdit::Crop {
                pages: pages.clone(),
                rect: *rect,
            },
        }
    }

    /// The edit that takes this change back, if the document thread has
    /// answered with what that needs.
    pub fn backward(&self) -> Option<PageEdit> {
        Some(match self {
            PageChange::Rotated {
                pages,
                quarter_turns,
            } => PageEdit::Rotate {
                pages: pages.clone(),
                quarter_turns: -*quarter_turns,
            },
            PageChange::Reordered(order) => PageEdit::Reorder(pages::inverse(order)),
            PageChange::Removed { removed, .. } => PageEdit::Restore(removed.clone()?),
            PageChange::Inserted { at, count, .. } if *count > 0 => {
                PageEdit::Remove((*at..at + count).collect())
            }
            PageChange::Inserted { .. } => return None,
            PageChange::Cropped { before, .. } => PageEdit::SetCrop(before.clone()?),
        })
    }

    /// Keeps what the document thread answered, for undoing or redoing.
    fn set_outcome(&mut self, outcome: &PageOutcome) {
        match (self, outcome) {
            (PageChange::Removed { removed, .. }, PageOutcome::Removed(pages))
            | (PageChange::Inserted { removed, .. }, PageOutcome::Removed(pages)) => {
                *removed = Some(pages.clone())
            }
            (PageChange::Inserted { count, .. }, PageOutcome::Inserted { count: added, .. }) => {
                *count = *added
            }
            // Undoing a crop answers with the crop it replaced, which is
            // the crop to redo; only the first answer is kept.
            (PageChange::Cropped { before, .. }, PageOutcome::Cropped(crops))
                if before.is_none() =>
            {
                *before = Some(crops.clone())
            }
            _ => {}
        }
    }
}

/// A step to send to the document thread.
#[derive(Debug, Clone)]
pub enum Step {
    Annotation(usize, Box<Edit>),
    Pages(PageEdit),
}

#[derive(Debug, Clone)]
pub enum Change {
    Added {
        page: usize,
        annotation: Annotation,
        content: Option<StampContent>,
        /// Set once undone, to put back the very same annotation on redo.
        removed: Option<Removed>,
    },
    Removed {
        page: usize,
        annotation: Annotation,
        removed: Option<Removed>,
    },
    Updated {
        page: usize,
        before: Box<Annotation>,
        after: Box<Annotation>,
        content_before: Option<StampContent>,
        content_after: Option<StampContent>,
    },
    Field {
        page: usize,
        id: i32,
        before: String,
        after: String,
    },
    Pages(PageChange),
}

impl Change {
    /// The step that makes this change (again).
    pub fn forward_step(&self) -> Step {
        match self {
            Change::Pages(change) => Step::Pages(change.forward()),
            Change::Added { page, .. }
            | Change::Removed { page, .. }
            | Change::Updated { page, .. }
            | Change::Field { page, .. } => Step::Annotation(*page, Box::new(self.forward())),
        }
    }

    pub fn backward_step(&self) -> Option<Step> {
        match self {
            Change::Pages(change) => change.backward().map(Step::Pages),
            Change::Added { page, .. }
            | Change::Removed { page, .. }
            | Change::Updated { page, .. }
            | Change::Field { page, .. } => {
                Some(Step::Annotation(*page, Box::new(self.backward())))
            }
        }
    }

    /// The edit that makes this change (again).
    pub fn forward(&self) -> Edit {
        match self {
            Change::Added {
                removed: Some(removed),
                ..
            } => Edit::Restore(removed.clone()),
            Change::Added {
                annotation,
                content,
                ..
            } => Edit::Add(annotation.clone(), content.clone()),
            Change::Removed { annotation, .. } => Edit::Remove(annotation.id.clone()),
            Change::Updated {
                after,
                content_after,
                ..
            } => Edit::Update((**after).clone(), content_after.clone()),
            Change::Field { id, after, .. } => Edit::SetField {
                id: *id,
                value: after.clone(),
            },
            Change::Pages(_) => unreachable!("page changes have page edits"),
        }
    }

    /// The edit that takes this change back.
    pub fn backward(&self) -> Edit {
        match self {
            Change::Added { annotation, .. } => Edit::Remove(annotation.id.clone()),
            Change::Removed {
                removed: Some(removed),
                ..
            } => Edit::Restore(removed.clone()),
            // Not back from the document thread yet: add it again instead.
            Change::Removed { annotation, .. } => Edit::Add(annotation.clone(), None),
            Change::Updated {
                before,
                content_before,
                ..
            } => Edit::Update((**before).clone(), content_before.clone()),
            Change::Field { id, before, .. } => Edit::SetField {
                id: *id,
                value: before.clone(),
            },
            Change::Pages(_) => unreachable!("page changes have page edits"),
        }
    }

    /// Keeps what a removal returned, for putting the annotation back.
    pub fn set_removed(&mut self, token: Removed) {
        match self {
            Change::Added { removed, .. } | Change::Removed { removed, .. } => {
                *removed = Some(token)
            }
            Change::Updated { .. } | Change::Field { .. } | Change::Pages(_) => {}
        }
    }
}

#[derive(Debug, Default)]
pub struct History {
    done: Vec<Record>,
    undone: Vec<Record>,
    next: u64,
}

#[derive(Debug)]
struct Record {
    entry: Entry,
    group: Option<Group>,
    change: Change,
}

/// Changes made by one gesture, such as a swipe of the eraser over several
/// strokes, which are undone and redone together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Group(u64);

/// A change in the history, by number: what its edit answers goes to it,
/// wherever it is by then, as later changes may be made before the answer
/// comes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry(u64);

impl History {
    pub fn record(&mut self, change: Change) -> Entry {
        self.push(change, None)
    }

    /// Starts a group for `record_in`.
    pub fn group(&mut self) -> Group {
        let group = Group(self.next);
        self.next += 1;
        group
    }

    /// Records a change made together with the others in `group`.
    pub fn record_in(&mut self, group: Group, change: Change) -> Entry {
        self.push(change, Some(group))
    }

    fn push(&mut self, change: Change, group: Option<Group>) -> Entry {
        let entry = Entry(self.next);
        self.next += 1;
        self.done.push(Record {
            entry,
            group,
            change,
        });
        self.undone.clear();
        entry
    }

    /// Makes `annotation` what the update `entry` led to, when a gesture
    /// goes on changing what it already changed.
    pub fn amend(&mut self, entry: Entry, annotation: &Annotation) {
        if let Some(Change::Updated { after, .. }) = self.change(entry) {
            **after = annotation.clone();
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.done.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }

    /// The steps to send to undo the last change, and the change each one
    /// undoes: one, or as many as its group has. A page change still
    /// waiting for the document thread cannot be undone yet.
    pub fn undo(&mut self) -> Vec<(Step, Entry)> {
        let group = self.done.last().and_then(|record| record.group);
        let mut steps = Vec::new();
        while let Some(record) = self.done.last()
            && (steps.is_empty() || group.is_some() && record.group == group)
            && let Some(step) = record.change.backward_step()
        {
            steps.push((step, record.entry));
            self.undone.extend(self.done.pop());
        }
        steps
    }

    pub fn redo(&mut self) -> Vec<(Step, Entry)> {
        let group = self.undone.last().and_then(|record| record.group);
        let mut steps = Vec::new();
        while let Some(record) = self.undone.last()
            && (steps.is_empty() || group.is_some() && record.group == group)
        {
            steps.push((record.change.forward_step(), record.entry));
            self.done.extend(self.undone.pop());
        }
        steps
    }

    fn change(&mut self, entry: Entry) -> Option<&mut Change> {
        self.done
            .iter_mut()
            .chain(self.undone.iter_mut())
            .find(|record| record.entry == entry)
            .map(|record| &mut record.change)
    }

    /// Stores what a page edit answered on its change.
    pub fn page_outcome(&mut self, entry: Entry, outcome: &PageOutcome) {
        if let Some(Change::Pages(change)) = self.change(entry) {
            change.set_outcome(outcome);
        }
    }

    /// Drops a change whose edit failed.
    pub fn discard(&mut self, entry: Entry) {
        self.done.retain(|record| record.entry != entry);
        self.undone.retain(|record| record.entry != entry);
    }

    /// Forgets everything, after a change that cannot be undone.
    pub fn clear(&mut self) {
        self.done.clear();
        self.undone.clear();
    }

    /// Stores a removal token on its change.
    pub fn removed(&mut self, entry: Entry, token: Removed) {
        if let Some(change) = self.change(entry) {
            change.set_removed(token);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use prev_pdf::annotation::Kind;
    use prev_pdf::geometry::Rect;

    fn square() -> Annotation {
        Annotation::new("a", Kind::Square, Rect::new(0.0, 0.0, 10.0, 10.0))
    }

    #[test]
    fn undo_and_redo_walk_the_changes() {
        let mut history = History::default();
        history.record(Change::Added {
            page: 2,
            annotation: square(),
            content: None,
            removed: None,
        });
        assert!(history.can_undo() && !history.can_redo());
        let Some((Step::Annotation(page, edit), _)) = history.undo().pop() else {
            panic!("no annotation step");
        };
        assert_eq!(page, 2);
        assert!(matches!(*edit, Edit::Remove(ref id) if id == "a"));
        let Some((Step::Annotation(_, edit), _)) = history.redo().pop() else {
            panic!("no annotation step");
        };
        assert!(matches!(*edit, Edit::Add(..)), "no token yet, so add again");
        assert!(history.can_undo() && !history.can_redo());
    }

    #[test]
    fn new_changes_clear_redo() {
        let mut history = History::default();
        let field = |value: &str| Change::Field {
            page: 0,
            id: 7,
            before: String::new(),
            after: value.into(),
        };
        history.record(field("one"));
        history.undo();
        assert!(history.can_redo());
        history.record(field("two"));
        assert!(!history.can_redo());
    }

    #[test]
    fn page_changes_wait_for_their_outcome() {
        let mut history = History::default();
        let entry = history.record(Change::Pages(PageChange::Removed {
            pages: vec![1],
            removed: None,
        }));
        assert!(history.undo().is_empty(), "nothing to put back yet");
        history.page_outcome(entry, &PageOutcome::Removed(Vec::new()));
        assert!(matches!(
            history.undo().pop(),
            Some((Step::Pages(PageEdit::Restore(_)), _))
        ));
        assert!(matches!(
            history.redo().pop(),
            Some((Step::Pages(PageEdit::Remove(ref pages)), _)) if pages == &[1]
        ));
    }

    #[test]
    fn answers_go_to_their_change_after_later_ones() {
        let mut history = History::default();
        let inserted = history.record(Change::Pages(PageChange::Inserted {
            at: 1,
            count: 0,
            source: Insertion::Blank(prev_pdf::geometry::Size::new(612.0, 792.0)),
            removed: None,
        }));
        // A second change before the insert's answer comes.
        let rotated = history.record(Change::Pages(PageChange::Rotated {
            pages: vec![0],
            quarter_turns: 1,
        }));
        history.page_outcome(inserted, &PageOutcome::Inserted { at: 1, count: 1 });
        history.page_outcome(rotated, &PageOutcome::Done);
        assert!(matches!(
            history.undo().pop(),
            Some((Step::Pages(PageEdit::Rotate { .. }), _))
        ));
        assert!(matches!(
            history.undo().pop(),
            Some((Step::Pages(PageEdit::Remove(ref pages)), _)) if pages == &[1]
        ));
    }

    #[test]
    fn a_group_undoes_and_redoes_together() {
        let mut history = History::default();
        let removal = |id: &str| Change::Removed {
            page: 0,
            annotation: Annotation::new(id, Kind::Square, Rect::new(0.0, 0.0, 10.0, 10.0)),
            removed: None,
        };
        let moved = |x: f32| square().translated(x, 0.0);
        history.record(removal("before"));
        for _ in 0..2 {
            // Two swipes in a row stay two steps.
            let group = history.group();
            let entry = history.record_in(
                group,
                Change::Updated {
                    page: 0,
                    before: Box::new(square()),
                    after: Box::new(moved(1.0)),
                    content_before: None,
                    content_after: None,
                },
            );
            history.record_in(group, removal("b"));
            history.amend(entry, &moved(2.0));
        }
        history.undo();
        let steps = history.undo();
        assert_eq!(steps.len(), 2);
        // Last change first, and the update back to where it began.
        assert!(matches!(&steps[0].0, Step::Annotation(_, edit)
            if matches!(&**edit, Edit::Add(annotation, _) if annotation.id == "b")));
        assert!(matches!(&steps[1].0, Step::Annotation(_, edit)
            if matches!(&**edit, Edit::Update(annotation, _) if *annotation == square())));
        let steps = history.redo();
        assert_eq!(steps.len(), 2);
        assert!(matches!(&steps[0].0, Step::Annotation(_, edit)
            if matches!(&**edit, Edit::Update(annotation, _) if *annotation == moved(2.0))));
        history.undo();
        assert_eq!(history.undo().len(), 1, "the change before is its own");
        assert!(!history.can_undo());
    }

    #[test]
    fn reorders_undo_with_the_inverse() {
        let order = pages::moved_order(4, &[0], 4);
        let change = PageChange::Reordered(order.clone());
        let Some(PageEdit::Reorder(back)) = change.backward() else {
            panic!("no reorder");
        };
        assert_eq!(back, pages::inverse(&order));
    }
}
