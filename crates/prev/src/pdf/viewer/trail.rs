//! Back and Forward: the places jumps left from. Scrolling and stepping
//! by a page are not jumps. Also the place a document opens at.

use std::collections::HashMap;

use iced::Task;
use prev_pdf::geometry::Point;
use prev_store::recent;

use super::{Fit, PdfMessage, PdfViewer, ViewMode};

/// Moves shorter than this many logical pixels are not worth going back over.
const NEAR: f32 = 40.0;
const PLACES_MAX: usize = 100;

/// Where the view's top left corner is, in points from that of `page`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Place {
    page: usize,
    corner: Point,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    Back,
    Forward,
}

#[derive(Debug, Default)]
pub(super) struct Trail {
    back: Vec<Place>,
    forward: Vec<Place>,
    /// Where the last search match was shown, so going through matches is one jump.
    found: Option<Place>,
}

impl Trail {
    fn left(&mut self, place: Place) {
        self.forward.clear();
        if self.back.len() == PLACES_MAX {
            self.back.remove(0);
        }
        self.back.push(place);
    }

    fn places(&mut self, way: Way) -> &mut Vec<Place> {
        match way {
            Way::Back => &mut self.back,
            Way::Forward => &mut self.forward,
        }
    }

    /// The next place that way which `is_here` does not hold for; `here` goes on the other side.
    fn follow(&mut self, way: Way, here: Place, is_here: impl Fn(&Place) -> bool) -> Option<Place> {
        let place = loop {
            let place = self.places(way).pop()?;
            if !is_here(&place) {
                break place;
            }
        };
        let other = match way {
            Way::Back => Way::Forward,
            Way::Forward => Way::Back,
        };
        self.places(other).push(here);
        self.found = None;
        Some(place)
    }

    /// Follows pages to their new numbers and forgets places on removed ones.
    pub(super) fn renumber(&mut self, new_of: &HashMap<usize, usize>) {
        for places in [&mut self.back, &mut self.forward] {
            places.retain_mut(|place| match new_of.get(&place.page) {
                Some(page) => {
                    place.page = *page;
                    true
                }
                None => false,
            });
        }
        self.found = None;
    }
}

impl PdfViewer {
    pub fn can_retrace(&self, way: Way) -> bool {
        match way {
            Way::Back => !self.trail.back.is_empty(),
            Way::Forward => !self.trail.forward.is_empty(),
        }
    }

    fn place(&self) -> Option<Place> {
        let page = self.layout.current_page(&self.view).unwrap_or(self.current);
        let corner = self.layout.to_page(page, self.view.x, self.view.y)?;
        Some(Place { page, corner })
    }

    fn is_at(&self, place: &Place) -> bool {
        self.layout
            .to_document(place.page, place.corner)
            .is_some_and(|(x, y)| (x - self.view.x).abs() < NEAR && (y - self.view.y).abs() < NEAR)
    }

    /// Runs `go`, remembering where the view was if that moves it.
    pub(super) fn jump(
        &mut self,
        go: impl FnOnce(&mut Self) -> Task<PdfMessage>,
    ) -> Task<PdfMessage> {
        self.pending_place = None;
        let before = self.place();
        let task = go(self);
        if let Some(before) = before
            && !self.is_at(&before)
        {
            self.trail.left(before);
            self.trail.found = None;
        }
        task
    }

    /// Runs `show`, which shows a search match; going from one match to the next is one jump.
    pub(super) fn jump_to_match(&mut self, show: impl FnOnce(&mut Self)) {
        self.pending_place = None;
        let before = self.place();
        let from_match = self.trail.found.is_some_and(|found| self.is_at(&found));
        show(self);
        if let Some(before) = before
            && !self.is_at(&before)
        {
            if !from_match {
                self.trail.left(before);
            }
            self.trail.found = self.place();
        }
    }

    pub(super) fn retrace(&mut self, way: Way) -> Task<PdfMessage> {
        let Some(here) = self.place() else {
            return Task::none();
        };
        let mut trail = std::mem::take(&mut self.trail);
        let place = trail.follow(way, here, |place| self.is_at(place));
        self.trail = trail;
        let Some(place) = place.filter(|place| place.page < self.page_count()) else {
            return Task::none();
        };
        self.show_place(place);
        self.schedule()
    }

