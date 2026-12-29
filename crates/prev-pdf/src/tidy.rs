//! Leaves out of a content stream what no longer does anything once text or
//! drawings were taken out of it.
//!
//! What only led up to a removed word can tell what it was: where each
//! letter began, the spacing that made it fit, a clip cut to its shape. So
//! everything that draws nothing itself waits here until something is drawn
//! that needs it, and what is replaced or undone before that is dropped.

use crate::content::{Operand, Operation, Operations};
use crate::redact::Matrix;

/// Something waiting for the next thing drawn.
enum Item {
    /// `q`
    Save,
    /// `BT`
    Begin,
    /// `BMC` or `BDC`
    Mark(Vec<u8>),
    /// A setting, which a later one with the same key replaces.
    Setting {
        key: Vec<u8>,
        bytes: Vec<u8>,
    },
    /// A clip, which nothing replaces.
    Clip(Vec<u8>),
    Transform(Matrix),
    /// Where text goes, with the leading it sets.
    Place {
        bytes: Vec<u8>,
        leading: Option<f64>,
    },
}

#[derive(Default)]
struct Tidier {
    out: Vec<u8>,
    waiting: Vec<Item>,
    /// Whether each `q` open here was written.
    saves: Vec<bool>,
    /// Whether each piece of marked content open here was.
    marks: Vec<bool>,
    /// Whether the `BT` open here was.
    text: Option<bool>,
    draws: bool,
}

/// A number with as many digits as a page can show the difference of.
pub(crate) fn precise(value: f64) -> String {
    let whole = value.abs().max(1e-9).log10().floor() as i32 + 1;
    let digits = (9 - whole).clamp(0, 10) as usize;
    let mut text = format!("{value:.digits$}");
    if text.contains('.') {
        text.truncate(text.trim_end_matches('0').trim_end_matches('.').len());
    }
    if text == "-0" { "0".into() } else { text }
}

pub(crate) fn matrix(Matrix(values): Matrix) -> String {
    values.map(precise).join(" ")
}

/// Which setting an operator changes, with those it replaces besides its
/// own. `None` when it is not a setting.
fn setting(operation: &Operation) -> Option<(Vec<u8>, &'static [&'static str])> {
    const FILL: &[&str] = &["fill", "fill space"];
    const STROKE: &[&str] = &["stroke", "stroke space"];
    let (key, replaces) = match operation.operator.as_slice() {
        b"g" | b"rg" | b"k" => ("fill", FILL),
        b"G" | b"RG" | b"K" => ("stroke", STROKE),
        // A color in the space chosen before.
        b"sc" | b"scn" => ("fill", &[] as &[&str]),
        b"SC" | b"SCN" => ("stroke", &[] as &[&str]),
        b"cs" => ("fill space", FILL),
        b"CS" => ("stroke space", STROKE),
        b"gs" => {
            let mut key = b"gs/".to_vec();
            key.extend(operation.name()?);
            return Some((key, &[]));
        }
        operator @ (b"w" | b"J" | b"j" | b"M" | b"d" | b"ri" | b"i" | b"Tc" | b"Tw" | b"Tz"
        | b"TL" | b"Tf" | b"Tr" | b"Ts") => return Some((operator.to_vec(), &[])),
        _ => return None,
    };
    Some((key.as_bytes().to_vec(), replaces))
}

impl Tidier {
    fn write(&mut self, bytes: &[u8]) {
        self.out.extend_from_slice(bytes);
        self.out.push(b'\n');
    }

    fn flush(&mut self) {
        for item in std::mem::take(&mut self.waiting) {
            match item {
                Item::Save => self.write(b"q"),
                Item::Begin => self.write(b"BT"),
                Item::Mark(bytes)
                | Item::Setting { bytes, .. }
                | Item::Clip(bytes)
                | Item::Place { bytes, .. } => self.write(&bytes),
                Item::Transform(by) => self.write(format!("{} cm", matrix(by)).as_bytes()),
            }
        }
        self.saves.fill(true);
        self.marks.fill(true);
        if let Some(written) = &mut self.text {
            *written = true;
        }
    }

