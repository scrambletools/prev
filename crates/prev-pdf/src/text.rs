//! Page text in reading order, and text selection between two points.

use crate::geometry::{Point, Quad, Rect};

#[derive(Debug, Clone, PartialEq, Default)]
pub struct TextLayout {
    pub lines: Vec<TextLine>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TextLine {
    pub bounds: Rect,
    pub chars: Vec<TextChar>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextChar {
    pub character: char,
    pub quad: Quad,
}

/// Found text with some of the words around it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Snippet {
    pub before: String,
    pub found: String,
    pub after: String,
}

/// How much a snippet holds, in columns; East Asian characters take two.
const SNIPPET_COLUMNS: usize = 50;
const COLUMNS_BEFORE: usize = 18;

/// A position between characters: before `chars[offset]` of `lines[line]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Caret {
    pub line: usize,
    pub offset: usize,
}

/// Selected text as a half-open range of carets in reading order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Selection {
    pub start: Caret,
    pub end: Caret,
}

impl Selection {
    pub fn is_empty(&self) -> bool {
        self.start == self.end
    }
}

impl TextLayout {
    /// The text under `quad`, a search match, with what is around it.
    pub fn snippet(&self, quad: &Quad) -> Snippet {
        let area = quad.bounds();
        let inside = |char: &TextChar| area.contains(char.quad.bounds().center());
        let place = self.lines.iter().enumerate().find_map(|(index, line)| {
            if line.bounds.y1 < area.y0 || line.bounds.y0 > area.y1 {
                return None;
            }
            let start = line.chars.iter().position(inside)?;
            let end = line.chars.iter().rposition(inside)? + 1;
            Some((index, start, end))
        });
        let Some((index, start, end)) = place else {
            return Snippet::default();
        };
        let line = &self.lines[index];
        let text = |chars: &[TextChar]| -> String { chars.iter().map(|c| c.character).collect() };
        let mut before = text(&line.chars[..start]);
        let mut after = text(&line.chars[end..]);
        if let Some(previous) = index.checked_sub(1).map(|index| &self.lines[index])
            && previous.continues_to(line)
        {
            before = format!("{}{}{before}", text(&previous.chars), previous.gap());
        }
        if let Some(next) = self.lines.get(index + 1)
            && line.continues_to(next)
        {
            after.push_str(line.gap());
            after.push_str(&text(&next.chars));
        }
        let found = shortened(
            squeezed(&text(&line.chars[start..end])).trim(),
            SNIPPET_COLUMNS,
        );
        let before = shortened_start(squeezed(&before).trim_start(), COLUMNS_BEFORE);
        let left = SNIPPET_COLUMNS.saturating_sub(columns(&found) + columns(&before));
        let after = shortened(squeezed(&after).trim_end(), left);
        Snippet {
            before,
            found,
            after,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.lines.iter().all(|line| line.chars.is_empty())
    }

    /// Whether `point` is over a character, for the text cursor.
    pub fn is_over_text(&self, point: Point) -> bool {
        self.lines
            .iter()
            .filter(|line| line.bounds.contains(point))
            .any(|line| {
                line.chars
                    .iter()
                    .any(|char| char.quad.bounds().contains(point))
            })
    }

    /// The caret nearest to `point`: on the closest line, before the first
    /// character whose center is right of the point. On a line with right to
    /// left text, it is at the side of the closest character the point is on.
    pub fn caret_at(&self, point: Point) -> Option<Caret> {
        let line = self.nearest_line(point)?;
        let chars = &self.lines[line].chars;
        let offset = if chars.iter().any(|char| is_right_to_left(char.character)) {
            let index = nearest_char(chars, point.x)?;
            let right = point.x >= chars[index].quad.bounds().center().x;
            if right == reads_leftward(chars, index) {
                index
            } else {
                index + 1
            }
        } else {
            chars
                .iter()
                .position(|char| char.quad.bounds().center().x > point.x)
                .unwrap_or(chars.len())
        };
        Some(Caret { line, offset })
    }

    /// Every match of `needle`, ignoring case, in reading order. Any space
    /// matches any other or the end of a line; a match over several lines
    /// has a box on each.
    pub fn search(&self, needle: &str) -> Vec<Quad> {
        let needle: Vec<char> = squeezed(needle.trim())
            .chars()
            .flat_map(char::to_lowercase)
            .collect();
        if needle.is_empty() {
            return Vec::new();
        }
        // Each character with its line and place; none for a line's end.
        let mut text: Vec<(char, Option<(usize, usize)>)> = Vec::new();
        for (row, line) in self.lines.iter().enumerate() {
            for (offset, char) in line.chars.iter().enumerate() {
                if !char.character.is_whitespace() {
                    let folded = char.character.to_lowercase();
                    text.extend(folded.map(|folded| (folded, Some((row, offset)))));
                } else if text.last().is_some_and(|(last, _)| *last != ' ') {
                    text.push((' ', Some((row, offset))));
                }
            }
            if text.last().is_some_and(|(last, _)| *last != ' ') {
                text.push((' ', None));
            }
        }
        let mut quads = Vec::new();
        let mut from = 0;
        while let Some(found) = text.get(from..from + needle.len()) {
            if !found.iter().map(|(character, _)| character).eq(&needle) {
                from += 1;
                continue;
            }
            from += needle.len();
            let places: Vec<(usize, usize)> = found.iter().filter_map(|(_, at)| *at).collect();
            for places in places.chunk_by(|a, b| a.0 == b.0) {
                let whole = places
                    .iter()
                    .map(|(row, offset)| self.lines[*row].chars[*offset].quad.bounds())
                    .reduce(|a, b| a.union(&b));
                quads.extend(whole.map(Quad::from));
            }
        }
        quads
    }

    fn nearest_line(&self, point: Point) -> Option<usize> {
        let distance = |bounds: &Rect| {
            let vertical = if point.y < bounds.y0 {
                bounds.y0 - point.y
            } else if point.y > bounds.y1 {
                point.y - bounds.y1
            } else {
                0.0
            };
            let horizontal = if point.x < bounds.x0 {
                bounds.x0 - point.x
            } else if point.x > bounds.x1 {
                point.x - bounds.x1
            } else {
                0.0
            };
            (vertical, horizontal)
        };
        self.lines
            .iter()
            .enumerate()
            .filter(|(_, line)| !line.chars.is_empty())
            .min_by(|(_, a), (_, b)| {
                distance(&a.bounds)
                    .partial_cmp(&distance(&b.bounds))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(index, _)| index)
    }

    /// Text between the carets nearest to `from` and `to`, in either order.
    pub fn select(&self, from: Point, to: Point) -> Option<Selection> {
        let (a, b) = (self.caret_at(from)?, self.caret_at(to)?);
        Some(Selection {
            start: a.min(b),
            end: a.max(b),
        })
    }

    /// The word under `point`, for double-click.
    pub fn select_word(&self, point: Point) -> Option<Selection> {
        let caret = self.caret_at(point)?;
        let chars = &self.lines[caret.line].chars;
        let is_word = |index: usize| {
            chars
                .get(index)
                .is_some_and(|char| char.character.is_alphanumeric())
        };
        let anchor = if is_word(caret.offset) {
            caret.offset
        } else {
            caret.offset.checked_sub(1)?
        };
        if !is_word(anchor) {
            return None;
        }
        let start = (0..=anchor)
            .rev()
            .take_while(|index| is_word(*index))
            .last()?;
        let end = (anchor..chars.len())
            .take_while(|index| is_word(*index))
            .last()?
            + 1;
        Some(Selection {
            start: Caret {
                line: caret.line,
                offset: start,
            },
            end: Caret {
                line: caret.line,
                offset: end,
            },
        })
    }

    /// The whole line under `point`, for triple-click.
    pub fn select_line(&self, point: Point) -> Option<Selection> {
        let line = self.nearest_line(point)?;
        Some(Selection {
            start: Caret { line, offset: 0 },
            end: Caret {
                line,
                offset: self.lines[line].chars.len(),
            },
        })
    }

    pub fn select_all(&self) -> Option<Selection> {
        let last = self.lines.len().checked_sub(1)?;
        let selection = Selection {
            start: Caret { line: 0, offset: 0 },
            end: Caret {
                line: last,
                offset: self.lines[last].chars.len(),
            },
        };
        (!selection.is_empty()).then_some(selection)
    }

    fn line_ranges(
        &self,
        selection: Selection,
    ) -> impl Iterator<Item = (usize, usize, usize)> + '_ {
        (selection.start.line..=selection.end.line.min(self.lines.len().saturating_sub(1))).map(
            move |line| {
                let len = self.lines[line].chars.len();
                let start = if line == selection.start.line {
                    selection.start.offset.min(len)
                } else {
                    0
                };
                let end = if line == selection.end.line {
                    selection.end.offset.min(len)
                } else {
                    len
                };
                (line, start, end)
            },
        )
    }

    /// One highlight rectangle per selected line.
    pub fn highlight(&self, selection: Selection) -> Vec<Rect> {
        self.line_ranges(selection)
            .filter(|(_, start, end)| start < end)
            .filter_map(|(line, start, end)| {
                self.lines[line].chars[start..end]
                    .iter()
                    .map(|char| char.quad.bounds())
                    .reduce(|a, b| a.union(&b))
            })
            .collect()
    }

    /// The selected text, with a newline between lines.
    pub fn text(&self, selection: Selection) -> String {
        let mut text = String::new();
        for (line, start, end) in self.line_ranges(selection) {
            if line != selection.start.line {
                text.push('\n');
            }
            text.extend(
                self.lines[line].chars[start..end]
                    .iter()
                    .map(|char| char.character),
            );
        }
        text
    }
}

impl TextLine {
    /// Whether `next` reads on from this line, as in a paragraph.
    fn continues_to(&self, next: &TextLine) -> bool {
        let (above, below) = (&self.bounds, &next.bounds);
        let gap = below.y0 - above.y1;
        let height = above.height().max(below.height());
        let overlap = above.x1.min(below.x1) - above.x0.max(below.x0);
        below.y0 > above.y0 && gap < height * 0.8 && overlap > 0.0
    }

