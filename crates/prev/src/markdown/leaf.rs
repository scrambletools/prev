//! A paragraph drawn as iced's rich text draws it, with a caret, selection and typing while it is edited.

use std::any::Any;
use std::ops::Range;

use iced::advanced::graphics::text::cosmic_text::{Affinity, Buffer, Cursor, LayoutRun};
use iced::advanced::input_method::{self, InputMethod};
use iced::advanced::layout::{self, Layout};
use iced::advanced::mouse;
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::text::{self as core_text, Paragraph as _};
use iced::advanced::widget::operation::{Outcome, Scrollable};
use iced::advanced::widget::{Operation, Tree, Widget, operation, tree};
use iced::advanced::{Clipboard, Shell, clipboard};
use iced::keyboard::{self, key};
use iced::time::{Duration, Instant};
use iced::widget::Id;
use iced::widget::markdown::Uri;
use iced::widget::text::{Alignment, LineHeight, Shaping, Span, Wrapping};
use iced::{
    Color, Element, Event, Length, Padding, Pixels, Point, Rectangle, Size, Theme, Vector,
    alignment, window,
};
use unicode_segmentation::UnicodeSegmentation;

use super::inline::{EMPTY, Toggle};
use crate::ui::mobile;

type Paragraph = <iced::Renderer as core_text::Renderer>::Paragraph;

const BLINK_MILLIS: u128 = 500;

/// The space between a selection and the bar over it.
const BAR_GAP: f32 = 6.0;

/// The space between a link and its Go button, which keeps the button while the pointer crosses it.
const GO_GAP: f32 = 4.0;

/// How long the Go button stays after the pointer leaves its link, for it to reach the button across other text.
const GO_GRACE: Duration = Duration::from_millis(400);

/// What a key, click or typing asks of the paragraph being edited.
#[derive(Debug, Clone, PartialEq)]
pub enum Edit {
    /// The caret moved; `anchor` is the other end of the selection.
    Select {
        caret: usize,
        anchor: Option<usize>,
    },
    /// Typed or pasted text, in place of the selection.
    Insert(String),
    /// Removes the shown bytes.
    Delete(Range<usize>),
    /// Backspace, or with `forward` Delete, at the caret or of the selection; a `word` at a time.
    Erase {
        forward: bool,
        word: bool,
    },
    /// Backspace at the start, or with `forward` Delete at the end.
    Join {
        forward: bool,
    },
    /// Enter, or with `hard` Shift+Enter.
    Split {
        hard: bool,
    },
    Style(Toggle),
    /// Takes every style but links off the selection.
    Plain,
    /// Asks for an address to link the selection to, or to change its link.
    Link,
    /// The caret went past the paragraph's edge.
    Leave(Leave),
    /// Escape, or a press outside the paragraph.
    Exit,
    /// A drag went on past the paragraph's bottom, or with `down` false its top; `anchor` to `caret` is its part of the selection.
    Past {
        caret: usize,
        anchor: Option<usize>,
        down: bool,
    },
    /// A press that may drag on into other paragraphs went down, or was let go.
    Drag(bool),
    /// Copy, or with `cut` cut, a selection that reaches into other paragraphs.
    Copy {
        cut: bool,
    },
    /// An arrow ends a selection that reaches into other paragraphs at its end, or with `forward` false its start.
    Collapse {
        forward: bool,
    },
    /// A double-click on an empty paragraph asks for the format bar there.
    Bar,
    /// Tab, or with `back` Shift+Tab, which move between a table's cells.
    Tab {
        back: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Leave {
    /// To the paragraph above, at this x in the window.
    Up(f32),
    Down(f32),
    /// To the end of the paragraph before.
    Back,
    /// To the start of the paragraph after.
    Forward,
}

/// Where the caret goes in a paragraph arrived at from another.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Arrive {
    /// On its last line, at this x in the window.
    Bottom(f32),
    Top(f32),
}

pub struct Editing<'a, Message> {
    pub caret: usize,
    pub anchor: Option<usize>,
    pub arrive: Option<Arrive>,
    /// Counts the times editing started, so focus lost in one doesn't carry into the next.
    pub session: u64,
    pub caret_color: Color,
    pub selection_color: Color,
    /// The selection goes on into other paragraphs: after this one, or with false before it.
    pub reach: Option<bool>,
    pub on_edit: Box<dyn Fn(Edit) -> Message + 'a>,
}

/// What a press or drag at a shown byte of the paragraph asks of the window.
type AtOffset<'a, Message> = Box<dyn Fn(usize) -> Message + 'a>;

pub struct Leaf<'a, Message> {
    spans: Vec<Span<'static, Uri>>,
    size: Pixels,
    font: Option<iced::Font>,
    on_link_click: Box<dyn Fn(Uri) -> Message + 'a>,
    /// A press on the paragraph while it isn't being edited, with where in its text.
    on_press: Option<AtOffset<'a, Message>>,
    /// A drag from another paragraph, before this one or with false after it, reached here, with where in its text.
    on_sweep: Option<(bool, AtOffset<'a, Message>)>,
    /// The part a selection that reaches into other paragraphs takes in, whether it goes on past the end, and its color.
    selected: Option<(Range<usize>, bool, Color)>,
    /// A line of code, which takes presses beside it and never moves to the right edge.
    wide: bool,
    /// The least width the paragraph takes, so an empty table cell can still be clicked.
    min_width: f32,
    /// As wide as what holds it, as an empty table cell is as wide as its column.
    fill: bool,
    editing: Option<Editing<'a, Message>>,
    /// Shown over the selection while it is edited, once the pointer lets go.
    bar: Option<Element<'a, Message>>,
    /// The bar has the keys, so it shows while the paragraph doesn't, and Escape sends this.
    on_escape: Option<Box<dyn Fn() -> Message + 'a>>,
    /// The button beside the link under the pointer, which follows it, as a press in the text edits it.
    go: Option<Element<'a, ()>>,
    /// Its place among the paragraphs, for fingers to be found in.
    place: Option<usize>,
    /// A press on a link follows it, and doesn't edit.
    follows: bool,
}

pub fn leaf<'a, Message>(
    spans: Vec<Span<'static, Uri>>,
    size: impl Into<Pixels>,
    on_link_click: impl Fn(Uri) -> Message + 'a,
) -> Leaf<'a, Message> {
    Leaf {
        spans,
        size: size.into(),
        font: None,
        on_link_click: Box::new(on_link_click),
        on_press: None,
        on_sweep: None,
        selected: None,
        wide: false,
        min_width: 0.0,
        fill: false,
        editing: None,
        bar: None,
        on_escape: None,
        go: None,
        place: None,
        follows: false,
    }
}

impl<'a, Message> Leaf<'a, Message> {
    pub fn font(mut self, font: iced::Font) -> Self {
        self.font = Some(font);
        self
    }

    pub fn on_press(mut self, on_press: impl Fn(usize) -> Message + 'a) -> Self {
        self.on_press = Some(Box::new(on_press));
        self
    }

    pub fn wide(mut self) -> Self {
        self.wide = true;
        self
    }

    pub fn fill(mut self) -> Self {
        self.fill = true;
        self
    }

    pub fn min_width(mut self, width: f32) -> Self {
        self.min_width = width;
        self
    }

    pub fn sweeping(mut self, after: bool, on_sweep: impl Fn(usize) -> Message + 'a) -> Self {
        self.on_sweep = Some((after, Box::new(on_sweep)));
        self
    }

    pub fn selected(mut self, range: Range<usize>, through: bool, color: Color) -> Self {
        self.selected = Some((range, through, color));
        self
    }

    pub fn editing(mut self, editing: Editing<'a, Message>) -> Self {
        self.editing = Some(editing);
        self
    }

    pub fn bar(mut self, bar: impl Into<Element<'a, Message>>) -> Self {
        self.bar = Some(bar.into());
        self
    }

    pub fn bar_keys(mut self, on_escape: impl Fn() -> Message + 'a) -> Self {
        self.on_escape = Some(Box::new(on_escape));
        self
    }

    pub fn go(mut self, button: impl Into<Element<'a, ()>>) -> Self {
        self.go = Some(button.into());
        self
    }

    pub fn place(mut self, place: usize) -> Self {
        self.place = Some(place);
        self
    }

    pub fn follows(mut self) -> Self {
        self.follows = true;
        self
    }

    fn links_open(&self, state: &State) -> bool {
        self.follows || !self.editable() || state.modifiers.command()
    }

    fn editable(&self) -> bool {
        self.on_press.is_some() || self.editing.is_some()
    }
}

struct State {
    spans: Vec<Span<'static, Uri>>,
    paragraph: Paragraph,
    text: String,
    hovered_link: Option<usize>,
    link_pressed: Option<usize>,
    modifiers: keyboard::Modifiers,
    last_click: Option<mouse::Click>,
    /// The selection's fixed end while the pointer drags.
    drag: Option<usize>,
    /// Where a plain press that may start a drag went down, from the text's corner.
    pressed: Option<Point>,
    /// The left button is down, wherever it went down.
    held: bool,
    /// The part of the selection last asked for while the drag was past the paragraph, and whether below it.
    past: Option<((usize, Option<usize>), bool)>,
    /// Where a drag from another paragraph was last said to reach here.
    swept_to: Option<usize>,
    /// When the caret last moved, for its blinking.
    moved: Instant,
    now: Instant,
    window_focused: bool,
    editing: bool,
    session: u64,
    /// The session in which another widget took the focus.
    blurred: Option<u64>,
    preedit: Option<input_method::Preedit>,
    /// The x the caret keeps to going up and down.
    goal_x: Option<f32>,
    /// The caret and selection's other end the window last gave.
    given: (usize, Option<usize>),
    /// Those the paragraph asked for since, which keys pressed before the window shows them start from.
    asked: Option<(usize, Option<usize>)>,
    /// The editing session whose arrival from another paragraph was placed.
    arrived: Option<u64>,
    /// The width the text was laid out in; right to left lines end at its right edge.
    width: f32,
    /// Presses beside the text, on either side, are the paragraph's.
    wide: bool,
    /// The side of a change in direction the caret at this offset shows on, as clicked or moved to.
    lean: Option<(usize, Affinity)>,
    /// The spans of the link that shows its Go button.
    link_shown: Option<Range<usize>>,
    /// The pointer is on the Go button or the gap before it.
    over_go: bool,
    /// A press went into the link under the pointer, which keeps its button away until the pointer leaves.
    link_dismissed: bool,
    /// When the pointer left the link whose button shows.
    link_left: Option<Instant>,
    place: Option<usize>,
    /// Changes were asked for since the text was laid out.
    ahead: bool,
}

