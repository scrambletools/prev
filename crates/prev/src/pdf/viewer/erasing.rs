//! The erasers. The pointer's way over the pages goes to the document
//! thread, which cuts the drawings and answers with the page as it is now.
//! While it does, and until the page shows that, the pointer goes on, and
//! what came together goes with the next request.

use std::collections::BTreeMap;

use iced::Task;
use prev_pdf::ink::{Erase, Eraser as Passed, Move};
use prev_pdf::worker::Edit;

use super::editing::Sent;
use super::{PdfMessage, PdfViewer};
use crate::pdf::layout;
use crate::pdf::markup::{Eraser, Tool};

/// One press of an eraser, until the button is let go and the document
/// thread has answered everything: a single step of Undo.
pub(super) struct Swipe {
    pub number: u64,
    eraser: Eraser,
    /// The pointer in document space, at the zoom it was there.
    last: Option<(f32, f32, f32)>,
    held: bool,
    /// Undo was pressed: what it erased is to come back.
    undone: bool,
    pages: BTreeMap<usize, OnPage>,
}

#[derive(Default)]
struct OnPage {
    /// Where the eraser went since the last request.
    moves: Vec<Move>,
    /// Requests not answered yet.
    asked: usize,
    changed: bool,
}

impl PdfViewer {
    /// The radius of the eraser in use, in logical pixels: the same at any
    /// zoom.
    pub fn eraser_radius(&self) -> Option<f32> {
        match self.edit.tool {
            Tool::Eraser(eraser) => Some(eraser.radius()),
            _ => None,
        }
    }

    /// Whether Undo has something to take back.
    pub fn can_undo(&self) -> bool {
        self.edit.history.can_undo() || self.edit.swipes.iter().any(|swipe| !swipe.undone)
    }

    pub(super) fn start_erasing(&mut self, eraser: Eraser, x: f32, y: f32) -> Task<PdfMessage> {
        let let_go = self.stop_erasing();
        self.edit.swipe_count += 1;
        self.edit.swipes.push(Swipe {
            number: self.edit.swipe_count,
            eraser,
            last: None,
            held: true,
            undone: false,
            pages: BTreeMap::new(),
        });
        Task::batch([let_go, self.erase_to(x, y)])
    }

    /// The pointer went to `x`, `y` in document space with the button held.
    pub(super) fn erase_to(&mut self, x: f32, y: f32) -> Task<PdfMessage> {
        let zoom = self.layout.zoom;
        let Some(swipe) = self.edit.swipes.last_mut().filter(|swipe| swipe.held) else {
            return Task::none();
        };
        // A zoom in between moved everything; the way starts anew there.
        let from = swipe
            .last
            .filter(|(.., at)| *at == zoom)
            .map_or((x, y), |(x, y, _)| (x, y));
        swipe.last = Some((x, y, zoom));
        let reach = swipe.eraser.radius();
        let radius = reach / layout::points_to_pixels(zoom);
        let way = layout::Area {
            x: from.0.min(x) - reach,
            y: from.1.min(y) - reach,
            width: (x - from.0).abs() + 2.0 * reach,
            height: (y - from.1).abs() + 2.0 * reach,
        };
        for page in self.layout.visible_pages(&way) {
            let (Some(from), Some(to)) = (
                self.layout.to_page(page, from.0, from.1),
                self.layout.to_page(page, x, y),
            ) else {
                continue;
            };
            let on_page = swipe.pages.entry(page).or_default();
            on_page.moves.push(Move { from, to, radius });
        }
        self.erase_more()
    }

    /// The button is let go.
    pub(super) fn stop_erasing(&mut self) -> Task<PdfMessage> {
        for swipe in &mut self.edit.swipes {
            swipe.held = false;
        }
        self.erase_more()
    }

    /// Takes back the swipe under way, or one the document thread is still
    /// at. `None` if there is none.
    pub(super) fn undo_erasing(&mut self) -> Option<Task<PdfMessage>> {
        let swipe = self.edit.swipes.last_mut().filter(|swipe| !swipe.undone)?;
        swipe.undone = true;
        swipe.held = false;
        for on_page in swipe.pages.values_mut() {
            on_page.moves.clear();
        }
        Some(self.erase_more())
    }

    /// Sends what the erasers still have to go over, a page at a time once
    /// it shows what went before, and ends the swipes that are done.
    pub(super) fn erase_more(&mut self) -> Task<PdfMessage> {
        if self.edit.swipes.is_empty() {
            return Task::none();
        }
        let mut requests = Vec::new();
        for swipe in &self.edit.swipes {
            for (page, on_page) in &swipe.pages {
                let ready = on_page.asked == 0 && self.page_tiles_ready(*page);
                if !on_page.moves.is_empty() && (ready || !swipe.held) {
                    requests.push((swipe.number, *page));
                }
            }
        }
        let mut tasks = Vec::new();
        for (number, page) in requests {
            let Some(swipe) = self.swipe(number) else {
                continue;
            };
            let erase = match swipe.eraser {
                Eraser::Circle(_) => Erase::Part,
                Eraser::Stroke => Erase::Whole,
            };
            let Some(on_page) = swipe.pages.get_mut(&page) else {
                continue;
            };
            on_page.asked += 1;
            let passed = Passed {
                erase,
                moves: std::mem::take(&mut on_page.moves),
            };
            let sent = Sent::erasing(page, number);
            tasks.push(self.send(page, Edit::Erase(number, passed), sent));
        }
        while let Some(done) = self.edit.swipes.iter().position(Swipe::is_done) {
            let swipe = self.edit.swipes.remove(done);
            tasks.push(self.finish_erasing(swipe));
        }
        Task::batch(tasks)
    }

    fn swipe(&mut self, number: u64) -> Option<&mut Swipe> {
        self.edit
            .swipes
            .iter_mut()
            .find(|swipe| swipe.number == number)
    }

    /// The document thread went over a page, and changed it or not.
    pub(super) fn erased(&mut self, number: u64, page: usize, changed: bool) {
        let Some(swipe) = self.swipe(number) else {
            return;
        };
        if let Some(on_page) = swipe.pages.get_mut(&page) {
            on_page.asked = on_page.asked.saturating_sub(1);
            on_page.changed |= changed;
        }
        if changed {
            self.edit.history.erased(number, page);
        }
    }

    fn finish_erasing(&mut self, swipe: Swipe) -> Task<PdfMessage> {
        if swipe.undone {
            return match self.edit.history.undo_erasing(swipe.number) {
                Some((step, entry)) => self.send_step(step, entry),
                None => Task::none(),
            };
        }
        // The thumbnails waited for the last of it.
        let changed = swipe.pages.iter().filter(|(_, on_page)| on_page.changed);
        let tasks: Vec<_> = changed
            .filter_map(|(page, _)| {
                let display = self.displays.get(page).cloned()?;
                Some(self.refresh_preview(*page, &display))
            })
            .collect();
        Task::batch(tasks)
    }
}

impl Swipe {
    fn is_done(&self) -> bool {
        let quiet = |on_page: &OnPage| on_page.asked == 0 && on_page.moves.is_empty();
        !self.held && self.pages.values().all(quiet)
    }
}
