//! The erasers in the viewer: a swipe erases ink on every page it passes
//! over, shows it as it goes, and is one step of Undo.

use std::collections::HashMap;

use iced::Task;
use prev_pdf::annotation::Annotation;
use prev_pdf::worker::{Edit, PageMarkup};

use super::editing::{Drag, Sent};
use super::{PdfMessage, PdfViewer};
use crate::pdf::eraser::{self, Erased};
use crate::pdf::history::{Change, Entry, Group};
use crate::pdf::markup::{self, Eraser, Tool};

/// The least the circle shows and erases, in logical pixels across, so a
/// small one stays usable on a page zoomed far out.
const SMALLEST: f32 = 8.0;

/// An annotation, by its page and id.
type Key = (usize, String);

/// The eraser on its way over the pages with the button held.
#[derive(Debug, Clone)]
pub(super) struct Swipe {
    eraser: Eraser,
    /// Where the pointer was last, in document space.
    last: (f32, f32),
    /// How far around the pointer it erases, in page points.
    reach: f32,
    group: Group,
    /// The change recorded for each annotation cut so far, which further
    /// cuts add to.
    cuts: HashMap<Key, Entry>,
}

/// Annotations as the erasers left them, until the document thread has
/// answered for all of it. Its answers show a page as it was some cuts ago.
#[derive(Debug, Default)]
pub(super) struct Erasing(HashMap<Key, Pending>);

#[derive(Debug)]
struct Pending {
    /// What is left of it, if anything.
    left: Option<Annotation>,
    /// Edits sent and not answered yet.
    sent: usize,
    /// Whether `left` is newer than what was sent. While an edit is on its
    /// way further cuts wait, so they do not pile up on a slow page.
    unsent: bool,
}

impl Erasing {
    /// Forgets everything, when page numbers change.
    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// Brings a page the document thread answered with up to date.
    pub fn apply(&self, page: usize, markup: &mut PageMarkup) {
        for ((_, id), pending) in self.0.iter().filter(|((at, _), _)| *at == page) {
            show(markup, id, pending.left.as_ref());
        }
    }
}

/// Puts what is left of an annotation in its place.
fn show(markup: &mut PageMarkup, id: &str, left: Option<&Annotation>) {
    let annotations = &mut markup.annotations;
    match left {
        Some(left) => {
            if let Some(annotation) = annotations.iter_mut().find(|found| found.id == id) {
                *annotation = left.clone();
            }
        }
        None => annotations.retain(|found| found.id != id),
    }
}

impl PdfViewer {
    /// The circle eraser's radius in page points, when it is the tool.
    pub fn eraser_radius(&self) -> Option<f32> {
        (self.edit.tool == Tool::Eraser(Eraser::Circle)).then(|| {
            self.edit
                .eraser_size
                .max(SMALLEST * self.points_per_pixel())
                / 2.0
        })
    }

    /// Whether the eraser is held down.
    pub fn is_erasing(&self) -> bool {
        matches!(self.edit.drag, Some(Drag::Erase(_)))
    }

    pub(super) fn start_erasing(&mut self, eraser: Eraser, x: f32, y: f32) -> Task<PdfMessage> {
        let before = self.finish_erasing();
        let reach = self
            .eraser_radius()
            .unwrap_or_else(|| markup::HIT_SLOP * self.points_per_pixel().max(1.0));
        self.edit.selected = None;
        self.edit.drag = Some(Drag::Erase(Swipe {
            eraser,
            last: (x, y),
            reach,
            group: self.edit.history.group(),
            cuts: HashMap::new(),
        }));
        Task::batch([before, self.erase_to(x, y)])
    }