impl State {
    fn new() -> Self {
        let now = Instant::now();
        State {
            spans: Vec::new(),
            paragraph: Paragraph::default(),
            text: String::new(),
            hovered_link: None,
            link_pressed: None,
            modifiers: keyboard::Modifiers::default(),
            last_click: None,
            drag: None,
            pressed: None,
            held: false,
            past: None,
            swept_to: None,
            moved: now,
            now,
            window_focused: true,
            editing: false,
            session: 0,
            blurred: None,
            preedit: None,
            goal_x: None,
            given: (0, None),
            asked: None,
            arrived: None,
            width: 0.0,
            wide: false,
            lean: None,
            link_shown: None,
            over_go: false,
            link_dismissed: false,
            link_left: None,
            place: None,
            ahead: false,
        }
    }

    /// The spans of the link at `position`, from the text's corner.
    fn link_at(&self, position: Point) -> Option<Range<usize>> {
        // Measured by the link's lines, as iced finds no span in the far half of a paragraph's last letter.
        let mut start = 0;
        while let Some(span) = self.spans.get(start) {
            let Some(link) = &span.link else {
                start += 1;
                continue;
            };
            let end = (start + 1..self.spans.len())
                .find(|index| self.spans[*index].link.as_ref() != Some(link))
                .unwrap_or(self.spans.len());
            if self
                .span_lines(start..end)
                .iter()
                .any(|line| line.contains(position))
            {
                return Some(start..end);
            }
            start = end;
        }
        None
    }

    /// The parts of the lines that the spans `spans` take, from the text's corner, top to bottom.
    fn span_lines(&self, spans: Range<usize>) -> Vec<Rectangle> {
        // Measured as a selection, since iced's span bounds misplace text that reads right to left.
        let length = |spans: &[Span<'static, Uri>]| -> usize {
            spans.iter().map(|span| span.text.len()).sum()
        };
        let start = length(self.spans.get(..spans.start).unwrap_or_default());
        let end = start + length(self.spans.get(spans).unwrap_or_default());
        let mut lines: Vec<Rectangle> = Vec::new();
        for region in self.selection(start, end) {
            match lines
                .iter_mut()
                .find(|line| (line.y - region.y).abs() < 0.5)
            {
                Some(line) => *line = line.union(&region),
                None => lines.push(region),
            }
        }
        lines.sort_by(|above, below| above.y.total_cmp(&below.y));
        lines
    }

    /// Where the paragraph takes presses: its whole width, past where its text ends.
    fn area(&self, bounds: Rectangle) -> Rectangle {
        if self.wide {
            return Rectangle {
                x: bounds.x - 1.0e5,
                width: 2.0e5,
                ..bounds
            };
        }
        Rectangle {
            width: bounds.width.max(self.width),
            ..bounds
        }
    }

    fn focused(&self) -> bool {
        self.editing && self.blurred != Some(self.session)
    }

    fn caret_visible(&self) -> bool {
        self.window_focused
            && (self.now.saturating_duration_since(self.moved).as_millis() / BLINK_MILLIS)
                .is_multiple_of(2)
    }

    fn buffer(&self) -> &Buffer {
        self.paragraph.buffer()
    }

    fn to_cursor(&self, at: usize) -> Cursor {
        let at = at.min(self.text.len());
        let line = self.text[..at].matches('\n').count();
        let start = self.text[..at].rfind('\n').map_or(0, |index| index + 1);
        Cursor::new(line, at - start)
    }

    fn to_offset(&self, cursor: Cursor) -> usize {
        let start = self
            .text
            .split('\n')
            .take(cursor.line)
            .map(|line| line.len() + 1)
            .sum::<usize>();
        let mut at = (start + cursor.index).min(self.text.len());
        while !self.text.is_char_boundary(at) {
            at -= 1;
        }
        at
    }

    /// The text offset nearest to `point`, relative to the paragraph, and the side it leans to.
    fn hit(&self, point: Point) -> (usize, Affinity) {
        let lines: Vec<_> = self
            .buffer()
            .layout_runs()
            .map(|run| (run.line_top + run.line_height, run.line_i))
            .collect();
        let Some(line) = lines
            .iter()
            .position(|(bottom, _)| point.y < *bottom)
            .or(lines.len().checked_sub(1))
        else {
            return (0, Affinity::After);
        };
        let cells = self.cells(line).unwrap_or_default();
        let Some(last) = cells.last() else {
            return (
                self.to_offset(Cursor::new(lines[line].1, 0)),
                Affinity::After,
            );
        };
        // The caret goes to the nearer side of the character under the point, leaning to it.
        match cells.iter().find(|cell| point.x < cell.right) {
            Some(cell) if point.x < (cell.left + cell.right) / 2.0 => cell.left_edge(),
            Some(cell) => cell.right_edge(),
            None => last.right_edge(),
        }
    }

    /// Takes the caret to the offset at `point`, leaning as it was clicked.
    fn hit_lean(&mut self, point: Point) -> usize {
        let (offset, affinity) = self.hit(point);
        self.lean = Some((offset, affinity));
        offset
    }

    /// The caret at `at`: its x, the top of its line and the line's height, and which line it is.
    fn caret_at(&self, at: usize) -> Option<(f32, f32, f32, usize)> {
        let cursor = self.to_cursor(at);
        let affinity = self.leaning(at);
        let mut end = None;
        for (index, run) in self.buffer().layout_runs().enumerate() {
            match caret_x(&cursor, &run, affinity) {
                Some((left, false)) => return Some((left, run.line_top, run.line_height, index)),
                Some((left, true)) if end.is_none() => {
                    end = Some((left, run.line_top, run.line_height, index))
                }
                _ => {}
            }
        }
        end
    }

    /// Where to type `typed` at the caret at `at` so it shows there, beside a character that reads its way.
    fn typing_at(&self, at: usize, typed: &str) -> usize {
        let Some(rtl) = crate::ui::dir::text_direction(typed) else {
            return at;
        };
        let Some((left, _, _, line)) = self.caret_at(at) else {
            return at;
        };
        let Some(run) = self.buffer().layout_runs().nth(line) else {
            return at;
        };
        run.glyphs
            .iter()
            .filter(|glyph| glyph.level.is_rtl() == rtl)
            .find_map(|glyph| {
                let on_right = (glyph.x - left).abs() < 0.5;
                let on_left = (glyph.x + glyph.w - left).abs() < 0.5;
                // A right to left character starts on its right side and ends on its left.
                match (on_right, on_left) {
                    (true, _) => Some(if rtl { glyph.end } else { glyph.start }),
                    (_, true) => Some(if rtl { glyph.start } else { glyph.end }),
                    _ => None,
                }
            })
            .map_or(at, |index| self.to_offset(Cursor::new(run.line_i, index)))
    }

    /// The characters on line `line` as shown, from left to right.
    fn cells(&self, line: usize) -> Option<Vec<Cell>> {
        let run = self.buffer().layout_runs().nth(line)?;
        let base = self.to_offset(Cursor::new(run.line_i, 0));
        // A character drawn as several glyphs, like a letter and its marks, is one cluster.
        let mut clusters: Vec<(f32, f32, Range<usize>, bool)> = Vec::new();
        for glyph in run.glyphs {
            match clusters.last_mut() {
                Some((left, right, range, _)) if *range == (glyph.start..glyph.end) => {
                    *left = left.min(glyph.x);
                    *right = right.max(glyph.x + glyph.w);
                }
                _ => clusters.push((
                    glyph.x,
                    glyph.x + glyph.w,
                    glyph.start..glyph.end,
                    glyph.level.is_rtl(),
                )),
            }
        }
        let mut cells = Vec::new();
        for (left, right, range, rtl) in clusters {
            let pieces: Vec<_> = run.text[range.clone()].grapheme_indices(true).collect();
            let width = (right - left) / pieces.len().max(1) as f32;
            for (index, (offset, grapheme)) in pieces.into_iter().enumerate() {
                let from = if rtl {
                    right - width * (index + 1) as f32
                } else {
                    left + width * index as f32
                };
                let start = base + range.start + offset;
                cells.push(Cell {
                    left: from,
                    right: from + width,
                    range: start..start + grapheme.len(),
                    rtl,
                    class: Class::of(grapheme),
                });
            }
        }
        cells.sort_by(|first, second| first.left.total_cmp(&second.left));
        Some(cells)
    }

    /// The caret at `at` moved past one character, or a word, to the left or right as shown; none at the line's edge.
    fn step(
        &self,
        line: usize,
        at: usize,
        rightward: bool,
        word: bool,
    ) -> Option<(usize, Affinity)> {
        let cells = self.cells(line)?;
        let here = (at, self.leaning(at));
        let boundary = |index: usize| {
            if index == 0 {
                cells.first().map_or(0.0, |cell| cell.left)
            } else {
                cells[index - 1].right
            }
        };
        let shown = self.caret_at(at).map_or(0.0, |caret| caret.0);
        let mut index = (0..=cells.len())
            .find(|&index| {
                (index > 0 && cells[index - 1].right_edge() == here)
                    || cells
                        .get(index)
                        .is_some_and(|cell| cell.left_edge() == here)
            })
            .or_else(|| {
                (0..=cells.len()).min_by(|first, second| {
                    (boundary(*first) - shown)
                        .abs()
                        .total_cmp(&(boundary(*second) - shown).abs())
                })
            })?;
        let mut crossed = None;
        let mut class = None;
        loop {
            let cell = if rightward {
                cells.get(index)
            } else {
                index
                    .checked_sub(1)
                    .and_then(|previous| cells.get(previous))
            };
            let Some(cell) = cell else { break };
            // A word step goes over spaces, then over one run of letters or of other marks.
            if class.is_some_and(|class| class != cell.class) {
                break;
            }
            if word && cell.class != Class::Blank {
                class = Some(cell.class);
            }
            index = if rightward { index + 1 } else { index - 1 };
            crossed = Some(cell);
            if !word {
                break;
            }
        }
        crossed.map(|cell| {
            if rightward {
                cell.right_edge()
            } else {
                cell.left_edge()
            }
        })
    }

    /// The caret entering line `line` from its start, or with `start` false from its end, in reading order.
    fn line_edge(&self, line: usize, start: bool) -> Option<(usize, Affinity)> {
        let run = self.buffer().layout_runs().nth(line)?;
        let begin = self.to_offset(Cursor::new(run.line_i, 0));
        let cells = self.cells(line)?;
        let (Some(first), Some(last)) = (cells.first(), cells.last()) else {
            return Some((begin, Affinity::After));
        };
        Some(if start != run.rtl {
            first.left_edge()
        } else {
            last.right_edge()
        })
    }