    /// What goes between this line and the next when they are read as one.
    fn gap(&self) -> &'static str {
        match self.chars.last() {
            Some(last) if last.character == '-' || column_width(last.character) == 2 => "",
            _ => " ",
        }
    }
}

/// Whether `character` is written from right to left, as in Hebrew and
/// Arabic.
pub(crate) fn is_right_to_left(character: char) -> bool {
    matches!(character, '\u{0590}'..='\u{08FF}' | '\u{FB1D}'..='\u{FDFF}'
        | '\u{FE70}'..='\u{FEFF}' | '\u{10800}'..='\u{10FFF}' | '\u{1E800}'..='\u{1EFFF}')
}

fn nearest_char(chars: &[TextChar], x: f32) -> Option<usize> {
    let distance = |char: &TextChar| {
        let bounds = char.quad.bounds();
        (bounds.x0 - x).max(x - bounds.x1).max(0.0)
    };
    chars
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| distance(a).total_cmp(&distance(b)))
        .map(|(index, _)| index)
}

/// Whether the text goes left at `index`, by where the characters around it
/// are, or by its own script where the direction changes.
fn reads_leftward(chars: &[TextChar], index: usize) -> bool {
    let x = |index: usize| chars.get(index).map(|char| char.quad.bounds().center().x);
    let own = is_right_to_left(chars[index].character);
    let Some(here) = x(index) else { return own };
    let before = index.checked_sub(1).and_then(x).map(|before| before > here);
    let after = x(index + 1).map(|after| after < here);
    match (before, after) {
        (Some(before), Some(after)) if before != after => own,
        (Some(leftward), _) | (None, Some(leftward)) => leftward,
        (None, None) => own,
    }
}

