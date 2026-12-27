//! The search results in the sidebar: every match with the words around it, by page.

use iced::widget::{container, rich_text, space, span};
use iced::{Center, Element, Fill, Pixels, Task, widget::operation, widget::scrollable};

use prev_pdf::text::Snippet;

use super::{Message, PdfWindow, Sidebar, State};
use crate::pdf::viewer::{Match, PdfMessage, PdfViewer};
use crate::ui::button::{self, Kind};
use crate::ui::dir::column;
use crate::ui::{self, Icon, Type, component, style};
use crate::{column, row};

const HEADING_HEIGHT: f32 = 32.0;
const ROW_HEIGHT: f32 = 56.0;
/// Rows are made this far above and below what shows, for quick scrolling.
const MARGIN: f32 = 600.0;

/// A run of matches on one page: its first match, how many, and where its heading starts.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Group {
    page: usize,
    first: usize,
    count: usize,
    top: f32,
}

impl Group {
    fn height(&self) -> f32 {
        HEADING_HEIGHT + self.count as f32 * ROW_HEIGHT
    }

    /// The top of the row of match `index`.
    fn row_top(&self, index: usize) -> f32 {
        self.top + HEADING_HEIGHT + (index - self.first) as f32 * ROW_HEIGHT
    }
}

fn groups(pages: impl Iterator<Item = usize>) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    for (index, page) in pages.enumerate() {
        match groups.last_mut() {
            Some(group) if group.page == page => group.count += 1,
            last => {
                let top = last.map_or(0.0, |group| group.top + group.height());
                groups.push(Group {
                    page,
                    first: index,
                    count: 1,
                    top,
                });
            }
        }
    }
    groups
}

/// Where to scroll to show match `index`; `None` if the list, at `offset`, already shows it.
fn offset_showing(groups: &[Group], index: usize, (offset, height): (f32, f32)) -> Option<f32> {
    let group = groups
        .iter()
        .find(|group| (group.first..group.first + group.count).contains(&index))?;
    let row = group.row_top(index);
    let top = if index == group.first { group.top } else { row };
    if top >= offset && row + ROW_HEIGHT <= offset + height {
        return None;
    }
    Some((row - (height - ROW_HEIGHT) / 2.0).clamp(0.0, top))
}

impl PdfWindow {
    /// Scrolls the results after the search or its current match changed.
    pub(super) fn follow_results(
        &mut self,
        new_search: bool,
        match_before: Option<usize>,
    ) -> Task<Message> {
        if new_search {
            return self.scroll_results(0.0);
        }
        match &self.state {
            State::Ready(viewer) if viewer.search.current != match_before => {
                self.show_current_result()
            }
            _ => Task::none(),
        }
    }

    pub(super) fn show_current_result(&mut self) -> Task<Message> {
        let State::Ready(viewer) = &self.state else {
            return Task::none();
        };
        if self.sidebar != Some(Sidebar::Search) {
            return Task::none();
        }
        let groups = groups(viewer.search.matches.iter().map(|found| found.page));
        let target = viewer
            .search
            .current
            .and_then(|index| offset_showing(&groups, index, self.results_scroll));
        target.map_or_else(Task::none, |target| self.scroll_results(target))
    }

    fn scroll_results(&mut self, target: f32) -> Task<Message> {
        self.results_scroll.0 = target;
        operation::scroll_to(
            self.results_id.clone(),
            scrollable::AbsoluteOffset {
                x: None,
                y: Some(target),
            },
        )
    }

