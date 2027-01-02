//! What fingers need of the pages: a wider reach, strokes that can be taken back, and a selection with ends to hold.

use iced::Task;
use prev_pdf::annotation::Kind;
use prev_pdf::geometry::{Point, Rect};

use super::editing::{self, EditMessage};
use super::{Granularity, PdfMessage, PdfViewer, TextSelection, Zoom};
use crate::pdf::layout;
use crate::pdf::markup::{self, Tool};

/// How near a finger has to be to an end of the selection, in logical pixels.
const END_REACH: f32 = 24.0;
/// The smallest text is typed in, in logical pixels.
const TYPED: f32 = 16.0;

impl PdfViewer {
    pub fn handle_pixels(&self) -> f32 {
        markup::HANDLE_PIXELS * self.reach
    }

    pub fn hit_slop(&self) -> f32 {
        markup::HIT_SLOP * self.reach
    }

    /// Counts the edits made, before the document thread has answered them.
    pub fn sent(&self) -> u64 {
        self.sent
    }

    /// Whether a finger landing there, in document space, works on the page rather than scrolls.
    pub fn takes_finger(&self, x: f32, y: f32) -> bool {
        if self.edit.tool != Tool::Select {
            return self.layout.hit(x, y).is_some();
        }
        self.selection_end_at(x, y).is_some() || self.is_over_selected(x, y)
    }

    /// Whether the selected annotation, or one of its handles, is there.
    pub fn is_over_selected(&self, x: f32, y: f32) -> bool {
        self.selected_annotation()
            .is_some_and(|(page, annotation)| {
                let point = self.layout.to_page(page, x, y).unwrap_or_default();
                let reach = self.handle_pixels() / layout::points_to_pixels(self.layout.zoom);
                markup::hit_handle(annotation, point, reach).is_some()
            })
    }

    /// Clicks that open the selected annotation rather than move it.
    pub fn taps_to_open(&self, x: f32, y: f32) -> u8 {
        let text = self
            .selected_annotation()
            .is_some_and(|(_, annotation)| annotation.kind == Kind::FreeText);
        if self.edit.tool == Tool::Select && text && self.is_over_selected(x, y) {
            2
        } else {
            1
        }
    }

    /// Takes the press under way back, as another finger came to scroll.
    pub fn cancel_press(&mut self) -> Task<PdfMessage> {
        if matches!(self.edit.drag, Some(editing::Drag::Move { .. })) {
            self.edit.lift = None;
        }
        self.edit.drag = None;
        self.edge = None;
        self.press = None;
        if matches!(self.edit.tool, Tool::Highlight(_)) {
            self.selection = None;
        }
        self.stop_erasing()
    }

    /// The first and the last line of the selection, with their pages.
    pub fn selection_ends(&self) -> Option<[(usize, Rect); 2]> {
        let selection = self.selection?;
        let (one, other) = (selection.anchor.0, selection.focus.0);
        let lines = |page: usize| {
            let text = self.texts.get(&page)?;
            Some(text.highlight(self.page_selection(page)?))
        };
        let (first, last) = (one.min(other), one.max(other));
        Some([
            (first, *lines(first)?.first()?),
            (last, *lines(last)?.last()?),
        ])
    }

    /// Whether the start (false) or the end (true) of the selection is there.
    fn selection_end_at(&self, x: f32, y: f32) -> Option<bool> {
        let [(first, start), (last, end)] = self.selection_ends()?;
        let far = |page, point| {
            self.layout
                .to_document(page, point)
                .map_or(f32::MAX, |(left, top)| (x - left).hypot(y - top))
        };
        let start = far(first, Point::new(start.x0, start.y1));
        let end = far(last, Point::new(end.x1, end.y1));
        (start.min(end) <= END_REACH).then_some(end <= start)
    }

    /// Takes hold of an end of the selection, which drags then move.
    pub fn hold_selection(&mut self, x: f32, y: f32) -> bool {
        if self.edit.tool != Tool::Select {
            return false;
        }
        let (Some(end), Some([(first, start), (last, stop)])) =
            (self.selection_end_at(x, y), self.selection_ends())
        else {
            return false;
        };
        let middle = |rect: Rect| (rect.y0 + rect.y1) / 2.0;
        let start = (first, Point::new(start.x0 + 0.1, middle(start)));
        let stop = (last, Point::new(stop.x1 - 0.1, middle(stop)));
        let (anchor, focus) = if end { (start, stop) } else { (stop, start) };
        self.selection = Some(TextSelection {
            anchor,
            focus,
            granularity: Granularity::Character,
        });
        self.press = Some((x, y));
        self.dragged = true;
        true
    }