    /// The side of a change in direction the caret at `at` shows on.
    fn leaning(&self, at: usize) -> Affinity {
        match self.lean {
            Some((offset, affinity)) if offset == at => affinity,
            _ => Affinity::Before,
        }
    }

    fn runs(&self) -> Vec<(usize, usize, f32, f32, bool)> {
        self.buffer()
            .layout_runs()
            .map(|run| {
                let line = self.to_offset(Cursor::new(run.line_i, 0));
                let start = run
                    .glyphs
                    .iter()
                    .map(|glyph| glyph.start)
                    .min()
                    .unwrap_or(0);
                let end = run.glyphs.iter().map(|glyph| glyph.end).max().unwrap_or(0);
                (
                    line + start,
                    line + end,
                    run.line_top,
                    run.line_height,
                    run.rtl,
                )
            })
            .collect()
    }

    /// The rectangles that cover the text between `start` and `end`, character by character as shown.
    fn selection(&self, start: usize, end: usize) -> Vec<Rectangle> {
        let (first, last) = (self.to_cursor(start), self.to_cursor(end));
        let mut rectangles = Vec::new();
        for (line, run) in self.buffer().layout_runs().enumerate() {
            if run.line_i < first.line || run.line_i > last.line {
                continue;
            }
            // An empty line inside the selection shows as a sliver.
            if run.glyphs.is_empty() && run.line_i > first.line && run.line_i < last.line {
                rectangles.push(Rectangle::new(
                    Point::new(0.0, run.line_top),
                    Size::new(run.line_height / 4.0, run.line_height),
                ));
                continue;
            }
            let mut spans: Vec<(f32, f32)> = Vec::new();
            for cell in self.cells(line).unwrap_or_default() {
                if cell.range.start < start || cell.range.end > end {
                    continue;
                }
                match spans.last_mut() {
                    Some((_, right)) if (cell.left - *right).abs() < 0.5 => *right = cell.right,
                    _ => spans.push((cell.left, cell.right)),
                }
            }
            rectangles.extend(spans.into_iter().map(|(left, right)| {
                Rectangle::new(
                    Point::new(left, run.line_top),
                    Size::new((right - left).max(1.0), run.line_height),
                )
            }));
        }
        rectangles
    }

    /// The edge the selection `range` starts at, or with `first` false ends at, as tall as its line.
    fn end_line(&self, range: Range<usize>, first: bool) -> Option<Rectangle> {
        let marks = self.selection(range.start, range.end);
        let mark = if first { marks.first() } else { marks.last() };
        let Some(mark) = mark.filter(|_| !range.is_empty()) else {
            let at = if first { range.start } else { range.end };
            let (left, top, height, _) = self.caret_at(at)?;
            return Some(Rectangle::new(
                Point::new(left, top),
                Size::new(0.0, height),
            ));
        };
        let rtl = (self.runs().iter()).any(|run| run.4 && (run.2 - mark.y).abs() < 0.5);
        let x = if rtl == first {
            mark.x + mark.width
        } else {
            mark.x
        };
        Some(Rectangle::new(
            Point::new(x, mark.y),
            Size::new(0.0, mark.height),
        ))
    }

    /// The point before the paragraph's first character, or with `end` after its last, in reading order.
    fn corner(&self, end: bool) -> Option<Point> {
        let runs = self.buffer().layout_runs();
        let run = if end {
            runs.last()
        } else {
            runs.into_iter().next()
        }?;
        let far = 1.0e6;
        let x = if run.rtl == end { -far } else { far };
        Some(Point::new(x, run.line_top + run.line_height / 2.0))
    }

    /// The paragraph's part of a selection dragged from `from` on past its end, or with `down` false past its start.
    fn part_past(&self, down: bool, from: usize) -> (usize, Option<usize>) {
        let Some(corner) = self.corner(down) else {
            return (from, None);
        };
        match self.pressed {
            Some(pressed) => match self.swept(pressed, corner) {
                Some((anchor, caret)) => (caret, Some(anchor)),
                None => (from, None),
            },
            None => (if down { self.text.len() } else { 0 }, Some(from)),
        }
    }

    /// Where a selection reaching in from a paragraph before this one, or with `after` false after it, ends at `point`.
    fn reach_to(&self, point: Point, after: bool) -> usize {
        let fallback = if after { 0 } else { self.text.len() };
        self.corner(!after)
            .and_then(|corner| self.swept(corner, point))
            .map_or(fallback, |(_, caret)| caret)
    }

    /// A sliver after the paragraph's last character, where a selection goes on past its end.
    fn end_mark(&self, size: f32) -> Option<Rectangle> {
        let run = self.buffer().layout_runs().last()?;
        let width = size / 3.0;
        let left = run
            .glyphs
            .iter()
            .map(|glyph| glyph.x)
            .fold(f32::MAX, f32::min);
        let right = run
            .glyphs
            .iter()
            .map(|glyph| glyph.x + glyph.w)
            .fold(0.0, f32::max);
        let x = match (run.glyphs.is_empty(), run.rtl) {
            (true, _) => 0.0,
            (false, true) => left - width,
            (false, false) => right,
        };
        Some(Rectangle::new(
            Point::new(x, run.line_top),
            Size::new(width, run.line_height),
        ))
    }

    /// The selection a drag from `from` to `to` makes, as its anchor and caret: what the pointer went over, grown
    /// where the direction changes until it shows as one block.
    fn swept(&self, from: Point, to: Point) -> Option<(usize, usize)> {
        let lines: Vec<(f32, bool)> = self
            .buffer()
            .layout_runs()
            .map(|run| (run.line_top + run.line_height, run.rtl))
            .collect();
        let line_of = |point: Point| {
            lines
                .iter()
                .position(|(bottom, _)| point.y < *bottom)
                .unwrap_or(lines.len().saturating_sub(1))
        };
        let (first, last) = (line_of(from), line_of(to));
        let rtl = lines.get(first).is_some_and(|line| line.1);
        let forward = last > first || (last == first && (to.x > from.x) != rtl);
        let (upper, lower) = if forward { (from, to) } else { (to, from) };
        let (upper_line, lower_line) = (line_of(upper), line_of(lower));
        let (mut low, mut high) = (usize::MAX, 0);
        for (line, &(_, rtl)) in lines
            .iter()
            .enumerate()
            .take(lower_line + 1)
            .skip(upper_line)
        {
            for cell in self.cells(line)? {
                let middle = (cell.left + cell.right) / 2.0;
                // Whether the character comes after `point` in reading order.
                let after = |point: Point| {
                    if rtl {
                        middle < point.x
                    } else {
                        middle > point.x
                    }
                };
                if (line != upper_line || after(upper)) && (line != lower_line || !after(lower)) {
                    low = low.min(cell.range.start);
                    high = high.max(cell.range.end);
                }
            }
        }
        if low >= high {
            return None;
        }
        // A character shown between two selected ones is selected too, so the selection is one block on each line.
        loop {
            let mut grown = false;
            for line in 0..lines.len() {
                let cells = self.cells(line)?;
                let (from, to) = (low, high);
                let inside = |cell: &Cell| from <= cell.range.start && cell.range.end <= to;
                let (Some(first), Some(last)) = (
                    cells.iter().position(inside),
                    cells.iter().rposition(inside),
                ) else {
                    continue;
                };
                for cell in &cells[first..=last] {
                    if !inside(cell) {
                        low = low.min(cell.range.start);
                        high = high.max(cell.range.end);
                        grown = true;
                    }
                }
            }
            if !grown {
                break;
            }
        }
        Some(if forward { (low, high) } else { (high, low) })
    }
}

/// What a character is, for stepping over words.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Class {
    Blank,
    Letter,
    Other,
}

impl Class {
    fn of(grapheme: &str) -> Self {
        if grapheme.trim().is_empty() {
            Self::Blank
        } else if grapheme
            .chars()
            .next()
            .is_some_and(|character| character.is_alphanumeric() || character == '_')
        {
            Self::Letter
        } else {
            Self::Other
        }
    }
}

/// One character as shown on a line: where it is drawn and where it is in the text.
struct Cell {
    left: f32,
    right: f32,
    range: Range<usize>,
    rtl: bool,
    class: Class,
}

impl Cell {
    /// The caret at the character's left edge, leaning to it.
    fn left_edge(&self) -> (usize, Affinity) {
        if self.rtl {
            (self.range.end, Affinity::Before)
        } else {
            (self.range.start, Affinity::After)
        }
    }

    /// The caret at the character's right edge, leaning to it.
    fn right_edge(&self) -> (usize, Affinity) {
        if self.rtl {
            (self.range.start, Affinity::After)
        } else {
            (self.range.end, Affinity::Before)
        }
    }
}

/// Where the text is: inside the whole width, against its right edge, for a paragraph that reads right to left.
fn text_bounds(layout: Layout<'_>) -> Rectangle {
    layout
        .children()
        .next()
        .map_or_else(|| layout.bounds(), |text| text.bounds())
}

/// Where the caret at `cursor` stands in `run`, if the run holds it, and whether that is the run's end.
fn caret_x(cursor: &Cursor, run: &LayoutRun, affinity: Affinity) -> Option<(f32, bool)> {
    if cursor.line != run.line_i {
        return None;
    }
    let Some(end) = run.glyphs.iter().map(|glyph| glyph.end).max() else {
        return Some((if run.rtl { run.line_w } else { 0.0 }, false));
    };
    let at = cursor.index;
    // Where the text changes direction, the caret shows beside the character it leans to.
    let (first, second) = match affinity {
        Affinity::Before => (true, false),
        Affinity::After => (false, true),
    };
    if let Some(left) = edge(run, at, first).or_else(|| edge(run, at, second)) {
        return Some((left, at == end));
    }
    let glyph = run
        .glyphs
        .iter()
        .find(|glyph| glyph.start < at && at < glyph.end)?;
    let cluster = &run.text[glyph.start..glyph.end];
    let total = cluster.graphemes(true).count().max(1);
    let before = cluster
        .grapheme_indices(true)
        .filter(|(offset, _)| glyph.start + offset < at)
        .count();
    let offset = glyph.w * before as f32 / total as f32;
    let left = if glyph.level.is_rtl() {
        glyph.x + glyph.w - offset
    } else {
        glyph.x + offset
    };
    Some((left, false))
}