    fn set(&mut self, key: Vec<u8>, bytes: Vec<u8>, replaces: &[&str]) {
        let mut at = self.waiting.len();
        while at > 0 && !matches!(self.waiting[at - 1], Item::Save) {
            at -= 1;
            if let Item::Setting { key: before, .. } = &self.waiting[at]
                && (*before == key || replaces.iter().any(|other| other.as_bytes() == before))
            {
                self.waiting.remove(at);
            }
        }
        self.waiting.push(Item::Setting { key, bytes });
    }

    fn transform(&mut self, by: Matrix) {
        for at in (0..self.waiting.len()).rev() {
            match &self.waiting[at] {
                Item::Transform(before) => {
                    let both = by.then(*before);
                    self.waiting.remove(at);
                    self.waiting.push(Item::Transform(both));
                    return;
                }
                // A soft mask is placed where its settings are chosen.
                Item::Setting { key, .. } if !key.starts_with(b"gs/") => {}
                Item::Mark(_) | Item::Begin => {}
                _ => break,
            }
        }
        self.waiting.push(Item::Transform(by));
    }

    fn restore(&mut self) {
        let Some(written) = self.saves.pop() else {
            // Every reader passes over one too many.
            return;
        };
        let from = match written {
            true => 0,
            false => self
                .waiting
                .iter()
                .rposition(|item| matches!(item, Item::Save))
                .unwrap_or(0),
        };
        // Text and marked content can begin here and end outside.
        let undone = self.waiting.split_off(from);
        let kept = undone
            .into_iter()
            .filter(|item| matches!(item, Item::Begin | Item::Mark(_)));
        self.waiting.extend(kept);
        if written {
            self.write(b"Q");
        }
    }

    fn end_text(&mut self) {
        let mut leading = None;
        self.waiting.retain(|item| match item {
            Item::Place { leading: set, .. } => {
                leading = set.or(leading);
                false
            }
            Item::Begin => false,
            _ => true,
        });
        if let Some(leading) = leading {
            let bytes = format!("{} TL", precise(leading)).into_bytes();
            self.set(b"TL".to_vec(), bytes, &[]);
        }
        if self.text.take() == Some(true) {
            self.write(b"ET");
        }
    }

    fn end_mark(&mut self) {
        match self.marks.pop() {
            Some(false) => {
                let last = self
                    .waiting
                    .iter()
                    .rposition(|item| matches!(item, Item::Mark(_)));
                if let Some(last) = last {
                    self.waiting.remove(last);
                }
            }
            Some(true) => self.write(b"EMC"),
            None => {}
        }
    }
}