    pub fn select_word(&mut self, x: f32, y: f32) {
        let place = self.layout.hit(x, y).filter(|_| self.is_over_text(x, y));
        if let Some(place) = place {
            self.selection = Some(TextSelection {
                anchor: place,
                focus: place,
                granularity: Granularity::Word,
            });
        }
    }

    pub fn extend_selection(&mut self, x: f32, y: f32) {
        if let (Some(selection), Some(place)) = (&mut self.selection, self.layout.hit_nearest(x, y))
        {
            selection.focus = place;
        }
    }

    /// Where something is being typed, and how large its text is, in points.
    fn typed_at(&self) -> Option<(usize, Rect, f32)> {
        if let Some(edit) = &self.edit.text {
            let size = match edit.annotation.kind {
                Kind::FreeText => edit.annotation.style.font_size,
                _ => f32::MAX,
            };
            return Some((edit.page, edit.annotation.rect, size));
        }
        let edit = self.edit.field.as_ref()?;
        let size = match edit.field.font_size {
            0.0 => (edit.field.rect.height() * 0.65).clamp(8.0, 14.0),
            size => size,
        };
        Some((edit.page, edit.field.rect, size))
    }

    /// Whether the keyboard is for something on a page.
    pub fn is_typing(&self) -> bool {
        self.edit.text.is_some() || self.edit.field.is_some()
    }

    /// Zooms in on what is being typed if it is too small to read.
    pub fn enlarge_typed(&mut self) -> Task<PdfMessage> {
        let Some((page, rect, size)) = self.typed_at() else {
            return Task::none();
        };
        let shown = size * layout::points_to_pixels(self.layout.zoom);
        let Some((x, y)) = self.layout.to_document(page, Point::new(rect.x0, rect.y0)) else {
            return Task::none();
        };
        if shown >= TYPED {
            return Task::none();
        }
        self.update(PdfMessage::Zoom(Zoom::By {
            factor: TYPED / shown,
            anchor: (x - self.view.x, y - self.view.y),
        }))
    }

    /// Scrolls what is being typed into view, as when the keyboard comes up.
    pub fn show_typed(&mut self) -> Task<PdfMessage> {
        let Some((page, rect, _)) = self.typed_at() else {
            return Task::none();
        };
        let Some((x, y)) = self.layout.to_document(page, Point::new(rect.x0, rect.y0)) else {
            return Task::none();
        };
        let height = rect.height() * layout::points_to_pixels(self.layout.zoom);
        let (top, room) = (y - self.view.y, self.view.height);
        if top < 8.0 || top + height > room - 8.0 || x < self.view.x {
            let to = (room - height).max(0.0) / 2.0;
            self.scroll_to(self.view.x.min(x - 8.0), y - to.max(8.0));
        }
        self.schedule()
    }

    /// Scrolls up as far as the selected annotation needs, as when a bar comes up under it.
    pub fn show_selected(&mut self) -> Task<PdfMessage> {
        let Some((page, rect)) = self
            .selected_annotation()
            .map(|(page, annotation)| (page, annotation.rect))
        else {
            return Task::none();
        };
        let Some((_, top)) = self.layout.to_document(page, Point::new(rect.x0, rect.y0)) else {
            return Task::none();
        };
        let bottom = top + rect.height() * layout::points_to_pixels(self.layout.zoom);
        let hidden = bottom + self.handle_pixels() - self.view.y - self.view.height;
        if hidden > 0.0 {
            let y = (self.view.y + hidden).min(top - 8.0).max(self.view.y);
            self.scroll_to(self.view.x, y);
        }
        self.schedule()
    }

    /// Puts what is being typed or drawn in the document; what was typed is in it at once.
    pub fn finish_editing(&mut self) -> Task<PdfMessage> {
        self.update(PdfMessage::Editing(EditMessage::Deselect))
    }
}