/// The x of the edge at offset `at` of the character ending there, or with `ending` false, starting there.
fn edge(run: &LayoutRun, at: usize, ending: bool) -> Option<f32> {
    run.glyphs
        .iter()
        .filter(|glyph| {
            if ending {
                glyph.end == at
            } else {
                glyph.start == at
            }
        })
        .map(|glyph| {
            let right = glyph.level.is_rtl() != ending;
            (right, if right { glyph.x + glyph.w } else { glyph.x })
        })
        .reduce(|first, second| {
            if first.0 {
                (true, first.1.max(second.1))
            } else {
                (false, first.1.min(second.1))
            }
        })
        .map(|(_, left)| left)
}

fn shaped(spans: &[Span<'static, Uri>], bounds: Size, size: Pixels, font: iced::Font) -> Paragraph {
    Paragraph::with_spans(core_text::Text {
        content: spans,
        bounds,
        size,
        line_height: LineHeight::default(),
        font,
        align_x: Alignment::Default,
        align_y: alignment::Vertical::Top,
        shaping: Shaping::Advanced,
        wrapping: Wrapping::default(),
    })
}

impl operation::Focusable for State {
    fn is_focused(&self) -> bool {
        self.focused()
    }

    fn focus(&mut self) {
        self.blurred = None;
        self.moved = Instant::now();
    }

    fn unfocus(&mut self) {
        self.blurred = Some(self.session);
    }
}

pub fn previous(text: &str, at: usize, word: bool) -> usize {
    if word {
        return text[..at]
            .split_word_bound_indices()
            .rev()
            .find(|(_, piece)| !piece.trim().is_empty())
            .map_or(0, |(offset, _)| offset);
    }
    text[..at]
        .grapheme_indices(true)
        .next_back()
        .map_or(0, |(offset, _)| offset)
}

pub fn next(text: &str, at: usize, word: bool) -> usize {
    if word {
        return text[at..]
            .split_word_bound_indices()
            .find(|(_, piece)| !piece.trim().is_empty())
            .map_or(text.len(), |(offset, piece)| at + offset + piece.len());
    }
    text[at..]
        .graphemes(true)
        .next()
        .map_or(at, |grapheme| at + grapheme.len())
}

/// The word at `at`, or the space there if there is no word.
pub fn word_at(text: &str, at: usize) -> Range<usize> {
    let mut found = at..at;
    for (offset, piece) in text.split_word_bound_indices() {
        let range = offset..offset + piece.len();
        if range.start <= at && at <= range.end {
            found = range.clone();
            if !piece.trim().is_empty() && at < range.end {
                break;
            }
        }
    }
    found
}

impl<Message> Leaf<'_, Message> {
    /// What a key press asks for, if the paragraph takes it.
    fn key(
        &self,
        state: &mut State,
        (caret, anchor): (usize, Option<usize>),
        press: &keyboard::Event,
        clipboard: &mut dyn Clipboard,
    ) -> Option<Edit> {
        let keyboard::Event::KeyPressed {
            key,
            modified_key,
            physical_key,
            modifiers,
            text,
            ..
        } = press
        else {
            return None;
        };
        let caret = caret.min(state.text.len());
        let selected = anchor
            .filter(|anchor| *anchor != caret)
            .map(|anchor| anchor.min(caret)..anchor.max(caret).min(state.text.len()));
        let named = match modified_key.as_ref() {
            keyboard::Key::Named(named) => Some(named),
            _ => None,
        };
        // A selection that reaches into other paragraphs is the window's to copy, cut, delete and end.
        if self
            .editing
            .as_ref()
            .is_some_and(|editing| editing.reach.is_some())
        {
            if modifiers.command()
                && let Some(letter @ ('c' | 'x')) = key.to_latin(*physical_key)
            {
                return Some(Edit::Copy { cut: letter == 'x' });
            }
            match named {
                Some(key::Named::Backspace | key::Named::Delete) => {
                    return Some(Edit::Delete(selected.unwrap_or(caret..caret)));
                }
                Some(
                    named @ (key::Named::ArrowLeft
                    | key::Named::ArrowRight
                    | key::Named::ArrowUp
                    | key::Named::ArrowDown
                    | key::Named::Home
                    | key::Named::End),
                ) => {
                    if modifiers.shift() {
                        return None;
                    }
                    let rtl = state
                        .buffer()
                        .layout_runs()
                        .next()
                        .is_some_and(|run| run.rtl);
                    let forward = match named {
                        key::Named::ArrowRight => !rtl,
                        key::Named::ArrowLeft => rtl,
                        key::Named::ArrowDown | key::Named::End => true,
                        _ => false,
                    };
                    return Some(Edit::Collapse { forward });
                }
                _ => {}
            }
        }
        if modifiers.command() {
            match key.to_latin(*physical_key) {
                Some('c') | Some('x') => {
                    let range = selected?;
                    clipboard.write(
                        clipboard::Kind::Standard,
                        state.text[range.clone()].to_owned(),
                    );
                    return Some(if key.to_latin(*physical_key) == Some('x') {
                        Edit::Delete(range)
                    } else {
                        Edit::Select { caret, anchor }
                    });
                }
                Some('v') if !modifiers.alt() => {
                    let pasted = clipboard.read(clipboard::Kind::Standard)?;
                    let pasted = pasted.replace("\r\n", " ").replace(['\n', '\r'], " ");
                    return Some(Edit::Insert(pasted));
                }
                Some('a') => {
                    return Some(Edit::Select {
                        caret: state.text.len(),
                        anchor: Some(0),
                    });
                }
                Some('b') => return Some(Edit::Style(Toggle::Strong)),
                Some('i') => return Some(Edit::Style(Toggle::Emphasis)),
                Some('k') => return Some(Edit::Link),
                _ => {}
            }
        }
        // An empty paragraph's placeholder is never stepped over or deleted on its own.
        if state.text == EMPTY && !modifiers.shift() && !state.ahead {
            match named {
                Some(key::Named::Backspace) => return Some(Edit::Join { forward: false }),
                Some(key::Named::Delete) => return Some(Edit::Join { forward: true }),
                Some(key::Named::ArrowLeft) => return Some(Edit::Leave(Leave::Back)),
                Some(key::Named::ArrowRight) => return Some(Edit::Leave(Leave::Forward)),
                _ => {}
            }
        }
        match named {
            Some(key::Named::Enter) => {
                return Some(Edit::Split {
                    hard: modifiers.shift(),
                });
            }
            Some(key::Named::Escape) => return Some(Edit::Exit),
            Some(key::Named::Tab) => {
                return Some(Edit::Tab {
                    back: modifiers.shift(),
                });
            }
            Some(key::Named::Backspace) => {
                return Some(match selected {
                    _ if state.ahead => Edit::Erase {
                        forward: false,
                        word: modifiers.jump(),
                    },
                    Some(range) => Edit::Delete(range),
                    None if caret == 0 => Edit::Join { forward: false },
                    None => Edit::Delete(previous(&state.text, caret, modifiers.jump())..caret),
                });
            }
            Some(key::Named::Delete) => {
                return Some(match selected {
                    _ if state.ahead => Edit::Erase {
                        forward: true,
                        word: modifiers.jump(),
                    },
                    Some(range) => Edit::Delete(range),
                    None if caret >= state.text.len() => Edit::Join { forward: true },
                    None => Edit::Delete(caret..next(&state.text, caret, modifiers.jump())),
                });
            }
            Some(named) => {
                if let Some(edit) = self.motion(state, (caret, anchor), selected, named, *modifiers)
                {
                    return Some(edit);
                }
            }
            None => {}
        }
        if modifiers.command() {
            return None;
        }
        let typed: String = text
            .as_deref()?
            .chars()
            .filter(|character| !character.is_control())
            .collect();
        (!typed.is_empty()).then_some(Edit::Insert(typed))
    }

    /// Gives a phone's keyboard the text around the caret.
    fn tell_keyboard(&self, state: &State, editing: &Editing<'_, Message>) {
        let text = if state.text == EMPTY { "" } else { &state.text };
        let caret = editing.caret.min(text.len());
        let anchor = editing.anchor.unwrap_or(caret).min(text.len());
        let (start, end) = (caret.min(anchor), caret.max(anchor));
        mobile::tell_keyboard(mobile::Edited {
            before: &text[..start],
            selected: &text[start..end],
            after: &text[end..],
            whole_graphemes: true,
        });
    }

    fn motion(
        &self,
        state: &mut State,
        (caret, anchor): (usize, Option<usize>),
        selected: Option<Range<usize>>,
        named: key::Named,
        modifiers: keyboard::Modifiers,
    ) -> Option<Edit> {
        let text = &state.text;
        let length = text.len();
        let runs = state.runs();
        let (left, _, _, line) = state.caret_at(caret).unwrap_or((0.0, 0.0, 0.0, 0));
        let rtl = runs.get(line).is_some_and(|run| run.4);
        let select = |target: usize| Edit::Select {
            caret: target,
            anchor: modifiers.shift().then(|| anchor.unwrap_or(caret)),
        };
        let vertical = matches!(named, key::Named::ArrowUp | key::Named::ArrowDown);
        if !vertical {
            state.goal_x = None;
        }
        let target = match named {
            key::Named::ArrowLeft | key::Named::ArrowRight => {
                let rightward = named == key::Named::ArrowRight;
                // Past a line's edge the caret goes on in reading order, so right is forward on a left to right line.
                let forward = rightward != rtl;
                if let Some(range) = &selected
                    && !modifiers.shift()
                {
                    let edge = if forward { range.end } else { range.start };
                    return Some(Edit::Select {
                        caret: edge,
                        anchor: None,
                    });
                }
                // The arrows go the way they point, through text of either direction.
                let stepped = state
                    .step(line, caret, rightward, modifiers.jump())
                    .or_else(|| {
                        let beside = if forward {
                            line.checked_add(1)
                        } else {
                            line.checked_sub(1)
                        };
                        let beside = beside?;
                        let entry = state.line_edge(beside, forward)?;
                        state.lean = Some(entry);
                        // Where a line wraps, its end shows at the next line's start, so the caret steps in one more.
                        if state
                            .caret_at(entry.0)
                            .is_some_and(|caret| caret.3 != beside)
                        {
                            state.step(beside, entry.0, rightward, false)
                        } else {
                            Some(entry)
                        }
                    });
                match stepped {
                    Some((target, affinity)) => {
                        state.lean = Some((target, affinity));
                        target
                    }
                    None if modifiers.shift() => {
                        if forward {
                            length
                        } else {
                            0
                        }
                    }
                    None => {
                        return Some(Edit::Leave(if forward {
                            Leave::Forward
                        } else {
                            Leave::Back
                        }));
                    }
                }
            }
            key::Named::ArrowUp | key::Named::ArrowDown => {
                let goal = state.goal_x.unwrap_or(left);
                state.goal_x = Some(goal);
                let down = named == key::Named::ArrowDown;
                let target = if down {
                    line.checked_add(1)
                } else {
                    line.checked_sub(1)
                };
                match target.and_then(|target| runs.get(target)) {
                    Some(&(_, _, top, height, _)) => {
                        state.hit_lean(Point::new(goal, top + height / 2.0))
                    }
                    None if modifiers.shift() => {
                        if down {
                            length
                        } else {
                            0
                        }
                    }
                    None => {
                        return Some(Edit::Leave(if down {
                            Leave::Down(goal)
                        } else {
                            Leave::Up(goal)
                        }));
                    }
                }
            }
            key::Named::Home if modifiers.command() => 0,
            key::Named::End if modifiers.command() => length,
            key::Named::Home => runs.get(line).map_or(0, |run| run.0),
            key::Named::End => runs.get(line).map_or(length, |run| run.1),
            _ => return None,
        };
        Some(select(target))
    }
}

