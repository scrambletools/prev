//! How far a document is scrolled, counted in pages, which a document
//! beside it with pages of another size or zoom can be scrolled to.

use iced::Task;

use super::{PdfMessage, PdfViewer, ViewMode};
use crate::pdf::layout::{Layout, MARGIN};

/// The first page of each row, and how far down the rows start and the
/// last ends.
fn rows(layout: &Layout, mode: ViewMode) -> (Vec<(usize, f32)>, f32) {
    let step = pages_in_row(mode);
    let rows = layout
        .pages
        .chunks(step)
        .enumerate()
        .filter_map(|(row, pages)| {
            let top = pages.iter().flatten().map(|page| page.y).reduce(f32::min)?;
            Some((row * step, (top - MARGIN).max(0.0)))
        })
        .collect();
    (rows, layout.content.height)
}

fn pages_in_row(mode: ViewMode) -> usize {
    match mode {
        ViewMode::TwoPages => 2,
        ViewMode::Continuous | ViewMode::SinglePage => 1,
    }
}

/// How many pages are above `y`: 2.5 halfway down the third.
fn pages_above(layout: &Layout, mode: ViewMode, y: f32) -> Option<f32> {
    let (rows, end) = rows(layout, mode);
    // Half a pixel of rounding does not put the view on the page before.
    let row = rows
        .iter()
        .rposition(|(_, top)| *top <= y + 0.5)
        .unwrap_or(0);
    let (page, top) = *rows.get(row)?;
    let next = rows.get(row + 1).map_or(end, |(_, top)| *top);
    let part = ((y - top) / (next - top).max(1.0)).clamp(0.0, 1.0);
    Some(page as f32 + part * pages_in_row(mode) as f32)
}

/// The `y` that has `pages` pages above it.
fn below_pages(layout: &Layout, mode: ViewMode, pages: f32) -> Option<f32> {
    let (rows, end) = rows(layout, mode);
    let row = rows
        .iter()
        .rposition(|(page, _)| *page as f32 <= pages)
        .unwrap_or(0);
    let (page, top) = *rows.get(row)?;
    let next = rows.get(row + 1).map_or(end, |(_, top)| *top);
    let part = ((pages - page as f32) / pages_in_row(mode) as f32).clamp(0.0, 1.0);
    Some(top + part * (next - top))
}

impl PdfViewer {
    /// How many pages the view is into the document, once it shows.
    pub fn reading(&self) -> Option<f32> {
        if self.view.height <= 0.0 || self.pending_place.is_some() {
            return None;
        }
        pages_above(&self.layout, self.mode, self.view.y)
    }

    /// Scrolls to `pages` pages into the document, or its start or end.
    pub fn read_at(&mut self, pages: f32) -> Task<PdfMessage> {
        let pages = pages.clamp(0.0, self.page_count() as f32);
        let page = (pages as usize).min(self.page_count().saturating_sub(1));
        if self.mode == ViewMode::SinglePage && page != self.current {
            self.current = page;
            self.relayout();
        }
        let Some(y) = below_pages(&self.layout, self.mode, pages) else {
            return Task::none();
        };
        self.scroll_to(self.view.x, y);
        if self.mode != ViewMode::SinglePage
            && let Some(page) = self.layout.current_page(&self.view)
        {
            self.current = page;
        }
        self.schedule()
    }
}

#[cfg(test)]
mod tests {
    use prev_pdf::geometry::Size;

    use super::*;
    use crate::pdf::layout::layout;

    const VIEW: Size = Size {
        width: 800.0,
        height: 600.0,
    };

    #[test]
    fn a_document_of_other_sizes_scrolls_to_the_same_page() {
        let letter = vec![Size::new(612.0, 792.0); 5];
        let slides = vec![Size::new(960.0, 540.0); 5];
        let mode = ViewMode::Continuous;
        let first = layout(mode, &letter, 0, 1.0, VIEW);
        let second = layout(mode, &slides, 0, 0.7, VIEW);
        let third = first.page_area(2).unwrap().y - MARGIN;
        let pages = pages_above(&first, mode, third).unwrap();
        assert!((pages - 2.0).abs() < 0.01, "{pages}");
        let there = below_pages(&second, mode, pages).unwrap();
        assert!((there - (second.page_area(2).unwrap().y - MARGIN)).abs() < 1.0);
    }

    #[test]
    fn scrolling_there_and_reading_back_agree() {
        let sizes = vec![Size::new(612.0, 792.0); 7];
        for mode in [ViewMode::Continuous, ViewMode::TwoPages] {
            let layout = layout(mode, &sizes, 0, 0.8, VIEW);
            for pages in [0.0, 0.4, 1.0, 2.75, 5.9] {
                let y = below_pages(&layout, mode, pages).unwrap();
                let back = pages_above(&layout, mode, y).unwrap();
                assert!((back - pages).abs() < 0.01, "{mode:?} {pages} {back}");
            }
        }
    }

    #[test]
    fn a_page_shown_alone_counts_those_before_it() {
        let sizes = vec![Size::new(612.0, 792.0); 4];
        let mode = ViewMode::SinglePage;
        let layout = layout(mode, &sizes, 3, 1.0, VIEW);
        assert_eq!(pages_above(&layout, mode, 0.0), Some(3.0));
        assert_eq!(below_pages(&layout, mode, 3.0), Some(0.0));
    }
}
