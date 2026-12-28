//! Split View: two of a window's tabs side by side. One of them is the
//! tab in front, which the keyboard, menus and drops of files go to. Two
//! PDFs, or two Markdown documents, can scroll together, each as far from
//! the other as it was when they were linked.

use super::TabId;

/// Moves smaller than this are rounding, not scrolling.
const STILL: f32 = 1e-4;

/// Two tabs side by side.
pub(super) struct Split {
    /// Left and right.
    pub(super) panes: [TabId; 2],
    /// How much of the width the left one takes.
    pub(super) share: f32,
    pub(super) link: Link,
}

impl Split {
    pub(super) fn new(left: TabId, right: TabId) -> Self {
        Self {
            panes: [left, right],
            share: 0.5,
            link: Link::default(),
        }
    }

    pub(super) fn has(&self, tab: TabId) -> bool {
        self.panes.contains(&tab)
    }

    /// The tab beside `tab`.
    pub(super) fn beside(&self, tab: TabId) -> Option<TabId> {
        let [left, right] = self.panes;
        if tab == left {
            Some(right)
        } else if tab == right {
            Some(left)
        } else {
            None
        }
    }

    /// Shows `tab` where `old` is.
    pub(super) fn replace(&mut self, old: TabId, tab: TabId) {
        for pane in &mut self.panes {
            if *pane == old {
                *pane = tab;
            }
        }
        self.link = Link::default();
    }
}

/// How far apart the two sides are kept as they scroll together.
#[derive(Debug, Default)]
pub(super) struct Link {
    /// How much further the right side is than the left, once both show.
    apart: Option<f32>,
    /// Where each side was last.
    last: [f32; 2],
}

impl Link {
    /// Where the other side goes now that the two are at `places`, if the
    /// side `lead`, which the user scrolls, has moved. The other side's own
    /// moves are its following, so they move nothing.
    pub(super) fn follow(&mut self, places: [Option<f32>; 2], lead: usize) -> Option<f32> {
        let [Some(left), Some(right)] = places else {
            // One is not open yet, or opens again.
            self.apart = None;
            return None;
        };
        let places = [left, right];
        let before = std::mem::replace(&mut self.last, places);
        let Some(apart) = self.apart else {
            self.apart = Some(right - left);
            return None;
        };
        if (places[lead] - before[lead]).abs() < STILL {
            return None;
        }
        Some(if lead == 0 {
            left + apart
        } else {
            right - apart
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_other_side_keeps_its_distance() {
        let mut link = Link::default();
        // Nothing moves as the two open.
        assert_eq!(link.follow([Some(0.0), None], 0), None);
        assert_eq!(link.follow([Some(1.0), Some(3.0)], 0), None);
        assert_eq!(link.follow([Some(1.5), Some(3.0)], 0), Some(3.5));
        // It got there, which is no reason to move the first again.
        assert_eq!(link.follow([Some(1.5), Some(3.5)], 0), None);
        assert_eq!(link.follow([Some(1.5), Some(3.5)], 1), None);
        assert_eq!(link.follow([Some(1.5), Some(2.5)], 1), Some(0.5));
    }

    #[test]
    fn a_side_held_at_its_end_comes_back_in_step() {
        let mut link = Link::default();
        link.follow([Some(0.0), Some(0.0)], 0);
        assert_eq!(link.follow([Some(9.0), Some(0.0)], 0), Some(9.0));
        // The right document has only four pages.
        assert_eq!(link.follow([Some(9.0), Some(4.0)], 0), None);
        assert_eq!(link.follow([Some(3.0), Some(4.0)], 0), Some(3.0));
    }

    #[test]
    fn a_side_opened_in_place_of_another_starts_a_new_distance() {
        let mut link = Link::default();
        link.follow([Some(0.0), Some(5.0)], 0);
        link.follow([Some(0.0), None], 0);
        assert_eq!(link.follow([Some(2.0), Some(2.0)], 0), None);
        assert_eq!(link.follow([Some(3.0), Some(2.0)], 0), Some(3.0));
    }
}