impl<Message> Widget<Message, Theme, iced::Renderer> for Leaf<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::new())
    }

    fn children(&self) -> Vec<Tree> {
        let mut children: Vec<Tree> = self.bar.iter().map(Tree::new).collect();
        children.extend(self.go.iter().map(Tree::new));
        children
    }

    fn diff(&self, tree: &mut Tree) {
        // The bar and the Go button send different messages, so they can't be diffed as one list.
        let mut count = 0;
        if let Some(bar) = &self.bar {
            match tree.children.get_mut(count) {
                Some(child) => child.diff(bar),
                None => tree.children.push(Tree::new(bar)),
            }
            count += 1;
        }
        if let Some(go) = &self.go {
            match tree.children.get_mut(count) {
                Some(child) => child.diff(go),
                None => tree.children.push(Tree::new(go)),
            }
            count += 1;
        }
        tree.children.truncate(count);
    }

    fn size(&self) -> Size<Length> {
        let width = if self.fill {
            Length::Fill
        } else {
            Length::Shrink
        };
        Size::new(width, Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        use iced::advanced::text::Renderer as _;
        let state = tree.state.downcast_mut::<State>();
        state.wide = self.wide;
        state.place = self.place;
        state.ahead = false;
        let available = limits.max().width;
        state.width = if available.is_finite() {
            available
        } else {
            0.0
        };
        // As iced's rich text lays itself out, so the text sits in the same place.
        let node = layout::sized(limits, Length::Shrink, Length::Shrink, |limits| {
            let bounds = limits.max();
            let font = self.font.unwrap_or_else(|| renderer.default_font());
            if state.spans != self.spans {
                state.paragraph = shaped(&self.spans, bounds, self.size, font);
                state.spans.clone_from(&self.spans);
                state.link_shown = None;
                state.text = self.spans.iter().map(|span| span.text.as_ref()).collect();
            } else {
                match state.paragraph.compare(core_text::Text {
                    content: (),
                    bounds,
                    size: self.size,
                    line_height: LineHeight::default(),
                    font,
                    align_x: Alignment::Default,
                    align_y: alignment::Vertical::Top,
                    shaping: Shaping::Advanced,
                    wrapping: Wrapping::default(),
                }) {
                    core_text::Difference::None => {}
                    core_text::Difference::Bounds => state.paragraph.resize(bounds),
                    core_text::Difference::Shape => {
                        state.paragraph = shaped(&self.spans, bounds, self.size, font);
                    }
                }
            }
            let size = state.paragraph.min_bounds();
            let width = if self.fill && bounds.width.is_finite() {
                bounds.width
            } else {
                size.width
            };
            let size = Size::new(width.max(self.min_width), size.height);
            // A column draws nothing without width, and an empty paragraph's caret has to show.
            if self.editing.is_some() {
                Size::new(size.width.max(1.0), size.height)
            } else {
                size
            }
        });
        // A paragraph that reads right to left sits against the right edge, as in the source.
        let rtl = state
            .buffer()
            .layout_runs()
            .next()
            .is_some_and(|run| run.rtl);
        let size = node.size();
        if rtl && !self.wide && available.is_finite() && available > size.width {
            let text = node.move_to(Point::new(available - size.width, 0.0));
            return layout::Node::with_children(Size::new(available, size.height), vec![text]);
        }
        node
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        _renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        let state = tree.state.downcast_mut::<State>();
        let bounds = text_bounds(layout);
        if self.place.is_some() {
            operation.custom(None, bounds, state);
        }
        if let Some(editing) = &self.editing {
            if let Some((left, top, height, _)) = state.caret_at(editing.caret) {
                let caret = Rectangle::new(
                    Point::new(bounds.x + left, bounds.y + top),
                    Size::new(1.0, height),
                );
                operation.custom(None, caret, &mut CaretMark);
            }
            operation.focusable(None, bounds, state);
        }
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        let bounds = text_bounds(layout);
        let area = state.area(layout.bounds());
        // Where the pointer is over the paragraph, from the text's corner.
        let pointer = cursor
            .position_over(area)
            .map(|position| position - Vector::new(bounds.x, bounds.y));
        state.editing = self.editing.is_some();
        if let Some(editing) = &self.editing {
            if state.session != editing.session {
                state.session = editing.session;
                state.blurred = None;
                state.goal_x = None;
                state.moved = Instant::now();
            }
            let given = (editing.caret, editing.anchor);
            if state.given != given {
                state.given = given;
                state.asked = None;
                state.moved = Instant::now();
            }
            // Coming from the paragraph above or below, the caret goes under where it was.
            if let Some(arrive) = editing.arrive
                && state.arrived != Some(editing.session)
            {
                let runs = state.runs();
                let (left, run) = match arrive {
                    Arrive::Top(left) => (left, runs.first()),
                    Arrive::Bottom(left) => (left, runs.last()),
                };
                let left = left - bounds.x;
                let caret = run.map_or(0, |&(_, _, top, height, _)| {
                    state.hit_lean(Point::new(left, top + height / 2.0))
                });
                state.arrived = Some(editing.session);
                state.goal_x = Some(left);
                state.asked = Some((caret, None));
                shell.publish((editing.on_edit)(Edit::Select {
                    caret,
                    anchor: None,
                }));
            }
        } else {
            state.preedit = None;
        }
        let at = state.asked.unwrap_or(state.given);

        // A link is hovered over as in iced's rich text.
        let was_hovered = state.hovered_link.is_some();
        state.hovered_link = pointer.and_then(|position| {
            let span = state.paragraph.hit_span(position)?;
            self.spans.get(span)?.link.is_some().then_some(span)
        });
        if was_hovered != state.hovered_link.is_some() {
            shell.request_redraw();
        }
        let links_open = self.links_open(state);

        // The link under the pointer shows its Go button, until a press goes into it.
        let under = pointer.and_then(|position| state.link_at(position));
        let pressed = matches!(event, Event::Mouse(mouse::Event::ButtonPressed(_)));
        if pressed {
            state.link_dismissed = under.is_some();
        }
        let now = Instant::now();
        let shown = if self.go.is_none() || state.held {
            None
        } else if state.over_go {
            state.link_left = None;
            state.link_shown.clone()
        } else if let Some(under) = under {
            state.link_left = None;
            (!state.link_dismissed).then_some(under)
        } else {
            state.link_dismissed = false;
            let left = *state.link_left.get_or_insert(now);
            if state.link_shown.is_some() && !pressed && now < left + GO_GRACE {
                shell.request_redraw_at(left + GO_GRACE);
                state.link_shown.clone()
            } else {
                state.link_left = None;
                None
            }
        };
        if shown != state.link_shown {
            state.over_go &= shown.is_some();
            state.link_shown = shown;
            // The button is an overlay, which iced lays out again only with the rest.
            shell.invalidate_layout();
            shell.request_redraw();
        }

        match event {
            Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers)) => {
                if state.modifiers.command() != modifiers.command() && state.hovered_link.is_some()
                {
                    shell.request_redraw();
                }
                state.modifiers = *modifiers;
            }
            Event::Window(window::Event::Unfocused) => state.window_focused = false,
            Event::Window(window::Event::Focused) => {
                state.window_focused = true;
                state.moved = Instant::now();
                shell.request_redraw();
            }
            Event::Window(window::Event::RedrawRequested(now)) => {
                state.now = *now;
                let Some(editing) = &self.editing else {
                    return;
                };
                if state.focused() && state.window_focused {
                    let since = state.now.saturating_duration_since(state.moved).as_millis();
                    let wait = BLINK_MILLIS - since % BLINK_MILLIS;
                    shell.request_redraw_at(state.now + Duration::from_millis(wait as u64));
                    let (left, top, height, _) =
                        state
                            .caret_at(editing.caret)
                            .unwrap_or((0.0, 0.0, self.size.0 * 1.3, 0));
                    self.tell_keyboard(state, editing);
                    shell.request_input_method(&InputMethod::Enabled {
                        cursor: Rectangle::new(
                            Point::new(bounds.x + left, bounds.y + top),
                            Size::new(1.0, height),
                        ),
                        purpose: input_method::Purpose::Normal,
                        preedit: state.preedit.as_ref().map(input_method::Preedit::as_ref),
                    });
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                state.held = true;
                state.past = None;
                state.swept_to = None;
                let Some(position) = pointer else {
                    // The window ends editing on a press outside the paragraphs; one elsewhere only takes the keys.
                    if self.editing.is_some() {
                        state.blurred = Some(state.session);
                    }
                    return;
                };
                if links_open && state.hovered_link.is_some() {
                    state.link_pressed = state.hovered_link;
                    shell.capture_event();
                    return;
                }
                let offset = state.hit_lean(position);
                let click = mouse::Click::new(position, mouse::Button::Left, state.last_click);
                state.last_click = Some(click);
                match &self.editing {
                    Some(editing) => {
                        state.blurred = None;
                        state.moved = Instant::now();
                        state.goal_x = None;
                        let (caret, anchor) = match click.kind() {
                            mouse::click::Kind::Single if state.modifiers.shift() => {
                                (offset, Some(at.1.unwrap_or(at.0)))
                            }
                            mouse::click::Kind::Single => (offset, None),
                            mouse::click::Kind::Double
                                if state.text.is_empty() || state.text == EMPTY =>
                            {
                                shell.publish((editing.on_edit)(Edit::Bar));
                                shell.capture_event();
                                return;
                            }
                            mouse::click::Kind::Double => {
                                let word = word_at(&state.text, offset);
                                (word.end, Some(word.start))
                            }
                            mouse::click::Kind::Triple => (state.text.len(), Some(0)),
                        };
                        state.drag = (click.kind() == mouse::click::Kind::Single)
                            .then(|| anchor.unwrap_or(offset));
                        state.pressed = (click.kind() == mouse::click::Kind::Single
                            && anchor.is_none())
                        .then_some(position);
                        state.asked = Some((caret, anchor));
                        shell.publish((editing.on_edit)(Edit::Select { caret, anchor }));
                        if state.drag.is_some() {
                            shell.publish((editing.on_edit)(Edit::Drag(true)));
                        }
                    }
                    None => {
                        let Some(on_press) = &self.on_press else {
                            return;
                        };
                        state.drag = Some(offset);
                        state.pressed = Some(position);
                        shell.publish(on_press(offset));
                    }
                }
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if let (Some((after, on_sweep)), Some(position), true) =
                    (&self.on_sweep, cursor.position(), state.held)
                {
                    if !state.area(layout.bounds()).contains(position) {
                        state.swept_to = None;
                        return;
                    }
                    let offset = state.reach_to(position - Vector::new(bounds.x, bounds.y), *after);
                    if state.swept_to != Some(offset) {
                        state.swept_to = Some(offset);
                        shell.publish(on_sweep(offset));
                    }
                    return;
                }
                if let (Some(from), Some(editing), Some(position)) =
                    (state.drag, &self.editing, cursor.position())
                {
                    let band = layout.bounds();
                    let below = position.y >= band.y + band.height;
                    // Past the paragraph's top or bottom, its part runs to its start or end, and the paragraph under the pointer takes the rest.
                    if below || position.y < band.y {
                        let part = state.part_past(below, from);
                        if state.past != Some((part, below)) {
                            state.past = Some((part, below));
                            state.asked = Some(part);
                            shell.publish((editing.on_edit)(Edit::Past {
                                caret: part.0,
                                anchor: part.1,
                                down: below,
                            }));
                        }
                        return;
                    }
                    let point = position - Vector::new(bounds.x, bounds.y);
                    let offset = state.hit_lean(point);
                    // A drag selects what it goes over, as it shows, where the text changes direction.
                    let asked = match state.pressed.map(|pressed| state.swept(pressed, point)) {
                        Some(Some((anchor, caret))) => (caret, Some(anchor)),
                        Some(None) => (offset, None),
                        None => (offset, (offset != from).then_some(from)),
                    };
                    if asked != at || state.past.is_some() {
                        state.past = None;
                        state.asked = Some(asked);
                        shell.publish((editing.on_edit)(Edit::Select {
                            caret: asked.0,
                            anchor: asked.1,
                        }));
                    }
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                state.held = false;
                state.swept_to = None;
                if state.drag.is_some()
                    && let Some(editing) = &self.editing
                {
                    shell.publish((editing.on_edit)(Edit::Drag(false)));
                }
                state.drag = None;
                state.pressed = None;
                state.past = None;
                if let Some(pressed) = state.link_pressed.take()
                    && state.hovered_link == Some(pressed)
                    && let Some(link) = self.spans.get(pressed).and_then(|span| span.link.clone())
                {
                    shell.publish((self.on_link_click)(link));
                }
            }
            Event::Keyboard(press @ keyboard::Event::KeyPressed { .. }) => {
                let Some(editing) = &self.editing else {
                    return;
                };
                if !state.focused() {
                    return;
                }
                if let Some(edit) = self.key(state, at, press, clipboard) {
                    if !matches!(
                        edit,
                        Edit::Select { .. } | Edit::Leave(Leave::Up(_) | Leave::Down(_))
                    ) {
                        state.goal_x = None;
                    }
                    state.asked = match &edit {
                        Edit::Select { caret, anchor } => Some((*caret, *anchor)),
                        _ => None,
                    };
                    let edit = match edit {
                        Edit::Leave(Leave::Up(left)) => Edit::Leave(Leave::Up(bounds.x + left)),
                        Edit::Leave(Leave::Down(left)) => Edit::Leave(Leave::Down(bounds.x + left)),
                        edit => edit,
                    };
                    state.moved = Instant::now();
                    // Typing replaces an empty paragraph's placeholder, wherever the caret stands in it.
                    if let Edit::Insert(typed) = &edit
                        && !state.ahead
                        && editing.reach.is_none()
                        && at.1.is_none_or(|anchor| anchor == at.0)
                        && state.text != EMPTY
                    {
                        let into = state.typing_at(at.0, typed);
                        if into != at.0 {
                            shell.publish((editing.on_edit)(Edit::Select {
                                caret: into,
                                anchor: None,
                            }));
                        }
                    }
                    state.ahead |= !matches!(edit, Edit::Select { .. } | Edit::Style(_));
                    shell.publish((editing.on_edit)(edit));
                    shell.capture_event();
                }
            }
            Event::InputMethod(event) => {
                let Some(editing) = &self.editing else {
                    return;
                };
                if !state.focused() {
                    return;
                }
                match event {
                    input_method::Event::Opened | input_method::Event::Closed => {
                        state.preedit = matches!(event, input_method::Event::Opened)
                            .then(input_method::Preedit::new);
                    }
                    input_method::Event::Preedit(content, selection) => {
                        state.preedit = Some(input_method::Preedit {
                            content: content.clone(),
                            selection: selection.clone(),
                            text_size: Some(self.size),
                        });
                    }
                    input_method::Event::Commit(content) => {
                        state.preedit = None;
                        if !content.is_empty() {
                            if !state.ahead
                                && editing.reach.is_none()
                                && at.1.is_none_or(|anchor| anchor == at.0)
                            {
                                let into = state.typing_at(at.0, content);
                                if into != at.0 {
                                    shell.publish((editing.on_edit)(Edit::Select {
                                        caret: into,
                                        anchor: None,
                                    }));
                                }
                            }
                            state.ahead = true;
                            shell.publish((editing.on_edit)(Edit::Insert(content.clone())));
                        }
                    }
                }
                shell.request_redraw();
                shell.capture_event();
            }
            _ => {}
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        _theme: &Theme,
        defaults: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        use iced::advanced::Renderer as _;
        if !layout.bounds().intersects(viewport) {
            return;
        }
        let bounds = text_bounds(layout);
        let state = tree.state.downcast_ref::<State>();
        let translation = bounds.position() - Point::ORIGIN;
        let links_open = self.links_open(state);

        // The spans' backgrounds and lines, as iced's rich text draws them.
        for (index, span) in self.spans.iter().enumerate() {
            let hovered = links_open && state.hovered_link == Some(index);
            if span.highlight.is_none() && !span.underline && !span.strikethrough && !hovered {
                continue;
            }
            let regions = state.paragraph.span_bounds(index);
            if let Some(highlight) = span.highlight {
                for region in &regions {
                    let region = Rectangle::new(
                        region.position() - Vector::new(span.padding.left, span.padding.top),
                        region.size() + Size::new(span.padding.x(), span.padding.y()),
                    );
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds: region + translation,
                            border: highlight.border,
                            ..Default::default()
                        },
                        highlight.background,
                    );
                }
            }
            if span.underline || span.strikethrough || hovered {
                let size = span.size.unwrap_or(self.size);
                let line_height = span.line_height.unwrap_or_default().to_absolute(size);
                let color = span.color.unwrap_or(defaults.text_color);
                let baseline =
                    translation + Vector::new(0.0, size.0 + (line_height.0 - size.0) / 2.0);
                for region in &regions {
                    if span.underline || hovered {
                        renderer.fill_quad(
                            renderer::Quad {
                                bounds: Rectangle::new(
                                    region.position() + baseline - Vector::new(0.0, size.0 * 0.08),
                                    Size::new(region.width, 1.0),
                                ),
                                ..Default::default()
                            },
                            color,
                        );
                    }
                    if span.strikethrough {
                        renderer.fill_quad(
                            renderer::Quad {
                                bounds: Rectangle::new(
                                    region.position() + baseline - Vector::new(0.0, size.0 / 2.0),
                                    Size::new(region.width, 1.0),
                                ),
                                ..Default::default()
                            },
                            color,
                        );
                    }
                }
            }
        }

        if let Some(spans) = &state.link_shown {
            let color = state
                .spans
                .get(spans.start)
                .and_then(|span| span.color)
                .unwrap_or(defaults.text_color);
            for line in state.span_lines(spans.clone()) {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: line.expand(Padding::from([0, 2])) + translation,
                        border: iced::border::rounded(4),
                        ..Default::default()
                    },
                    Color { a: 0.16, ..color },
                );
            }
        }

        let selected = match (&self.editing, &self.selected) {
            (Some(editing), _) => {
                let anchor = editing.anchor.unwrap_or(editing.caret);
                Some((
                    anchor.min(editing.caret)..anchor.max(editing.caret),
                    editing.reach == Some(true),
                    editing.selection_color,
                ))
            }
            (None, Some((range, through, color))) => Some((range.clone(), *through, *color)),
            (None, None) => None,
        };
        if let Some((range, through, color)) = selected {
            let mut rectangles = if range.is_empty() {
                Vec::new()
            } else {
                state.selection(range.start, range.end)
            };
            rectangles.extend(through.then(|| state.end_mark(self.size.0)).flatten());
            for rectangle in rectangles {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: rectangle + translation,
                        ..Default::default()
                    },
                    color,
                );
            }
        }

        iced::advanced::widget::text::draw(
            renderer,
            defaults,
            bounds,
            &state.paragraph,
            iced::widget::text::Style::default(),
            viewport,
        );

        if let Some(editing) = &self.editing
            && state.focused()
            && state.caret_visible()
            && editing.reach.is_none()
            && editing.anchor.is_none_or(|anchor| anchor == editing.caret)
            && let Some((left, top, height, _)) = state.caret_at(editing.caret)
        {
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle::new(
                        Point::new((bounds.x + left).floor(), bounds.y + top),
                        Size::new(1.0, height),
                    ),
                    ..Default::default()
                },
                editing.caret_color,
            );
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        let state = tree.state.downcast_ref::<State>();
        let links_open = self.links_open(state);
        if links_open && state.hovered_link.is_some() {
            mouse::Interaction::Pointer
        } else if self.editable() && cursor.is_over(state.area(layout.bounds())) {
            mouse::Interaction::Text
        } else {
            mouse::Interaction::None
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        _renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, iced::Renderer>> {
        let text = text_bounds(layout).position() - Point::ORIGIN + translation;
        let Tree {
            state, children, ..
        } = tree;
        let state = state.downcast_mut::<State>();
        let mut children = children.iter_mut();
        let bar_tree = if self.bar.is_some() {
            children.next()
        } else {
            None
        };
        let bar = bar_overlay(
            &mut self.bar,
            self.editing.as_ref(),
            self.on_escape.as_deref(),
            self.size,
            state,
            bar_tree,
            viewport,
            text,
        );
        let go = match (&mut self.go, &state.link_shown, children.next()) {
            (Some(content), Some(spans), Some(tree)) => {
                let link = state
                    .spans
                    .get(spans.start)
                    .and_then(|span| span.link.clone());
                let end = state.span_lines(spans.clone()).last().copied();
                match (link, end) {
                    (Some(link), Some(end)) if viewport.intersects(&(end + text)) => {
                        let middle = end.center_y();
                        let rtl = state.buffer().layout_runs().any(|run| {
                            run.rtl
                                && run.line_top <= middle
                                && middle < run.line_top + run.line_height
                        });
                        Some(overlay::Element::new(Box::new(Go {
                            content,
                            tree,
                            end: end + text,
                            rtl,
                            link,
                            on_link_click: &*self.on_link_click,
                            over: &mut state.over_go,
                        })))
                    }
                    _ => None,
                }
            }
            _ => None,
        };
        match (bar, go) {
            (Some(bar), Some(go)) => Some(overlay::Group::with_children(vec![bar, go]).overlay()),
            (bar, go) => bar.or(go),
        }
    }
}