    /// Erases from where the pointer was last to `x`, `y` in document
    /// space, so a quick swipe misses nothing between two positions.
    pub(super) fn erase_to(&mut self, x: f32, y: f32) -> Task<PdfMessage> {
        let Some(Drag::Erase(swipe)) = &mut self.edit.drag else {
            return Task::none();
        };
        let from = std::mem::replace(&mut swipe.last, (x, y));
        let (eraser, reach) = (swipe.eraser, swipe.reach);
        let mut cuts: Vec<(usize, Annotation, Erased)> = Vec::new();
        for page in self.layout.visible_pages(&self.view) {
            let (Some(markup), Some(a), Some(b)) = (
                self.markup.get(&page),
                self.layout.to_page(page, from.0, from.1),
                self.layout.to_page(page, x, y),
            ) else {
                continue;
            };
            cuts.extend(markup.annotations.iter().filter_map(|annotation| {
                let erased = eraser::erase(annotation, eraser, a, b, reach)?;
                Some((page, annotation.clone(), erased))
            }));
        }
        Task::batch(
            cuts.into_iter()
                .map(|(page, before, erased)| self.cut(page, before, erased))
                .collect::<Vec<_>>(),
        )
    }

    /// Records one cut of the swipe, shows it and sends it.
    fn cut(&mut self, page: usize, before: Annotation, erased: Erased) -> Task<PdfMessage> {
        let Some(Drag::Erase(swipe)) = &mut self.edit.drag else {
            return Task::none();
        };
        let key: Key = (page, before.id.clone());
        let history = &mut self.edit.history;
        let left = match erased {
            Erased::Part(left) => {
                match swipe.cuts.get(&key) {
                    Some(entry) => history.amend(*entry, &left),
                    None => {
                        let change = Change::Updated {
                            page,
                            before: Box::new(before),
                            after: left.clone(),
                            content_before: None,
                            content_after: None,
                        };
                        let entry = history.record_in(swipe.group, change);
                        swipe.cuts.insert(key.clone(), entry);
                    }
                }
                Some(*left)
            }
            Erased::All => {
                let change = Change::Removed {
                    page,
                    annotation: before,
                    removed: None,
                };
                let entry = history.record_in(swipe.group, change);
                swipe.cuts.insert(key.clone(), entry);
                None
            }
        };
        if let Some(markup) = self.markup.get_mut(&page) {
            show(markup, &key.1, left.as_ref());
        }
        let removed = left.is_none();
        let pending = self
            .edit
            .erasing
            .0
            .entry(key.clone())
            .or_insert_with(|| Pending {
                left: None,
                sent: 0,
                unsent: false,
            });
        pending.left = left;
        pending.unsent = true;
        // Nothing follows a removal, so it need not wait.
        if removed || pending.sent == 0 {
            let entry = self.erase_entry(&key);
            self.send_erased(key, entry)
        } else {
            Task::none()
        }
    }

    /// The change the swipe under way recorded for an annotation.
    fn erase_entry(&self, key: &Key) -> Option<Entry> {
        match &self.edit.drag {
            Some(Drag::Erase(swipe)) => swipe.cuts.get(key).copied(),
            _ => None,
        }
    }

    /// Sends an annotation as it is now to the document thread. The answer
    /// to a removal goes to its change, `entry`, to undo it with.
    fn send_erased(&mut self, key: Key, entry: Option<Entry>) -> Task<PdfMessage> {
        let Some(pending) = self.edit.erasing.0.get_mut(&key) else {
            return Task::none();
        };
        pending.sent += 1;
        pending.unsent = false;
        let edit = match &pending.left {
            Some(left) => Edit::Update(left.clone(), None),
            None => Edit::Remove(key.1.clone()),
        };
        let page = key.0;
        self.send(page, edit, Sent::erased(page, entry, key.1))
    }

    /// Takes the answer to an erasing edit of annotation `id`, and sends
    /// the cuts made since.
    pub(super) fn erase_answered(&mut self, page: usize, id: String) -> Task<PdfMessage> {
        let key = (page, id);
        let Some(pending) = self.edit.erasing.0.get_mut(&key) else {
            return Task::none();
        };
        pending.sent = pending.sent.saturating_sub(1);
        if pending.sent > 0 {
            return Task::none();
        }
        if pending.unsent {
            return self.send_erased(key, None);
        }
        self.edit.erasing.0.remove(&key);
        Task::none()
    }