/// `text` with every run of spaces and control characters as one space.
fn squeezed(text: &str) -> String {
    let mut squeezed = String::with_capacity(text.len());
    for character in text.chars() {
        if !character.is_whitespace() && !character.is_control() {
            squeezed.push(character);
        } else if !squeezed.ends_with(' ') {
            squeezed.push(' ');
        }
    }
    squeezed
}

fn column_width(character: char) -> usize {
    let wide = matches!(character, '\u{1100}'..='\u{115F}' | '\u{2E80}'..='\u{A4CF}'
        | '\u{AC00}'..='\u{D7A3}' | '\u{F900}'..='\u{FAFF}' | '\u{FE30}'..='\u{FE6F}'
        | '\u{FF00}'..='\u{FF60}' | '\u{20000}'..='\u{3FFFD}');
    if wide { 2 } else { 1 }
}

fn columns(text: &str) -> usize {
    text.chars().map(column_width).sum()
}

/// How many of `characters` fit in `limit` columns.
fn fitting(characters: impl Iterator<Item = char>, limit: usize) -> usize {
    characters
        .scan(0, |used, character| {
            *used += column_width(character);
            Some(*used)
        })
        .take_while(|used| *used <= limit)
        .count()
}

/// The start of `text` in `limit` columns, cut after a word if it has to be.
fn shortened(text: &str, limit: usize) -> String {
    let count = fitting(text.chars(), limit);
    if count == text.chars().count() {
        return text.to_owned();
    }
    let start: String = text.chars().take(count).collect();
    let ends_word = text.chars().nth(count) == Some(' ');
    let cut = match start.rfind(' ') {
        Some(space) if !ends_word && space > 0 => &start[..space],
        _ => &start,
    };
    format!("{}…", cut.trim_end())
}