/// The format bar over the selection, while the paragraph is edited.
#[allow(clippy::too_many_arguments)]
fn bar_overlay<'a, 'b, Message>(
    bar: &'b mut Option<Element<'a, Message>>,
    editing: Option<&Editing<'a, Message>>,
    on_escape: Option<&'b (dyn Fn() -> Message + 'a)>,
    size: Pixels,
    state: &State,
    tree: Option<&'b mut Tree>,
    viewport: &Rectangle,
    text: Vector,
) -> Option<overlay::Element<'b, Message, Theme, iced::Renderer>> {
    let editing = editing?;
    let anchor = editing.anchor.unwrap_or(editing.caret);
    let mut marks = state.selection(anchor.min(editing.caret), anchor.max(editing.caret));
    if editing.reach == Some(true) {
        marks.extend(state.end_mark(size.0));
    }
    // With nothing selected, the bar goes over the caret.
    if marks.is_empty() {
        let (left, top, height, _) = state.caret_at(editing.caret)?;
        marks.push(Rectangle::new(
            Point::new(left, top),
            Size::new(1.0, height),
        ));
    }
    let top = marks.iter().map(|mark| mark.y).reduce(f32::min)?;
    let bottom = marks
        .iter()
        .map(|mark| mark.y + mark.height)
        .reduce(f32::max)?;
    let first = marks.iter().filter(|mark| (mark.y - top).abs() < 0.5);
    let left = first.clone().map(|mark| mark.x).reduce(f32::min)?;
    let right = first.map(|mark| mark.x + mark.width).reduce(f32::max)?;
    let shown = Rectangle::new(
        Point::new(left, top) + text,
        Size::new(right - left, bottom - top),
    );
    // Kept while hidden, as iced can draw overlays with a layout taken before this state changed.
    let hidden =
        state.held || !(state.focused() || on_escape.is_some()) || !viewport.intersects(&shown);
    Some(overlay::Element::new(Box::new(Bar {
        content: bar.as_mut()?,
        tree: tree?,
        selection: shown,
        top: viewport.y,
        on_escape,
        hidden,
        at_start: false,
    })))
}

