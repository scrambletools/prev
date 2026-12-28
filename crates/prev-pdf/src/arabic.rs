//! Search in Arabic text.
//!
//! Many Arabic fonts draw a dotted letter as a bare shape and its dots. A
//! PDF from a browser says which letter the two are, and PDFium gives it to
//! the dots, which can take no width. That leaves a gap where the shape is,
//! as if there were a space in the middle of the word. Here the letters are
//! read by where they are on the page, and such a gap can be part of a word.

use unicode_normalization::UnicodeNormalization;

use crate::geometry::Rect;

/// Gaps wider than this, for text of size 1, separate words.
pub(crate) const SPACE_GAP: f32 = 0.15;
/// Gaps wider than this separate columns.
const COLUMN_GAP: f32 = 2.0;
/// Characters narrower than this have no width of their own.
const NO_WIDTH: f32 = 0.02;
/// How far apart characters may be that touch.
const TOUCHING: f32 = 0.1;
/// How far apart the baselines of one line's characters may be.
const BASELINE: f32 = 0.3;

/// A character on the page. Spaces that aren't in the file are left out.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Letter {
    pub character: char,
    pub bounds: Rect,
    pub baseline: f32,
    pub size: f32,
    /// Its line in the page's order, which reads one column after the other.
    pub line: usize,
}

impl Letter {
    fn has_no_width(&self) -> bool {
        self.bounds.width() < NO_WIDTH * self.size
    }

    /// Whether this is a vowel mark or such, or a shape the file has no
    /// letter for.
    fn is_blank(&self) -> bool {
        self.character == char::REPLACEMENT_CHARACTER || is_ignored(self.character)
    }

    /// Whether this is only the dots of a letter, or a later letter of a
    /// ligature.
    pub fn is_shapeless(&self) -> bool {
        self.has_no_width() && is_arabic(self.character)
    }
}

/// A character to match, folded, and the box it is highlighted with.
#[derive(Debug, Clone, Copy)]
enum Item {
    Character(char, Rect, usize),
    /// A gap that may be the shape of the letter after it, or a space.
    Gap,
}

pub(crate) fn is_arabic(character: char) -> bool {
    matches!(character, '\u{0620}'..='\u{064A}' | '\u{066E}'..='\u{06D3}'
        | '\u{06D5}' | '\u{06EE}' | '\u{06EF}' | '\u{06FA}'..='\u{06FF}'
        | '\u{0750}'..='\u{077F}' | '\u{0870}'..='\u{088E}' | '\u{08A0}'..='\u{08C9}'
        | '\u{FB50}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFC}')
}

/// Vowel marks, the stretching tatweel and invisible direction and joining
/// characters, none of which change what a word is.
fn is_ignored(character: char) -> bool {
    matches!(character, '\u{0610}'..='\u{061A}' | '\u{061C}' | '\u{0640}'
        | '\u{064B}'..='\u{065F}' | '\u{0670}' | '\u{06D6}'..='\u{06DC}'
        | '\u{06DF}'..='\u{06E8}' | '\u{06EA}'..='\u{06ED}' | '\u{08CA}'..='\u{08FF}'
        | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
        | '\u{FEFF}')
}

/// `characters` as they are compared: letters in their basic form, in lower
/// case, without vowel marks.
fn folded(characters: impl Iterator<Item = char>) -> impl Iterator<Item = char> {
    characters
        .nfkc()
        .flat_map(char::to_lowercase)
        .filter(|character| !is_ignored(*character))
        .map(|character| {
            if character.is_whitespace() || character.is_control() {
                ' '
            } else {
                character
            }
        })
}

/// The boxes of `needle` in `letters`, each with the line it starts on.
pub(crate) fn search(letters: &[Letter], needle: &str) -> Vec<(usize, Rect)> {
    let folded: String = folded(needle.chars()).collect();
    let words: Vec<&str> = folded.split_whitespace().collect();
    let needle: Vec<char> = words.join(" ").chars().collect();
    if needle.is_empty() {
        return Vec::new();
    }
    let mut found = Vec::new();
    for row in rows(letters) {
        let items = items(row);
        let mut start = 0;
        while start < items.len() {
            if let Item::Character(_, _, line) = items[start]
                && let Some((end, bounds)) = match_at(&items, start, &needle)
            {
                found.push((line, bounds));
                start = end;
            } else {
                start += 1;
            }
        }
    }
    found
}

/// Where the match of `needle` from `items[start]` ends, and its box.
fn match_at(items: &[Item], start: usize, needle: &[char]) -> Option<(usize, Rect)> {
    let mut bounds: Option<Rect> = None;
    let mut index = start;
    let mut matched = 0;
    while matched < needle.len() {
        match *items.get(index)? {
            Item::Character(character, area, _) if character == needle[matched] => {
                bounds = Some(bounds.map_or(area, |bounds| bounds.union(&area)));
                matched += 1;
            }
            Item::Gap if matched > 0 => {
                // Rather the space itself if there is one.
                let spaced = matches!(
                    items.get(index + 1),
                    Some(Item::Character(' ', ..) | Item::Gap)
                );
                if needle[matched] == ' ' && !spaced {
                    matched += 1;
                }
            }
            _ => return None,
        }
        index += 1;
    }
    Some((index, bounds?))
}

