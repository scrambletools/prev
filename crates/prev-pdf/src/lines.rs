//! Puts the characters PDFium finds on a page into lines.

use crate::arabic::{self, Letter, is_rtl};
use crate::geometry::{Point, Quad};
use crate::object::PageSpace;
use crate::pdfium::Char;
use crate::text::{TextChar, TextLayout, TextLine};

/// A gap wider than this many times the text's size starts another line, as
/// between the columns of a table.
const COLUMN_GAP: f64 = 1.2;

/// A character on its way into a line.
struct Placed {
    char: Char,
    /// Its box along and across the text: start, end, below and above the
    /// baseline.
    along: (f64, f64),
    across: (f64, f64),
}

impl Placed {
    fn new(mut char: Char) -> Self {
        // Text of a negative size goes the other way.
        if char.size < 0.0 {
            char.size = -char.size;
            char.direction = (-char.direction.0, -char.direction.1);
        }
        let (dx, dy) = char.direction;
        let measure = |[x0, y0, x1, y1]: [f64; 4]| {
            let corners = [(x0, y0), (x1, y0), (x0, y1), (x1, y1)];
            let along = corners.map(|(x, y)| x * dx + y * dy);
            let across = corners.map(|(x, y)| y * dx - x * dy);
            let low = |values: [f64; 4]| values.into_iter().fold(f64::INFINITY, f64::min);
            let high = |values: [f64; 4]| values.into_iter().fold(f64::NEG_INFINITY, f64::max);
            ((low(along), high(along)), (low(across), high(across)))
        };
        let (mut along, mut across) = measure(char.room);
        // On a slant the room is that of an upright box around it.
        let upright = dx.abs() < 1e-3 || dy.abs() < 1e-3;
        if !upright {
            let base = char.origin.1 * dx - char.origin.0 * dy;
            across = (base - 0.2 * char.size, base + 0.8 * char.size);
            let start = char.origin.0 * dx + char.origin.1 * dy;
            let wide = (char.ink[2] - char.ink[0]).max(char.ink[3] - char.ink[1]);
            along = (start, start + wide.min(char.size));
        }
        Self {
            char,
            along,
            across,
        }
    }

    fn height(&self) -> f64 {
        self.across.1 - self.across.0
    }

    fn quad(&self, space: &PageSpace) -> Quad {
        let (dx, dy) = self.char.direction;
        let at = |along: f64, across: f64| -> Point {
            space.to_prev(along * dx - across * dy, along * dy + across * dx)
        };
        Quad {
            ul: at(self.along.0, self.across.1),
            ur: at(self.along.1, self.across.1),
            ll: at(self.along.0, self.across.0),
            lr: at(self.along.1, self.across.0),
        }
    }
}

/// Whether `next` is on the same line as those before it. PDFium starts
/// another after a raised letter, such as a footnote's, and where it does it
/// is `broken`.
fn goes_on(line: &[Placed], next: &Placed, broken: bool) -> bool {
    let Some(last) = line.last() else {
        return true;
    };
    let turned =
        |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).abs() > 0.02 || (a.1 - b.1).abs() > 0.02;
    if turned(last.char.direction, next.char.direction) {
        return false;
    }
    let size = last.char.size.max(next.char.size);
    let gap = (next.along.0 - last.along.1).max(last.along.0 - next.along.1);
    if gap > size * COLUMN_GAP {
        return false;
    }
    // The tallest of the line says where it is.
    let tallest = line
        .iter()
        .max_by(|a, b| a.height().total_cmp(&b.height()))
        .unwrap_or(last);
    let shared = tallest.across.1.min(next.across.1) - tallest.across.0.max(next.across.0);
    let enough = shared > 0.3 * tallest.height().min(next.height());
    // A line that begins again below it can still reach into it.
    let leftward = is_rtl(last.char.character) || is_rtl(next.char.character);
    let back = broken
        && match leftward {
            true => next.along.0 >= last.along.1,
            false => next.along.1 <= last.along.0,
        };
    enough && !back
}

/// A page's text.
#[derive(Default)]
pub(crate) struct Lines {
    /// In the order PDFium reads them.
    pub layout: TextLayout,
    /// The characters of its horizontal lines, without the spaces PDFium
    /// adds.
    pub letters: Vec<Letter>,
}