/// The bar over a selection: above its first line, or below it where the document's top would cut the bar off.
pub struct Bar<'a, 'b, Message> {
    pub content: &'a mut Element<'b, Message>,
    pub tree: &'a mut Tree,
    /// The selection's first line and how far down it goes, in the window.
    pub selection: Rectangle,
    pub top: f32,
    pub on_escape: Option<&'a dyn Fn() -> Message>,
    /// While a press is held, another widget has the keys or the selection is scrolled away.
    pub hidden: bool,
    /// Lined up with the selection's start, rather than centered over it.
    pub at_start: bool,
}

impl<Message> overlay::Overlay<Message, Theme, iced::Renderer> for Bar<'_, '_, Message> {
    fn layout(&mut self, renderer: &iced::Renderer, bounds: Size) -> layout::Node {
        let limits = layout::Limits::new(Size::ZERO, bounds);
        let node = self
            .content
            .as_widget_mut()
            .layout(self.tree, renderer, &limits);
        let size = node.size();
        let x = if self.at_start {
            self.selection.x
        } else {
            self.selection.center_x() - size.width / 2.0
        };
        let above = self.selection.y - size.height - BAR_GAP;
        let y = if above >= self.top {
            above
        } else {
            self.selection.y + self.selection.height + BAR_GAP
        };
        node.move_to(Point::new(
            x.min(bounds.width - size.width).max(0.0),
            y.min(bounds.height - size.height).max(0.0),
        ))
    }

    fn draw(
        &self,
        renderer: &mut iced::Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
    ) {
        if self.hidden {
            return;
        }
        let bounds = layout.bounds();
        self.content
            .as_widget()
            .draw(self.tree, renderer, theme, style, layout, cursor, &bounds);
    }

    fn update(
        &mut self,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
    ) {
        if self.hidden {
            return;
        }
        let bounds = layout.bounds();
        // Before a field in the bar, which would take Escape for itself.
        if let Some(on_escape) = self.on_escape
            && let Event::Keyboard(keyboard::Event::KeyPressed {
                key: keyboard::Key::Named(key::Named::Escape),
                ..
            }) = event
        {
            shell.publish(on_escape());
            shell.capture_event();
            return;
        }
        self.content.as_widget_mut().update(
            self.tree, event, layout, cursor, renderer, clipboard, shell, &bounds,
        );
        // A press on the bar mustn't reach the paragraph under it, which would move the caret.
        if let Event::Mouse(mouse::Event::ButtonPressed(_) | mouse::Event::ButtonReleased(_)) =
            event
            && cursor.is_over(bounds)
        {
            shell.capture_event();
        }
    }

    fn operate(
        &mut self,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(self.tree, layout, renderer, operation);
    }

    fn mouse_interaction(
        &self,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        if self.hidden {
            return mouse::Interaction::None;
        }
        self.content.as_widget().mouse_interaction(
            self.tree,
            layout,
            cursor,
            &layout.bounds(),
            renderer,
        )
    }

    fn overlay<'c>(
        &'c mut self,
        layout: Layout<'c>,
        renderer: &iced::Renderer,
    ) -> Option<overlay::Element<'c, Message, Theme, iced::Renderer>> {
        if self.hidden {
            return None;
        }
        self.content.as_widget_mut().overlay(
            self.tree,
            layout,
            renderer,
            &layout.bounds(),
            Vector::ZERO,
        )
    }
}

/// The button beside a link that follows it: after the link's end, or before it on a line that reads right to left.
struct Go<'a, 'b, Message> {
    content: &'a mut Element<'b, ()>,
    tree: &'a mut Tree,
    /// The link's last line, in the window.
    end: Rectangle,
    rtl: bool,
    link: Uri,
    on_link_click: &'a dyn Fn(Uri) -> Message,
    /// Told whether the pointer is on the button or the gap before it.
    over: &'a mut bool,
}

/// The button with the gap around it, which keeps the button while the pointer crosses from the link.
fn go_reach(bounds: Rectangle) -> Rectangle {
    bounds.expand(GO_GAP + 1.0)
}

impl<Message> overlay::Overlay<Message, Theme, iced::Renderer> for Go<'_, '_, Message> {
    fn layout(&mut self, renderer: &iced::Renderer, bounds: Size) -> layout::Node {
        let limits = layout::Limits::new(Size::ZERO, bounds);
        let node = self
            .content
            .as_widget_mut()
            .layout(self.tree, renderer, &limits);
        let size = node.size();
        let x = if self.rtl {
            self.end.x - GO_GAP - size.width
        } else {
            self.end.x + self.end.width + GO_GAP
        };
        let y = self.end.center_y() - size.height / 2.0;
        node.move_to(Point::new(
            x.min(bounds.width - size.width).max(0.0),
            y.min(bounds.height - size.height).max(0.0),
        ))
    }

    fn draw(
        &self,
        renderer: &mut iced::Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
    ) {
        let bounds = layout.bounds();
        self.content
            .as_widget()
            .draw(self.tree, renderer, theme, style, layout, cursor, &bounds);
    }

    fn update(
        &mut self,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
    ) {
        let bounds = layout.bounds();
        *self.over = cursor.is_over(go_reach(bounds));
        let mut pressed = Vec::new();
        let mut inner = Shell::new(&mut pressed);
        self.content.as_widget_mut().update(
            self.tree, event, layout, cursor, renderer, clipboard, &mut inner, &bounds,
        );
        let (link, on_link_click) = (&self.link, self.on_link_click);
        shell.merge(inner, |()| on_link_click(link.clone()));
        // A press on the button mustn't reach the paragraph under it, which would start editing.
        if let Event::Mouse(mouse::Event::ButtonPressed(_) | mouse::Event::ButtonReleased(_)) =
            event
            && cursor.is_over(bounds)
        {
            shell.capture_event();
        }
    }

    fn mouse_interaction(
        &self,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        let bounds = layout.bounds();
        if !cursor.is_over(go_reach(bounds)) {
            return mouse::Interaction::None;
        }
        // Anything but none, so the paragraph doesn't take the pointer in the gap.
        match self
            .content
            .as_widget()
            .mouse_interaction(self.tree, layout, cursor, &bounds, renderer)
        {
            mouse::Interaction::None => mouse::Interaction::Idle,
            interaction => interaction,
        }
    }
}

impl<'a, Message: 'a> From<Leaf<'a, Message>> for Element<'a, Message> {
    fn from(leaf: Leaf<'a, Message>) -> Self {
        Element::new(leaf)
    }
}

/// Tells the caret from other widgets reporting to operations.
struct CaretMark;

/// Finds how far to scroll the scrollable `id` to bring the caret into view, when it is out of it.
pub struct ShowCaret {
    id: Id,
    /// The height at the top that bars cover.
    covered: f32,
    scroll: Option<(Rectangle, Rectangle, Vector)>,
    caret: Option<Rectangle>,
}