    /// Drops a cut the document thread could not make, and asks for the
    /// page as it is.
    pub(super) fn erase_failed(
        &mut self,
        page: usize,
        id: String,
        entry: Option<Entry>,
    ) -> Task<PdfMessage> {
        if let Some(entry) = entry {
            self.edit.history.discard(entry);
        }
        self.edit.erasing.0.remove(&(page, id));
        self.markup.remove(&page);
        self.markup_requested.remove(&page);
        self.ensure_markup(page)
    }

    /// Ends the swipe and sends what it still has to, before anything else
    /// changes the document.
    pub(super) fn finish_erasing(&mut self) -> Task<PdfMessage> {
        if self.is_erasing() {
            self.edit.drag = None;
        }
        let unsent: Vec<Key> = self
            .edit
            .erasing
            .0
            .iter()
            .filter(|(_, pending)| pending.unsent)
            .map(|(key, _)| key.clone())
            .collect();
        Task::batch(
            unsent
                .into_iter()
                .map(|key| self.send_erased(key, None))
                .collect::<Vec<_>>(),
        )
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    use std::path::Path;
    use std::sync::Arc;

    use iced::futures::{StreamExt, executor::block_on, stream};
    use iced_runtime::Action;
    use prev_pdf::annotation::{Kind, new_id};
    use prev_pdf::geometry::{Point, Rect};
    use prev_pdf::pdfium_engine::PdfiumEngine;
    use prev_pdf::worker::{DocumentHandle, Opened, RenderPool};

    use crate::pdf::viewer::editing::{AgentEdit, EditMessage};

    /// Two blank letter pages.
    pub(in crate::pdf::viewer) fn blank_pdf() -> Vec<u8> {
        let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>";
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
            page,
            page,
        ];
        let mut pdf = String::from("%PDF-1.7\n");
        let mut table = String::from("xref\n0 5\n0000000000 65535 f \n");
        for (index, object) in objects.iter().enumerate() {
            table += &format!("{:010} 00000 n \n", pdf.len());
            pdf += &format!("{} 0 obj\n{object}\nendobj\n", index + 1);
        }
        let start = pdf.len();
        pdf += &format!("{table}trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n");
        pdf.into_bytes()
    }

    pub(in crate::pdf::viewer) fn open(path: &Path) -> PdfViewer {
        let (handle, opened) = DocumentHandle::open(Arc::new(PdfiumEngine), path.to_owned());
        let Ok(Ok(Opened::Ready(info))) = block_on(opened) else {
            panic!("not opened");
        };
        let mut viewer = PdfViewer::new(handle, info, RenderPool::new(1));
        let task = viewer.schedule();
        settle(&mut viewer, vec![task]);
        viewer
    }

    /// Runs tasks, and those their answers lead to, until none are left.
    pub(in crate::pdf::viewer) fn settle(viewer: &mut PdfViewer, tasks: Vec<Task<PdfMessage>>) {
        let mut running = stream::SelectAll::new();
        running.extend(
            tasks
                .into_iter()
                .filter_map(iced_runtime::task::into_stream),
        );
        while let Some(action) = block_on(running.next()) {
            if let Action::Output(message) = action {
                running.extend(iced_runtime::task::into_stream(viewer.update(message)));
            }
        }
    }

    fn send(viewer: &mut PdfViewer, message: EditMessage) {
        let task = viewer.update(PdfMessage::Editing(message));
        settle(viewer, vec![task]);
    }

    pub(in crate::pdf::viewer) fn draw(
        viewer: &mut PdfViewer,
        page: usize,
        strokes: Vec<Vec<Point>>,
    ) {
        let points: Vec<Point> = strokes.iter().flatten().copied().collect();
        let annotation = Annotation::new(new_id(), Kind::Ink(strokes), markup::bounds(&points));
        let add = AgentEdit::Add { page, annotation };
        send(viewer, EditMessage::Agent(Box::new(add)));
    }