/// Puts together the parts of lines that read from right to left, which
/// PDFium takes for lines of their own, in an order of theirs.
fn joined(parts: Vec<Vec<Placed>>) -> Vec<Vec<Placed>> {
    let base = |part: &[Placed]| {
        let char = &part[0].char;
        (char.origin.1, char.size)
    };
    let same_row = |a: &[Placed], b: &[Placed]| {
        let across = |part: &[Placed]| part[0].char.direction.0 > 0.999;
        let ((a_base, a_size), (b_base, b_size)) = (base(a), base(b));
        across(a) && across(b) && (a_base - b_base).abs() < 0.1 * a_size.min(b_size)
    };
    let mut rows: Vec<Vec<Vec<Placed>>> = Vec::new();
    for part in parts {
        match rows.last_mut() {
            Some(row) if same_row(&row[0], &part) => row.push(part),
            _ => rows.push(vec![part]),
        }
    }
    let mut lines: Vec<Vec<Placed>> = Vec::new();
    for row in rows {
        let leftward = row
            .iter()
            .flatten()
            .any(|placed| is_rtl(placed.char.character));
        if row.len() == 1 || !leftward {
            lines.extend(row);
            continue;
        }
        let mut row: Vec<Placed> = row.into_iter().flatten().collect();
        row.retain(|placed| !placed.char.added);
        row.sort_by(|a, b| b.along.1.total_cmp(&a.along.1));
        let start = lines.len();
        let mut edge = f64::INFINITY;
        for placed in row {
            let gap = (edge - placed.along.1) / placed.char.size;
            let line = match lines[start..].last_mut() {
                Some(line) if gap < COLUMN_GAP => line,
                _ => {
                    lines.push(Vec::new());
                    edge = placed.along.1;
                    let end = lines.len() - 1;
                    &mut lines[end]
                }
            };
            if gap.is_finite() && !line.is_empty() && gap > f64::from(arabic::SPACE_GAP) {
                line.push(Placed {
                    char: Char {
                        character: ' ',
                        added: true,
                        ..placed.char
                    },
                    along: (placed.along.1, edge),
                    across: placed.across,
                });
            }
            edge = edge.min(placed.along.0);
            line.push(placed);
        }
        for line in &mut lines[start..] {
            arabic::order_left_to_right(line, |placed| placed.char.character);
        }
    }
    lines
}

/// Puts the characters of a page into lines.
pub(crate) fn read(chars: &[Char], space: &PageSpace) -> Lines {
    let mut lines: Vec<Vec<Placed>> = Vec::new();
    let mut line: Vec<Placed> = Vec::new();
    // A space PDFium found between two characters.
    let mut space_before = false;
    let mut broken = false;
    for char in chars {
        if matches!(char.character, '\r' | '\n') {
            // Also where only a raised letter ends; see `goes_on`.
            broken = true;
            continue;
        }
        if char.character.is_control() || matches!(char.character, '\u{fffe}' | '\u{feff}') {
            continue;
        }
        if char.added && char.character.is_whitespace() {
            space_before = !line.is_empty();
            continue;
        }
        let placed = Placed::new(*char);
        if !line.is_empty() && !goes_on(&line, &placed, std::mem::take(&mut broken)) {
            lines.push(std::mem::take(&mut line));
            space_before = false;
        }
        broken = false;
        if std::mem::take(&mut space_before)
            && let Some(last) = line.last()
        {
            // The space is what lies between the two.
            let (from, to) = if placed.along.0 >= last.along.1 {
                (last.along.1, placed.along.0)
            } else if placed.along.1 <= last.along.0 {
                (placed.along.1, last.along.0)
            } else {
                (last.along.1, last.along.1)
            };
            let between = Placed {
                char: Char {
                    character: ' ',
                    added: true,
                    ..last.char
                },
                along: (from, to),
                across: last.across,
            };
            line.push(between);
        }
        line.push(placed);
    }
    if !line.is_empty() {
        lines.push(line);
    }
    let mut read = Lines::default();
    for line in joined(lines) {
        finish(&mut read, line, space);
    }
    read
}

fn finish(lines: &mut Lines, line: Vec<Placed>, space: &PageSpace) {
    let index = lines.layout.lines.len();
    let letters: Vec<Letter> = line
        .iter()
        .map(|placed| {
            let origin = placed.char.origin;
            Letter {
                character: placed.char.character,
                bounds: placed.quad(space).bounds(),
                baseline: space.to_prev(origin.0, origin.1).y,
                size: placed.char.size as f32,
                line: index,
            }
        })
        .collect();
    let added: Vec<bool> = line.iter().map(|placed| placed.char.added).collect();
    let chars: Vec<TextChar> = line
        .iter()
        .zip(arabic::false_spaces(&letters, &added))
        .filter(|(_, is_false)| !is_false)
        .map(|(placed, _)| TextChar {
            character: placed.char.character,
            quad: placed.quad(space),
        })
        .collect();
    let bounds = chars
        .iter()
        .map(|char| char.quad.bounds())
        .reduce(|a, b| a.union(&b));
    let Some(bounds) = bounds else {
        return;
    };
    if chars.iter().all(|char| char.character.is_whitespace()) {
        return;
    }
    lines.layout.lines.push(TextLine { bounds, chars });
    let start = lines.letters.len();
    for ((placed, letter), added) in line.iter().zip(letters).zip(added) {
        let quad = placed.quad(space);
        let upright = (quad.ll.y - quad.lr.y).abs() < 0.01 && quad.ul.y < quad.ll.y;
        if upright && !added {
            lines.letters.push(letter);
        }
    }
    arabic::level_dots(&mut lines.letters[start..]);
}