/// Puts the dots of `line` on its baseline; they are drawn above or below it.
pub(crate) fn level_dots(line: &mut [Letter]) {
    let Some(shape) = line.iter().find(|letter| !letter.has_no_width()).copied() else {
        return;
    };
    for dots in line.iter_mut().filter(|letter| letter.has_no_width()) {
        dots.baseline = shape.baseline;
        dots.bounds.y0 = shape.bounds.y0;
        dots.bounds.y1 = shape.bounds.y1;
    }
}

/// The letters of each line of the page that has Arabic in it. A
/// line can come in parts, even within a word.
fn rows(letters: &[Letter]) -> Vec<Vec<Letter>> {
    let mut sorted = letters.to_vec();
    sorted.sort_by(|a, b| a.baseline.total_cmp(&b.baseline));
    let mut rows: Vec<Vec<Letter>> = Vec::new();
    for letter in sorted {
        match rows.last_mut() {
            Some(row)
                if row.last().is_some_and(|last| {
                    letter.baseline - last.baseline < BASELINE * last.size.min(letter.size)
                }) =>
            {
                row.push(letter);
            }
            _ => rows.push(vec![letter]),
        }
    }
    rows.retain(|row| row.iter().any(|letter| is_arabic(letter.character)));
    rows
}

/// The characters of a line in reading order, right to left.
fn items(mut row: Vec<Letter>) -> Vec<Item> {
    row.retain(|letter| !is_ignored(letter.character) || !letter.has_no_width());
    row.sort_by(|a, b| b.bounds.x0.total_cmp(&a.bounds.x0));
    // Some files give a letter to both its shape and its dots.
    row.dedup_by(|dots, shape| {
        dots.character == shape.character && dots.is_shapeless() && !shape.has_no_width()
    });
    order_ligatures(&mut row);
    order_left_to_right(&mut row, |letter| letter.character);

    let mut items: Vec<Item> = Vec::new();
    // The letter before, and where the text so far ends on the left.
    let mut before: Option<(Letter, f32)> = None;
    for letter in row {
        let mut area = letter.bounds;
        let mut left = area.x0;
        if let Some((last, edge)) = before {
            left = left.min(edge);
            let gap = (edge - area.x1) / letter.size;
            if gap > COLUMN_GAP {
                items.push(Item::Character('\n', area, letter.line));
            } else if gap > 0.0 && (letter.is_shapeless() || last.is_shapeless()) {
                // The dots are somewhere over the shape, which fills the gap.
                if last.is_shapeless()
                    && let Some(Item::Character(_, shape, _)) = items.last_mut()
                {
                    shape.x0 = area.x1;
                }
                if letter.is_shapeless() {
                    area.x1 = edge;
                }
                if gap > SPACE_GAP {
                    items.push(Item::Gap);
                }
            } else if gap > SPACE_GAP {
                push(&mut items, ' ', area, letter.line);
            }
        }
        if letter.is_blank() {
            items.push(Item::Gap);
        } else {
            for character in folded(std::iter::once(letter.character)) {
                push(&mut items, character, area, letter.line);
            }
        }
        before = Some((letter, left));
    }
    items
}

/// Which characters of a line are spaces PDFium put inside a word. `added`
/// tells the spaces that aren't in the file.
pub(crate) fn false_spaces(line: &[Letter], added: &[bool]) -> Vec<bool> {
    let has_spaces = line
        .iter()
        .zip(added)
        .any(|(letter, added)| letter.character == ' ' && !added);
    let beside_dots = |index: usize| {
        let before = index.checked_sub(1).and_then(|before| line.get(before));
        before.is_some_and(Letter::is_shapeless)
            || line.get(index + 1).is_some_and(Letter::is_shapeless)
    };
    (0..line.len())
        .map(|index| has_spaces && added[index] && beside_dots(index))
        .collect()
}

/// Adds `character`, with runs of spaces as one.
fn push(items: &mut Vec<Item>, character: char, area: Rect, line: usize) {
    if character != ' ' || !matches!(items.last(), Some(Item::Character(' ', ..))) {
        items.push(Item::Character(character, area, line));
    }
}

