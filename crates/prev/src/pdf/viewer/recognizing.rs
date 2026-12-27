//! Recognizing text in a document's scanned pages: one page at a time,
//! those in view first, then the rest from there on. The text joins the
//! page's own, so it is searched, selected and copied like any other.

use std::collections::HashSet;

use iced::Task;
use prev_pdf::engine::Result;
use prev_pdf::worker::{Ticket, flatten};

use super::{PdfMessage, PdfViewer};
use crate::recognition::{self, Languages};

/// Reading a page in view goes before others, in every window.
const IN_VIEW: u32 = 0;
const IN_BACKGROUND: u32 = 1;

/// What came of looking at a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// It is a scan, and its text was found.
    Found,
    /// It has text of its own, or no text was found.
    Nothing,
}

#[derive(Default)]
pub(super) struct Recognizing {
    /// None while recognition is off.
    languages: Option<Languages>,
    /// Pages looked at.
    done: HashSet<usize>,
    reading: Option<Reading>,
    /// The number of the last reading.
    last: u64,
}

struct Reading {
    id: u64,
    page: usize,
    in_view: bool,
    ticket: Ticket,
}

impl Recognizing {
    fn stop(&mut self) {
        if let Some(reading) = self.reading.take() {
            reading.ticket.cancel();
        }
    }

    /// Reads every page again.
    pub(super) fn read_again(&mut self) {
        self.stop();
        self.done.clear();
    }

    /// Follows pages to their new numbers. Those `keep` has none for are
    /// read again.
    pub(super) fn renumber(&mut self, keep: impl Fn(&usize) -> Option<usize>) {
        self.stop();
        self.done = self.done.iter().filter_map(keep).collect();
    }

    /// The next page to read, and whether it is in view: those come first,
    /// then the pages after the current one, then those before it.
    fn next(&self, visible: &[usize], current: usize, count: usize) -> Option<(usize, bool)> {
        let left = |page: &usize| *page < count && !self.done.contains(page);
        if let Some(page) = visible.iter().copied().find(|page| left(page)) {
            return Some((page, true));
        }
        (current..count)
            .chain((0..current.min(count)).rev())
            .find(left)
            .map(|page| (page, false))
    }
}

impl Drop for Recognizing {
    fn drop(&mut self) {
        self.stop();
    }
}

impl PdfViewer {
    /// Reads scans in `languages` from now on, or no longer. Text found
    /// before stays until its page is read again.
    pub fn recognize_in(&mut self, languages: Option<Languages>) -> Task<PdfMessage> {
        if self.recognizing.languages == languages {
            return Task::none();
        }
        self.recognizing.read_again();
        self.recognizing.languages = languages;
        self.recognize_next()
    }

    /// Starts on the next page, unless one is being read. A page in the
    /// background gives way to one in view.
    pub(super) fn recognize_next(&mut self) -> Task<PdfMessage> {
        let Some(languages) = self.recognizing.languages.clone() else {
            return Task::none();
        };
        let visible = self.layout.visible_pages(&self.view);
        let next = self
            .recognizing
            .next(&visible, self.current, self.page_count());
        let Some((page, in_view)) = next else {
            return Task::none();
        };
        if let Some(reading) = &mut self.recognizing.reading {
            if visible.contains(&reading.page) {
                reading.in_view = true;
            }
            if reading.in_view || !in_view {
                return Task::none();
            }
            self.recognizing.stop();
        }
        self.recognizing.last += 1;
        let id = self.recognizing.last;
        let ticket = Ticket::new();
        self.recognizing.reading = Some(Reading {
            id,
            page,
            in_view,
            ticket: ticket.clone(),
        });
        let priority = if in_view { IN_VIEW } else { IN_BACKGROUND };
        let scan = self.handle.scan(page);
        let read = async move {
            let Some(scan) = flatten(scan.await)? else {
                return Ok(false);
            };
            let read = recognition::recognizer().read(scan, languages, priority, ticket);
            flatten(read.await)
        };
        self.current(read, move |found: Result<bool>| {
            let outcome = match found {
                Ok(true) => Outcome::Found,
                // A page that cannot be read is left as it is.
                Ok(false) | Err(_) => Outcome::Nothing,
            };
            PdfMessage::Recognized(id, outcome)
        })
    }

    /// Shows the text of the page read, looks for the search in it, and
    /// goes on to the next.
    pub(super) fn recognized(&mut self, id: u64, outcome: Outcome) -> Task<PdfMessage> {
        let Some(reading) = self.recognizing.reading.take_if(|reading| reading.id == id) else {
            return Task::none();
        };
        let page = reading.page;
        self.recognizing.done.insert(page);
        let mut tasks = vec![self.recognize_next()];
        if outcome == Outcome::Found {
            self.texts.remove(&page);
            self.texts_requested.remove(&page);
            let in_view = self.layout.visible_pages(&self.view).contains(&page);
            if in_view && let Some(display) = self.displays.get(&page).cloned() {
                tasks.push(self.request_text(page, &display));
            }
            let query = self.search.query.clone();
            if !query.trim().is_empty() {
                let generation = self.search.generation;
                let found = self.handle.search_page(page, query);
                tasks.push(self.current(found, move |found| {
                    PdfMessage::PageSearched(generation, page, flatten(found).unwrap_or_default())
                }));
            }
        }
        Task::batch(tasks)
    }
}

#[cfg(test)]
mod tests {
    use prev_pdf::geometry::Rect;

    use super::super::SearchState;
    use super::*;

    #[test]
    fn a_page_read_late_adds_its_matches_in_order() {
        let found = |count: usize| {
            let quad = Rect::new(0.0, 0.0, 10.0, 10.0).into();
            vec![(quad, Default::default()); count]
        };
        let pages = |search: &SearchState| -> Vec<usize> {
            search.matches.iter().map(|found| found.page).collect()
        };
        let mut search = SearchState::default();
        search.set_page(2, found(2));
        search.current = Some(1);
        search.set_page(0, found(1));
        assert_eq!(pages(&search), [0, 2, 2]);
        assert_eq!(search.current, Some(2), "the same match");
        search.set_page(1, found(1));
        search.set_page(4, found(1));
        assert_eq!(pages(&search), [0, 1, 2, 2, 4]);
        assert_eq!(search.current, Some(3));
        // The running search comes to a page that is there already.
        search.set_page(1, found(1));
        assert_eq!(pages(&search), [0, 1, 2, 2, 4]);
        assert_eq!(search.current, Some(3));
        search.set_page(2, found(1));
        assert_eq!(search.current, Some(2));
        for page in 0..5 {
            search.set_page(page, Vec::new());
        }
        assert_eq!(search.current, None);
    }

    #[test]
    fn pages_in_view_come_first() {
        let mut recognizing = Recognizing::default();
        let mut order = Vec::new();
        while let Some((page, in_view)) = recognizing.next(&[2, 3], 2, 6) {
            order.push((page, in_view));
            recognizing.done.insert(page);
        }
        assert_eq!(
            order,
            [
                (2, true),
                (3, true),
                (4, false),
                (5, false),
                (1, false),
                (0, false)
            ]
        );
        // Page 3 was taken out and page 1 turned.
        recognizing.renumber(|page| match page {
            1 | 3 => None,
            page => Some(page - usize::from(*page > 3)),
        });
        assert_eq!(recognizing.next(&[0], 0, 5), Some((1, false)));
        recognizing.read_again();
        assert_eq!(recognizing.next(&[0], 0, 5), Some((0, true)));
    }
}