    /// Presses, moves and lets go at points of a page, faster than the
    /// document thread answers.
    fn swipe(viewer: &mut PdfViewer, eraser: Eraser, path: &[(usize, Point)]) {
        send(viewer, EditMessage::SetTool(Tool::Eraser(eraser)));
        let mut tasks = Vec::new();
        for (index, (page, point)) in path.iter().enumerate() {
            let (x, y) = viewer.layout.to_document(*page, *point).unwrap();
            tasks.push(viewer.update(if index == 0 {
                PdfMessage::Press { x, y, clicks: 1 }
            } else {
                PdfMessage::Drag { x, y }
            }));
            if index == path.len() - 1 {
                tasks.push(viewer.update(PdfMessage::Release { x, y }));
            }
        }
        settle(viewer, tasks);
        assert!(!viewer.is_erasing());
        assert!(viewer.edit.erasing.0.is_empty(), "all of it answered");
    }

    /// The strokes of each ink annotation, as the document has them.
    pub(in crate::pdf::viewer) fn ink(viewer: &PdfViewer, page: usize) -> Vec<Vec<Vec<Point>>> {
        let markup = block_on(viewer.handle.markup(page)).unwrap().unwrap();
        let shown = &viewer.markup[&page].annotations;
        assert_eq!(*shown, markup.annotations, "the viewer shows the document");
        markup
            .annotations
            .into_iter()
            .map(|annotation| match annotation.kind {
                Kind::Ink(strokes) => strokes,
                kind => panic!("not ink: {kind:?}"),
            })
            .collect()
    }

    fn save(viewer: &PdfViewer, path: &Path) {
        let path = path.to_owned();
        let write = move |bytes: &[u8]| {
            prev_store::atomic::write(&path, bytes).map_err(|error| error.to_string())
        };
        block_on(viewer.handle.save(Box::new(write)))
            .unwrap()
            .unwrap();
    }

    pub(in crate::pdf::viewer) fn line(y: f32) -> Vec<Point> {
        vec![Point::new(100.0, y), Point::new(300.0, y)]
    }

    fn near(a: &[Vec<Vec<Point>>], b: &[Vec<Vec<Point>>]) -> bool {
        let flat = |ink: &[Vec<Vec<Point>>]| -> Vec<Point> {
            ink.iter().flatten().flatten().copied().collect()
        };
        let shape = |ink: &[Vec<Vec<Point>>]| -> Vec<Vec<usize>> {
            ink.iter()
                .map(|strokes| strokes.iter().map(Vec::len).collect())
                .collect()
        };
        shape(a) == shape(b)
            && flat(a)
                .iter()
                .zip(flat(b))
                .all(|(a, b)| (a.x - b.x).abs() < 0.01 && (a.y - b.y).abs() < 0.01)
    }

    #[test]
    fn a_circle_swipe_splits_undoes_and_survives_saving() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("ink.pdf");
        std::fs::write(&path, blank_pdf()).unwrap();
        let mut viewer = open(&path);
        draw(&mut viewer, 0, vec![line(100.0)]);
        draw(&mut viewer, 0, vec![line(140.0)]);
        let before = ink(&viewer, 0);

        // Down across both lines, then on through the second again.
        let path_over = [
            (0, Point::new(200.0, 80.0)),
            (0, Point::new(200.0, 120.0)),
            (0, Point::new(200.0, 160.0)),
            (0, Point::new(250.0, 160.0)),
            (0, Point::new(250.0, 125.0)),
        ];
        swipe(&mut viewer, Eraser::Circle, &path_over);
        let after = ink(&viewer, 0);
        assert_eq!(after.iter().map(Vec::len).collect::<Vec<_>>(), [2, 3]);
        // 6 points of circle and 1 of the line's own half width.
        assert!((after[0][0][1].x - 193.0).abs() < 0.01, "{after:?}");
        assert!((after[0][1][0].x - 207.0).abs() < 0.01, "{after:?}");

        send(&mut viewer, EditMessage::Undo);
        assert!(near(&ink(&viewer, 0), &before), "one step takes it back");
        send(&mut viewer, EditMessage::Redo);
        assert!(near(&ink(&viewer, 0), &after));