    fn show_place(&mut self, place: Place) {
        self.current = place.page;
        if self.mode != ViewMode::Continuous {
            self.relayout();
        }
        if let Some((x, y)) = self.layout.to_document(place.page, place.corner) {
            self.scroll_to(x, y);
        }
    }

    /// Where the view is, to open the document there next time.
    pub fn place_to_keep(&self) -> Option<recent::Place> {
        if self.pending_place.is_some() {
            return self.pending_place;
        }
        let Place { page, corner } = self.place()?;
        Some(recent::Place {
            page,
            x: corner.x,
            y: corner.y,
            layout: match self.mode {
                ViewMode::Continuous => recent::Layout::Continuous,
                ViewMode::SinglePage => recent::Layout::SinglePage,
                ViewMode::TwoPages => recent::Layout::TwoPages,
            },
            fit: match self.fit {
                Fit::Width => recent::Fit::Width,
                Fit::Page => recent::Fit::Page,
                Fit::Zoom(zoom) => recent::Fit::Zoom(zoom),
            },
        })
    }

    /// Shows `kept` now, and again once the view's real size is known.
    pub fn open_at(&mut self, kept: recent::Place) {
        let finite = kept.x.is_finite() && kept.y.is_finite();
        if kept.page >= self.page_count() || !finite {
            return;
        }
        self.mode = match kept.layout {
            recent::Layout::Continuous => ViewMode::Continuous,
            recent::Layout::SinglePage => ViewMode::SinglePage,
            recent::Layout::TwoPages => ViewMode::TwoPages,
        };
        self.fit = match kept.fit {
            recent::Fit::Width => Fit::Width,
            recent::Fit::Page => Fit::Page,
            recent::Fit::Zoom(zoom) if zoom.is_finite() => Fit::Zoom(zoom.clamp(0.1, 64.0)),
            recent::Fit::Zoom(_) => Fit::Width,
        };
        self.show_kept(kept);
        self.pending_place = Some(kept);
    }

    pub(super) fn show_kept(&mut self, kept: recent::Place) {
        self.current = kept.page;
        self.relayout();
        self.show_place(Place {
            page: kept.page,
            corner: Point::new(kept.x, kept.y),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(page: usize) -> Place {
        Place {
            page,
            corner: Point::new(0.0, 0.0),
        }
    }

    fn go(trail: &mut Trail, way: Way, here: usize) -> Option<usize> {
        trail
            .follow(way, at(here), |place| *place == at(here))
            .map(|place| place.page)
    }

    #[test]
    fn back_and_forward_retrace_jumps() {
        let mut trail = Trail::default();
        trail.left(at(0));
        trail.left(at(4));
        assert_eq!(go(&mut trail, Way::Back, 9), Some(4));
        assert_eq!(go(&mut trail, Way::Back, 4), Some(0));
        assert_eq!(go(&mut trail, Way::Back, 0), None);
        assert_eq!(go(&mut trail, Way::Forward, 0), Some(4));
        assert_eq!(go(&mut trail, Way::Forward, 4), Some(9));
        assert_eq!(go(&mut trail, Way::Forward, 9), None);
    }

    #[test]
    fn a_new_jump_ends_the_way_forward() {
        let mut trail = Trail::default();
        trail.left(at(0));
        go(&mut trail, Way::Back, 5);
        trail.left(at(0));
        assert_eq!(go(&mut trail, Way::Forward, 7), None);
        assert_eq!(go(&mut trail, Way::Back, 7), Some(0));
    }

    #[test]
    fn a_place_already_shown_is_passed_over() {
        let mut trail = Trail::default();
        trail.left(at(2));
        trail.left(at(6));
        assert_eq!(go(&mut trail, Way::Back, 6), Some(2));
    }

    #[test]
    fn only_the_latest_places_are_kept() {
        let mut trail = Trail::default();
        for page in 0..PLACES_MAX + 5 {
            trail.left(at(page));
        }
        assert_eq!(trail.back.len(), PLACES_MAX);
        assert_eq!(trail.back[0], at(5));
    }

    #[test]
    fn places_follow_their_pages() {
        let mut trail = Trail::default();
        trail.left(at(1));
        trail.left(at(3));
        trail.renumber(&HashMap::from([(0, 0), (2, 1), (3, 2)]));
        assert_eq!(trail.back, [at(2)]);
    }
}