/// The end of `text` in `limit` columns, cut before a word if it has to be.
fn shortened_start(text: &str, limit: usize) -> String {
    let count = fitting(text.chars().rev(), limit);
    let skipped = text.chars().count() - count;
    if skipped == 0 {
        return text.to_owned();
    }
    let end: String = text.chars().skip(skipped).collect();
    let starts_word = text.chars().nth(skipped - 1) == Some(' ');
    let cut = match end.trim_end().find(' ') {
        Some(space) if !starts_word => &end[space + 1..],
        _ => &end,
    };
    format!("…{}", cut.trim_start())
}

/// Joins the boxes of right to left matches, which MuPDF gives one per letter, `letters` to a match.
pub(crate) fn whole_matches(boxes: Vec<Quad>, letters: usize) -> Vec<Quad> {
    let mut matches: Vec<Quad> = Vec::new();
    let mut joined = 1;
    for quad in boxes {
        let next = quad.bounds();
        if let Some(last) = matches.last_mut() {
            let whole = last.bounds();
            let near = whole.height() * 0.2;
            if joined < letters
                && (whole.x0 - next.x1).abs() <= near
                && (whole.y0 - next.y0).abs() <= near
                && (whole.y1 - next.y1).abs() <= near
            {
                *last = whole.union(&next).into();
                joined += 1;
                continue;
            }
        }
        matches.push(quad);
        joined = 1;
    }
    matches
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lines of monospaced text, 10 points per character and 20 per line.
    fn layout(lines: &[&str]) -> TextLayout {
        TextLayout {
            lines: lines
                .iter()
                .enumerate()
                .map(|(row, content)| {
                    let y = row as f32 * 20.0;
                    let chars: Vec<TextChar> = content
                        .chars()
                        .enumerate()
                        .map(|(column, character)| TextChar {
                            character,
                            quad: Rect::new(
                                column as f32 * 10.0,
                                y,
                                column as f32 * 10.0 + 10.0,
                                y + 12.0,
                            )
                            .into(),
                        })
                        .collect();
                    let width = content.chars().count() as f32 * 10.0;
                    TextLine {
                        bounds: Rect::new(0.0, y, width, y + 12.0),
                        chars,
                    }
                })
                .collect(),
        }
    }

    #[test]
    fn selects_within_a_line_in_either_direction() {
        let text = layout(&["hello world"]);
        let forward = text
            .select(Point::new(1.0, 5.0), Point::new(52.0, 5.0))
            .unwrap();
        assert_eq!(text.text(forward), "hello");
        let backward = text
            .select(Point::new(52.0, 5.0), Point::new(1.0, 5.0))
            .unwrap();
        assert_eq!(forward, backward);
        assert_eq!(
            text.highlight(forward),
            vec![Rect::new(0.0, 0.0, 50.0, 12.0)]
        );
    }

    #[test]
    fn selects_across_lines() {
        let text = layout(&["first line", "second line", "third"]);
        let selection = text
            .select(Point::new(62.0, 5.0), Point::new(22.0, 45.0))
            .unwrap();
        assert_eq!(text.text(selection), "line\nsecond line\nth");
        assert_eq!(text.highlight(selection).len(), 3);
    }

    #[test]
    fn points_outside_text_snap_to_the_nearest_line() {
        let text = layout(&["abc", "def"]);
        let caret = text.caret_at(Point::new(500.0, 25.0)).unwrap();
        assert_eq!(caret, Caret { line: 1, offset: 3 });
        let above = text.caret_at(Point::new(-5.0, -50.0)).unwrap();
        assert_eq!(above, Caret { line: 0, offset: 0 });
        assert!(text.is_over_text(Point::new(5.0, 5.0)));
        assert!(!text.is_over_text(Point::new(5.0, 15.0)));
    }

    #[test]
    fn word_and_line_selection() {
        let text = layout(&["one two, three"]);
        let word = text.select_word(Point::new(55.0, 5.0)).unwrap();
        assert_eq!(text.text(word), "two");
        assert_eq!(
            text.select_word(Point::new(75.0, 5.0))
                .map(|word| text.text(word)),
            None
        );
        let line = text.select_line(Point::new(5.0, 5.0)).unwrap();
        assert_eq!(text.text(line), "one two, three");
    }

    fn snippet(lines: &[&str], line: usize, word: &str) -> [String; 3] {
        let start = lines[line].find(word).unwrap();
        let column = lines[line][..start].chars().count() as f32 * 10.0;
        let width = word.chars().count() as f32 * 10.0;
        let top = line as f32 * 20.0;
        let quad = Rect::new(column, top, column + width, top + 12.0).into();
        let Snippet {
            before,
            found,
            after,
        } = layout(lines).snippet(&quad);
        [before, found, after]
    }

    #[test]
    fn a_snippet_reads_on_across_lines() {
        assert_eq!(
            snippet(&["The river rose", "all night  long."], 1, "night"),
            ["…river rose all ", "night", " long."]
        );
        assert_eq!(
            snippet(&["A well-", "known river", "rose"], 1, "river"),
            ["A well-known ", "river", " rose"]
        );
        let mut apart = layout(&["Heading", "", "", "Body"]);
        apart.lines.drain(1..3);
        let body = apart.snippet(&Rect::new(0.0, 60.0, 40.0, 72.0).into());
        assert_eq!((body.before.as_str(), body.found.as_str()), ("", "Body"));
    }

    #[test]
    fn right_to_left_matches_are_whole() {
        let letter = |x: f32, y: f32| Quad::from(Rect::new(x, y, x + 10.0, y + 12.0));
        let bounds = |quads: Vec<Quad>, letters| -> Vec<Rect> {
            let whole = whole_matches(quads, letters);
            whole.iter().map(Quad::bounds).collect()
        };
        let twice = vec![
            letter(90.0, 0.0),
            letter(80.0, 0.0),
            letter(70.0, 0.0),
            letter(60.0, 0.0),
        ];
        assert_eq!(
            bounds(twice, 2),
            [
                Rect::new(80.0, 0.0, 100.0, 12.0),
                Rect::new(60.0, 0.0, 80.0, 12.0)
            ]
        );
        let left_to_right = vec![letter(0.0, 0.0), letter(10.0, 0.0), letter(0.0, 20.0)];
        assert_eq!(bounds(left_to_right, 5).len(), 3);
    }

    #[test]
    fn a_snippet_is_cut_between_words() {
        let line = "one two three four five six seven eight nine ten eleven twelve thirteen \
                    fourteen fifteen";
        let [before, found, after] = snippet(&[line], 0, "seven");
        assert_eq!(before, "…four five six ");
        assert_eq!(found, "seven");
        assert_eq!(after, " eight nine ten eleven twelve…");
        let wide = "漢".repeat(100);
        let [_, found, _] = snippet(&[&wide], 0, &wide);
        assert_eq!(found.chars().count(), SNIPPET_COLUMNS / 2 + 1);
        let nowhere = Rect::new(900.0, 900.0, 910.0, 910.0).into();
        assert_eq!(layout(&["text"]).snippet(&nowhere), Snippet::default());
    }

    #[test]
    fn search_ignores_case_and_line_ends() {
        let text = layout(&["The River  rose", "all night, the river"]);
        let found: Vec<Rect> = text.search(" river ").iter().map(Quad::bounds).collect();
        assert_eq!(
            found,
            [
                Rect::new(40.0, 0.0, 90.0, 12.0),
                Rect::new(150.0, 20.0, 200.0, 32.0)
            ]
        );
        let found: Vec<Rect> = text.search("ROSE all").iter().map(Quad::bounds).collect();
        assert_eq!(
            found,
            [
                Rect::new(110.0, 0.0, 150.0, 12.0),
                Rect::new(0.0, 20.0, 30.0, 32.0)
            ]
        );
        assert_eq!(text.search("river rose").len(), 1);
        assert!(text.search("  ").is_empty());
        assert!(text.search("rivers").is_empty());
    }

    #[test]
    fn right_to_left_text_is_selected_in_reading_order() {
        // "שלום abc" as it is on the page: abc on the left, reading right.
        let mut text = layout(&["שלום abc"]);
        for (index, char) in text.lines[0].chars.iter_mut().enumerate() {
            let column = if index < 5 { 7 - index } else { index - 5 };
            let x = column as f32 * 10.0;
            char.quad = Rect::new(x, 0.0, x + 10.0, 12.0).into();
        }
        let select = |from: f32, to: f32| {
            let selection = text.select(Point::new(from, 5.0), Point::new(to, 5.0));
            text.text(selection.unwrap())
        };
        assert_eq!(select(79.0, 58.0), "של");
        assert_eq!(select(58.0, 79.0), "של");
        assert_eq!(select(500.0, 41.0), "שלום");
        assert_eq!(select(1.0, 18.0), "ab");
        let word = text.select_word(Point::new(42.0, 5.0)).unwrap();
        assert_eq!(text.text(word), "שלום");
    }

    #[test]
    fn select_all_and_empty_layouts() {
        let text = layout(&["a", "", "b"]);
        assert_eq!(text.text(text.select_all().unwrap()), "a\n\nb");
        let empty = TextLayout::default();
        assert!(empty.is_empty());
        assert_eq!(
            empty.select(Point::new(0.0, 0.0), Point::new(1.0, 1.0)),
            None
        );
        assert_eq!(empty.select_all(), None);
    }
}