        save(&viewer, &path);
        assert!(near(&ink(&open(&path), 0), &after), "reopened");
        // Saving does not end the history.
        send(&mut viewer, EditMessage::Undo);
        assert!(near(&ink(&viewer, 0), &before));
        save(&viewer, &path);
        assert!(near(&ink(&open(&path), 0), &before), "reopened");
    }

    #[test]
    fn a_stroke_swipe_takes_whole_strokes_across_pages() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("ink.pdf");
        std::fs::write(&path, blank_pdf()).unwrap();
        let mut viewer = open(&path);
        // The foot of the first page and the head of the second in view.
        let (_, y) = viewer
            .layout
            .to_document(0, Point::new(0.0, 700.0))
            .unwrap();
        let task = viewer.update(PdfMessage::ScrollBy { dx: 0.0, dy: y });
        settle(&mut viewer, vec![task]);
        draw(&mut viewer, 0, vec![line(740.0)]);
        draw(&mut viewer, 1, vec![line(40.0), line(400.0)]);
        let before = [ink(&viewer, 0), ink(&viewer, 1)];

        let over = [(0, Point::new(150.0, 730.0)), (1, Point::new(150.0, 50.0))];
        swipe(&mut viewer, Eraser::Stroke, &over);
        assert!(ink(&viewer, 0).is_empty());
        assert!(near(&ink(&viewer, 1), &[vec![line(400.0)]]));
        save(&viewer, &path);
        let reopened = open(&path);
        assert!(block_on(reopened.handle.markup(0)).unwrap().unwrap() == PageMarkup::default());

        send(&mut viewer, EditMessage::Undo);
        assert!(near(&ink(&viewer, 0), &before[0]));
        assert!(near(&ink(&viewer, 1), &before[1]));
        send(&mut viewer, EditMessage::Redo);
        assert!(ink(&viewer, 0).is_empty());
        send(&mut viewer, EditMessage::Undo);
        save(&viewer, &path);
        let reopened = open(&path);
        let kept = block_on(reopened.handle.markup(0)).unwrap().unwrap();
        assert_eq!(kept.annotations.len(), 1);
    }

    #[test]
    fn a_stroke_erased_bit_by_bit_comes_back_whole() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("ink.pdf");
        std::fs::write(&path, blank_pdf()).unwrap();
        let mut viewer = open(&path);
        draw(&mut viewer, 0, vec![line(100.0)]);
        let before = ink(&viewer, 0);
        let along: Vec<(usize, Point)> = (0..=22)
            .map(|step| (0, Point::new(90.0 + step as f32 * 10.0, 100.0)))
            .collect();
        swipe(&mut viewer, Eraser::Circle, &along);
        assert!(ink(&viewer, 0).is_empty());
        send(&mut viewer, EditMessage::Undo);
        assert!(near(&ink(&viewer, 0), &before));
        send(&mut viewer, EditMessage::Redo);
        assert!(ink(&viewer, 0).is_empty());
    }

    #[test]
    fn undo_with_the_eraser_held_takes_the_swipe_back() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("ink.pdf");
        std::fs::write(&path, blank_pdf()).unwrap();
        let mut viewer = open(&path);
        draw(&mut viewer, 0, vec![line(100.0)]);
        let square = Annotation::new(new_id(), Kind::Square, Rect::new(90.0, 60.0, 310.0, 90.0));
        let add = AgentEdit::Add {
            page: 1,
            annotation: square,
        };
        send(&mut viewer, EditMessage::Agent(Box::new(add)));
        let before = ink(&viewer, 0);
        send(
            &mut viewer,
            EditMessage::SetTool(Tool::Eraser(Eraser::Circle)),
        );
        let mut tasks = Vec::new();
        for (index, x) in [150.0, 200.0, 250.0].into_iter().enumerate() {
            let point = Point::new(x, 100.0);
            let (x, y) = viewer.layout.to_document(0, point).unwrap();
            tasks.push(viewer.update(if index == 0 {
                PdfMessage::Press { x, y, clicks: 1 }
            } else {
                PdfMessage::Drag { x, y }
            }));
        }
        tasks.push(viewer.update(PdfMessage::Editing(EditMessage::Undo)));
        settle(&mut viewer, tasks);
        assert!(near(&ink(&viewer, 0), &before));
        assert!(viewer.edit.erasing.0.is_empty());
        // The change before the swipe is still there to undo.
        assert!(viewer.edit.history.can_undo());
    }
}