impl ShowCaret {
    pub fn new(id: Id, covered: f32) -> Self {
        Self {
            id,
            covered,
            scroll: None,
            caret: None,
        }
    }
}

impl Operation<Option<f32>> for ShowCaret {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<Option<f32>>)) {
        operate(self);
    }

    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        content_bounds: Rectangle,
        translation: Vector,
        _state: &mut dyn Scrollable,
    ) {
        if id == Some(&self.id) {
            self.scroll = Some((bounds, content_bounds, translation));
        }
    }

    fn custom(&mut self, _id: Option<&Id>, bounds: Rectangle, state: &mut dyn Any) {
        if state.is::<CaretMark>() {
            self.caret = Some(bounds);
        }
    }

    fn finish(&self) -> Outcome<Option<f32>> {
        let (Some((bounds, content, translation)), Some(caret)) = (self.scroll, self.caret) else {
            return Outcome::Some(None);
        };
        // A line's height of room is kept above and below the caret.
        let top = caret.y - content.y - caret.height - self.covered;
        let bottom = caret.y - content.y + caret.height * 2.0;
        let offset = if top < translation.y {
            top
        } else if bottom > translation.y + bounds.height {
            bottom - bounds.height
        } else {
            return Outcome::Some(None);
        };
        Outcome::Some(Some(offset.max(0.0)))
    }
}

/// Where in a paragraph a finger is, and the word there.
#[derive(Debug, Clone, PartialEq)]
pub struct Spot {
    pub index: usize,
    pub offset: usize,
    pub word: Range<usize>,
}

/// How far what an operation visits is scrolled.
#[derive(Default)]
struct Scrolled {
    by: Vector,
    next: Vector,
}

impl Scrolled {
    fn enter(&mut self) -> Vector {
        let before = self.by;
        self.by = before + std::mem::take(&mut self.next);
        before
    }
}

/// Finds the place in the paragraphs nearest to a point of the window, or to the top of the page in view.
pub struct Find {
    at: Option<Point>,
    page: Option<Id>,
    scrolled: Scrolled,
    nearest: Option<((f32, f32), Spot)>,
}

impl Find {
    pub fn near(at: Point) -> Self {
        Self {
            at: Some(at),
            page: None,
            scrolled: Scrolled::default(),
            nearest: None,
        }
    }

    pub fn first_shown(page: Id) -> Self {
        Self {
            at: None,
            page: Some(page),
            scrolled: Scrolled::default(),
            nearest: None,
        }
    }

    pub fn found(self) -> Option<Spot> {
        self.nearest.map(|(_, spot)| spot)
    }
}

impl Operation<Option<Spot>> for Find {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<Option<Spot>>)) {
        let before = self.scrolled.enter();
        operate(self);
        self.scrolled.by = before;
    }

    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        _content_bounds: Rectangle,
        translation: Vector,
        _state: &mut dyn Scrollable,
    ) {
        if self.page.is_some() && id == self.page.as_ref() {
            self.at = Some(bounds.position());
        }
        self.scrolled.next = translation;
    }

    fn custom(&mut self, _id: Option<&Id>, bounds: Rectangle, state: &mut dyn Any) {
        let (Some(at), Some(state)) = (self.at, state.downcast_mut::<State>()) else {
            return;
        };
        let Some(index) = state.place else {
            return;
        };
        let bounds = bounds - self.scrolled.by;
        let past =
            |at: f32, start: f32, length: f32| (start - at).max(at - start - length).max(0.0);
        let down = past(at.y, bounds.y, bounds.height);
        // At the top of the page, only what starts below it or reaches past it counts.
        if self.page.is_some() && bounds.y + bounds.height <= at.y {
            return;
        }
        let away = (down, past(at.x, bounds.x, bounds.width));
        if self.nearest.as_ref().is_some_and(|(best, _)| *best <= away) {
            return;
        }
        let offset = state.hit_lean(at - Vector::new(bounds.x, bounds.y));
        let word = if state.text == EMPTY {
            offset..offset
        } else {
            word_at(&state.text, offset)
        };
        self.nearest = Some((
            away,
            Spot {
                index,
                offset,
                word,
            },
        ));
    }

    fn finish(&self) -> Outcome<Option<Spot>> {
        Outcome::Some(self.nearest.as_ref().map(|(_, spot)| spot.clone()))
    }
}

/// Finds the lines a selection starts and ends at, in the window.
pub struct Places {
    ends: [(usize, usize); 2],
    scrolled: Scrolled,
    found: [Option<Rectangle>; 2],
    #[cfg(test)]
    tell: Option<std::sync::Arc<std::sync::Mutex<Option<Rectangle>>>>,
}

impl Places {
    pub fn new(ends: [(usize, usize); 2]) -> Self {
        Self {
            ends,
            scrolled: Scrolled::default(),
            found: [None; 2],
            #[cfg(test)]
            tell: None,
        }
    }

    #[cfg(test)]
    pub fn of(
        end: (usize, usize),
        tell: std::sync::Arc<std::sync::Mutex<Option<Rectangle>>>,
    ) -> Self {
        Self {
            tell: Some(tell),
            ..Self::new([end; 2])
        }
    }

    pub fn found(self) -> Option<[Rectangle; 2]> {
        let [first, last] = self.found;
        Some([first?, last?])
    }
}

impl Operation<()> for Places {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<()>)) {
        let before = self.scrolled.enter();
        operate(self);
        self.scrolled.by = before;
    }

    fn scrollable(
        &mut self,
        _id: Option<&Id>,
        _bounds: Rectangle,
        _content_bounds: Rectangle,
        translation: Vector,
        _state: &mut dyn Scrollable,
    ) {
        self.scrolled.next = translation;
    }

    fn custom(&mut self, _id: Option<&Id>, bounds: Rectangle, state: &mut dyn Any) {
        let Some(state) = state.downcast_ref::<State>() else {
            return;
        };
        let Some(index) = state.place else {
            return;
        };
        let corner = bounds.position() - self.scrolled.by - Point::ORIGIN;
        let [(first, from), (last, to)] = self.ends;
        for end in 0..2 {
            if index != self.ends[end].0 {
                continue;
            }
            let range = if index == first { from } else { 0 }..if index == last {
                to
            } else {
                state.text.len()
            };
            self.found[end] = state.end_line(range, end == 0).map(|line| line + corner);
        }
        #[cfg(test)]
        if let Some(tell) = &self.tell {
            *tell.lock().unwrap() = self.found[0];
        }
    }

    fn finish(&self) -> Outcome<()> {
        Outcome::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_go_by_whole_characters_and_words() {
        let text = "שָׁלוֹם and more";
        let first = next(text, 0, false);
        assert_eq!(&text[..first], "שָׁ");
        assert_eq!(previous(text, first, false), 0);
        let word_end = next(text, 0, true);
        assert_eq!(&text[..word_end], "שָׁלוֹם");
        assert_eq!(
            next(text, word_end, true),
            text.find(" more").expect("more")
        );
        assert_eq!(
            previous(text, text.len(), true),
            text.find("more").expect("more")
        );
        assert_eq!(word_at(text, text.find("and").expect("and") + 1), 15..18);
    }

    /// The x of each place the arrow keys take the caret to, from `at` until the line's edge.
    fn walk(state: &mut State, mut at: usize, rightward: bool, word: bool) -> Vec<f32> {
        let mut shown = vec![state.caret_at(at).expect("caret").0];
        while let Some((target, affinity)) = state.step(0, at, rightward, word) {
            state.lean = Some((target, affinity));
            at = target;
            shown.push(state.caret_at(at).expect("caret").0);
        }
        shown
    }

    fn laid_out(text: &str) -> State {
        let mut state = State::new();
        state.text = text.to_owned();
        state.paragraph = shaped(
            &[Span::new(text.to_owned())],
            Size::new(f32::INFINITY, f32::INFINITY),
            Pixels(16.0),
            iced::Font::default(),
        );
        state
    }

    #[test]
    fn arrows_go_the_way_they_point() {
        for text in ["Hello עולם wide", "שלום big world עולם", "שלום English"] {
            let mut state = laid_out(text);
            let characters = text.graphemes(true).count();
            let (leftmost, affinity) = state.hit(Point::new(-5.0, 4.0));
            state.lean = Some((leftmost, affinity));
            let first = state.caret_at(leftmost).expect("caret").0;
            let there = walk(&mut state, leftmost, true, false);
            assert_eq!(there.len(), characters + 1, "{text}: {there:?}");
            assert!(
                there.windows(2).all(|pair| pair[1] > pair[0]),
                "{text}: {there:?}"
            );
            let (rightmost, _) = state.lean.expect("lean");
            let back = walk(&mut state, rightmost, false, false);
            assert_eq!(back.len(), characters + 1, "{text}: {back:?}");
            assert!(
                back.windows(2).all(|pair| pair[1] < pair[0]),
                "{text}: {back:?}"
            );
            assert!((back[characters] - first).abs() < 0.5, "{text}: {back:?}");
        }
    }

    #[test]
    fn drags_select_one_block_as_shown() {
        let text = "שורה עם English באמצע.";
        let state = laid_out(text);
        let cells = state.cells(0).expect("cells");
        let cell_of = |character: &str| {
            let start = text.find(character).expect("character");
            cells
                .iter()
                .find(|cell| cell.range.start == start)
                .expect("cell")
        };
        let (from, to) = (
            Point::new(cell_of("g").right, 4.0),
            Point::new(cell_of("מ").right, 4.0),
        );
        // Leftward from inside "English" into the next word, which reads the other way.
        let (anchor, caret) = state.swept(from, to).expect("selection");
        assert_eq!(&text[anchor.min(caret)..anchor.max(caret)], "English בא");
        // Within one word, only what the pointer went over.
        let start = Point::new(cell_of("E").left + 1.0, 4.0);
        let (anchor, caret) = state.swept(start, from).expect("selection");
        assert_eq!(&text[anchor.min(caret)..anchor.max(caret)], "Eng");
        assert!(state.swept(from, from).is_none());
    }

    #[test]
    fn word_steps_go_the_way_they_point() {
        let text = "שלום big world, עולם";
        let mut state = laid_out(text);
        let stops = walk(&mut state, 0, false, true);
        assert!(stops.windows(2).all(|pair| pair[1] < pair[0]), "{stops:?}");
        // Each word, the comma and the last word.
        assert_eq!(stops.len(), 6, "{stops:?}");
    }
}