    pub(super) fn results_view<'a>(&'a self, viewer: &'a PdfViewer) -> Element<'a, Message> {
        let search = &viewer.search;
        if search.query.trim().is_empty() {
            return component::empty_state(
                Icon::Search,
                crate::fl!("pdf-tab-search"),
                crate::fl!("pdf-search-results-hint"),
            );
        }
        if search.matches.is_empty() {
            let headline = if search.finished {
                crate::fl!("pdf-search-not-found")
            } else {
                crate::fl!("pdf-searching")
            };
            return component::empty_state(Icon::Search, headline, "");
        }
        let (offset, height) = self.results_scroll;
        let (from, to) = (offset - MARGIN, offset + height + MARGIN);
        let groups = groups(search.matches.iter().map(|found| found.page));
        let total = groups.last().map_or(0.0, |last| last.top + last.height());
        let mut rows: Vec<Element<'a, Message>> = Vec::new();
        let mut drawn: Option<(f32, f32)> = None;
        let mut add = |top: f32, height: f32, row: Element<'a, Message>| {
            let start = drawn.map_or(top, |(start, _)| start);
            drawn = Some((start, top + height));
            rows.push(row);
        };
        for group in &groups {
            if group.top + group.height() < from || group.top > to {
                continue;
            }
            if group.top + HEADING_HEIGHT >= from {
                add(group.top, HEADING_HEIGHT, heading(viewer, group));
            }
            for index in group.first..group.first + group.count {
                let top = group.row_top(index);
                if top + ROW_HEIGHT >= from && top <= to {
                    let current = search.current == Some(index);
                    add(
                        top,
                        ROW_HEIGHT,
                        result(&search.matches[index], index, current),
                    );
                }
            }
        }
        let (start, end) = drawn.unwrap_or((total, total));
        let list = column![
            space().height(start),
            column(rows).width(Fill),
            space().height(total - end),
        ];
        // In a column of its own, so it does not take over another tab's scroll position.
        column![
            component::scroll(container(list).padding([0, 12]))
                .on_scroll(Message::ResultsScrolled)
                .id(self.results_id.clone())
                .height(Fill)
        ]
        .into()
    }
}

fn heading<'a>(viewer: &PdfViewer, group: &Group) -> Element<'a, Message> {
    let page = crate::fl!("markup-notes-page", page = viewer.page_label(group.page));
    row![
        ui::styled(page, Type::LabelMedium).style(style::on_surface_variant),
        space::horizontal(),
        ui::styled(group.count.to_string(), Type::LabelMedium).style(style::on_surface_variant),
    ]
    .align_y(Center)
    .padding([0, 12])
    .height(HEADING_HEIGHT)
    .into()
}

fn result(found: &Match, index: usize, current: bool) -> Element<'_, Message> {
    button::custom(Kind::Row, words(&found.snippet))
        .selected(current)
        .shape(button::Shape::Square)
        .height(ROW_HEIGHT)
        .width(Fill)
        .on_press(Message::Viewer(PdfMessage::ShowMatch(index)))
        .into()
}

fn words(snippet: &Snippet) -> Element<'_, Message> {
    let Snippet {
        before,
        found,
        after,
    } = snippet;
    // Styled text misplaces right to left letters, so there the match is not set apart.
    if crate::ui::dir::text_is_rtl(found) {
        let text = ui::styled(format!("{before}{found}{after}"), Type::BodyMedium);
        return container(text).align_right(Fill).into();
    }
    let (size, line_height) = Type::BodyMedium.metrics();
    let font = Type::BodyMedium.font(false);
    let bold = iced::Font {
        weight: iced::font::Weight::Bold,
        ..font
    };
    rich_text![
        span(before.as_str()),
        span(found.as_str()).font(bold),
        span(after.as_str()),
    ]
    .on_link_click(iced::never)
    .size(size)
    .line_height(Pixels(line_height))
    .font(font)
    .width(Fill)
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_are_grouped_by_page() {
        let groups = groups([2, 2, 5].into_iter());
        assert_eq!(groups.len(), 2);
        assert_eq!(
            (groups[0].page, groups[0].first, groups[0].count),
            (2, 0, 2)
        );
        assert_eq!(
            (groups[1].page, groups[1].first, groups[1].count),
            (5, 2, 1)
        );
        assert_eq!(groups[1].top, HEADING_HEIGHT + 2.0 * ROW_HEIGHT);
    }

    #[test]
    fn the_list_scrolls_only_to_matches_out_of_view() {
        let groups = groups(std::iter::repeat_n(0, 20).chain([1]));
        assert_eq!(offset_showing(&groups, 0, (0.0, 400.0)), None);
        assert_eq!(offset_showing(&groups, 3, (0.0, 400.0)), None);
        let target = offset_showing(&groups, 12, (0.0, 400.0)).unwrap();
        let row = groups[0].row_top(12);
        assert!(target < row && row + ROW_HEIGHT < target + 400.0);
        assert_eq!(offset_showing(&groups, 0, (500.0, 400.0)), Some(0.0));
        assert_eq!(offset_showing(&groups, 21, (0.0, 400.0)), None);
    }
}