/// The content without what does nothing, and whether it draws anything.
pub(crate) fn tidy(content: &[u8]) -> (Vec<u8>, bool) {
    let mut tidier = Tidier::default();
    // The path being made, and whether it clips.
    let mut path: Vec<u8> = Vec::new();
    let mut clips = false;
    for operation in Operations::new(content) {
        let bytes = &content[operation.range.clone()];
        if let Some((key, replaces)) = setting(&operation) {
            tidier.set(key, bytes.to_vec(), replaces);
            continue;
        }
        match operation.operator.as_slice() {
            b"q" => {
                tidier.saves.push(false);
                tidier.waiting.push(Item::Save);
            }
            b"Q" => tidier.restore(),
            b"cm" => {
                if let Some(by) = operation.numbers() {
                    tidier.transform(Matrix(by));
                }
            }
            b"BT" => {
                tidier.end_text();
                tidier.text = Some(false);
                tidier.waiting.push(Item::Begin);
            }
            b"ET" => tidier.end_text(),
            b"Td" | b"TD" | b"Tm" | b"T*" => {
                let leading = match (operation.operator.as_slice(), operation.operands.get(1)) {
                    (b"TD", Some(Operand::Number(up))) => Some(-up),
                    _ => None,
                };
                let bytes = bytes.to_vec();
                tidier.waiting.push(Item::Place { bytes, leading });
            }
            b"BMC" | b"BDC" => {
                tidier.marks.push(false);
                tidier.waiting.push(Item::Mark(bytes.to_vec()));
            }
            b"EMC" => tidier.end_mark(),
            b"MP" | b"DP" => tidier.write(bytes),
            b"m" | b"l" | b"c" | b"v" | b"y" | b"re" | b"h" | b"W" | b"W*" => {
                clips |= matches!(operation.operator.as_slice(), b"W" | b"W*");
                path.extend_from_slice(bytes);
                path.push(b'\n');
            }
            b"n" => {
                if clips {
                    path.push(b'n');
                    let path = std::mem::take(&mut path);
                    tidier.waiting.push(Item::Clip(path));
                }
                path.clear();
                clips = false;
            }
            operator => {
                tidier.flush();
                tidier.draws |= !matches!(operator, b"d0" | b"d1" | b"BX" | b"EX");
                path.extend_from_slice(bytes);
                tidier.write(&path);
                path.clear();
                clips = false;
            }
        }
    }
    tidier.end_text();
    while !tidier.marks.is_empty() {
        tidier.end_mark();
    }
    while !tidier.saves.is_empty() {
        tidier.restore();
    }
    (tidier.out, tidier.draws)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[track_caller]
    fn check(content: &str, expected: &str) {
        let (tidied, _) = tidy(content.as_bytes());
        let tidied = String::from_utf8(tidied).unwrap().replace('\n', " ");
        assert_eq!(tidied.trim(), expected);
    }

    #[test]
    fn what_draws_nothing_is_dropped() {
        check(
            "q 1 0 0 1 5 6 cm BT /F 9 Tf 7 8 Td ET Q q Q 0 0 9 9 re f",
            "0 0 9 9 re f",
        );
        check("q 0 0 3 4 re W n BT 1 0 0 1 7 8 Tm ET Q", "");
        check("/P <</MCID 1>> BDC q EMC Q", "");
        assert!(!tidy(b"q 0 0 3 4 re W n Q").1);
        assert!(tidy(b"q (a) Tj Q").1);
    }

    #[test]
    fn only_what_counts_in_the_end_is_kept() {
        check(
            "1 g 0.5 Tc 0.25 Tc /P cs /A scn 3 w 0 g 0 0 9 9 re f",
            "0.25 Tc 3 w 0 g 0 0 9 9 re f",
        );
        check(
            "/P cs /A scn /B scn 0 0 9 9 re f",
            "/P cs /B scn 0 0 9 9 re f",
        );
        check(
            "1 0 0 1 4 0 cm 1 0 0 1 3 0 cm 2 0 0 2 1 0 cm /I Do",
            "2 0 0 2 8 0 cm /I Do",
        );
        // A clip and a soft mask are where they were made.
        check(
            "2 0 0 2 0 0 cm 0 0 1 1 re W n 2 0 0 2 0 0 cm /I Do",
            "2 0 0 2 0 0 cm 0 0 1 1 re W n 2 0 0 2 0 0 cm /I Do",
        );
        check(
            "2 0 0 2 0 0 cm /G gs 2 0 0 2 0 0 cm /I Do",
            "2 0 0 2 0 0 cm /G gs 2 0 0 2 0 0 cm /I Do",
        );
    }

    #[test]
    fn what_is_drawn_stays_as_it_was() {
        let content = "q 0 0 9 9 re W n /P <</MCID 0>> BDC BT /F 9 Tf 1 0 0 1 7 8 Tm (a) Tj \
0 -9 TD (b) Tj T* (c) Tj ET EMC Q 1 g 0 0 m 9 9 l S";
        check(content, content);
        // The leading set by text that is gone still counts.
        check("BT 0 -9 TD ET BT T* (a) Tj ET", "9 TL BT T* (a) Tj ET");
        // Marked content that crosses what is around it.
        check(
            "q /P BMC BT (a) Tj ET Q q 1 g EMC (b) Tj Q",
            "q /P BMC BT (a) Tj ET Q EMC q 1 g (b) Tj Q",
        );
    }

    #[test]
    fn numbers_keep_their_digits() {
        assert_eq!(precise(0.000_012_345), "0.0000123450".trim_end_matches('0'));
        assert_eq!(precise(131.15), "131.15");
        assert_eq!(precise(-0.0), "0");
        assert_eq!(precise(1200.0), "1200");
        assert_eq!(precise(123_456_789_012.0), "123456789012");
    }
}