/// Puts the later letters of a ligature, such as the alef of a lam-alef,
/// after its first. The first can have the whole shape and the others no
/// width, at its right edge.
fn order_ligatures(row: &mut [Letter]) {
    let mut index = 0;
    while index < row.len() {
        let start = index;
        while index < row.len() && row[index].is_shapeless() {
            index += 1;
        }
        if index == start || index == row.len() {
            index += 1;
            continue;
        }
        let (letter, first) = (row[start], row[index]);
        let touches = |edge: f32| (letter.bounds.x0 - edge).abs() < TOUCHING * first.size;
        // Dots have their own shape on their right, except that nothing
        // shows it at the start of a line; an alef has no dots.
        let on_the_right = match start.checked_sub(1).map(|before| &row[before]) {
            Some(before) => !before.is_blank() && touches(before.bounds.x0),
            None => letter.character == 'ا',
        };
        if on_the_right && is_arabic(first.character) && touches(first.bounds.x1) {
            row[start..=index].rotate_right(1);
        }
        index += 1;
    }
}

/// Turns numbers and words of other scripts, which read left to right, back
/// around within a line sorted from right to left.
pub(crate) fn order_left_to_right<T>(row: &mut [T], character: impl Fn(&T) -> char) {
    let is_word = |letter: &T| character(letter).is_alphabetic() && !is_rtl(character(letter));
    let is_digit = |letter: &T| character(letter).is_numeric();
    let mut start = 0;
    while start < row.len() {
        if !is_word(&row[start]) && !is_digit(&row[start]) {
            start += 1;
            continue;
        }
        let mut end = start + 1;
        let mut next = end;
        let mut spaced = false;
        while next < row.len() && !is_rtl(character(&row[next])) {
            let space = character(&row[next]).is_whitespace();
            spaced |= space;
            // Numbers side by side read right to left, words don't.
            if is_word(&row[next]) || (is_digit(&row[next]) && !spaced) {
                end = next + 1;
                spaced = false;
            }
            next += 1;
        }
        row[start..end].reverse();
        start = end;
    }
}

pub(crate) fn is_rtl(character: char) -> bool {
    matches!(character, '\u{0590}'..='\u{05FF}' | '\u{FB1D}'..='\u{FB4F}') || is_arabic(character)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn letter(character: char, x0: f32, x1: f32) -> Letter {
        Letter {
            character,
            bounds: Rect::new(x0, 0.0, x1, 12.0),
            baseline: 10.0,
            size: 10.0,
            line: 0,
        }
    }

    /// The boxes of `needle` from left to right edge.
    fn found(letters: &[Letter], needle: &str) -> Vec<(f32, f32)> {
        search(letters, needle)
            .iter()
            .map(|(_, area)| (area.x0, area.x1))
            .collect()
    }

    #[test]
    fn dots_stand_for_the_shape_under_them() {
        // The dots of the second letter are at the left of its shape, those
        // of the last in the middle.
        let line = [
            letter('م', 90.0, 100.0),
            letter('ن', 80.0, 80.0),
            letter(' ', 75.0, 80.0),
            letter('ا', 70.0, 75.0),
            letter('خ', 64.0, 64.0),
            letter('ر', 50.0, 60.0),
        ];
        assert_eq!(found(&line, "من"), [(80.0, 100.0)]);
        assert_eq!(found(&line, "من اخر"), [(50.0, 100.0)]);
        assert_eq!(found(&line, "خ"), [(60.0, 70.0)]);
    }

    #[test]
    fn a_gap_is_a_space_when_the_file_has_none() {
        let line = [
            letter('م', 90.0, 100.0),
            letter('ا', 85.0, 90.0),
            letter('ل', 70.0, 80.0),
            letter('م', 60.0, 70.0),
        ];
        assert_eq!(found(&line, "ما لم"), [(60.0, 100.0)]);
        assert!(found(&line, "مال").is_empty());
    }

    #[test]
    fn spelling_variants_match() {
        let forms = [
            letter('\u{FEE3}', 90.0, 100.0),
            letter('\u{0640}', 85.0, 90.0),
            letter('\u{064E}', 87.0, 87.0),
            letter('\u{FEFC}', 75.0, 85.0),
        ];
        assert_eq!(found(&forms, "ملا"), [(75.0, 100.0)]);
        let ligature = [
            letter('س', 90.0, 100.0),
            letter('ا', 90.0, 90.0),
            letter('ل', 80.0, 90.0),
            letter('م', 70.0, 80.0),
        ];
        assert_eq!(found(&ligature, "سلام"), [(70.0, 100.0)]);
    }

    #[test]
    fn numbers_and_latin_words_read_left_to_right() {
        let mut line = vec![letter('و', 90.0, 100.0), letter(' ', 85.0, 90.0)];
        line.extend([letter('6', 75.0, 80.0), letter('4', 80.0, 85.0)]);
        line.extend([letter(' ', 70.0, 75.0), letter('م', 60.0, 70.0)]);
        assert_eq!(found(&line, "و 64 م"), [(60.0, 100.0)]);
        assert!(found(&line, "و 46").is_empty());
    }
}
