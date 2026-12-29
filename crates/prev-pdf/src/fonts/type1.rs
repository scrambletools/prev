//! Takes letters out of Type 1 fonts, which keep them by name in an
//! encrypted program.

use std::collections::{HashMap, HashSet};

use super::names;

const PROGRAM: u16 = 55665;
const OUTLINE: u16 = 4330;

fn decrypt(data: &[u8], mut key: u16) -> Vec<u8> {
    let step = |byte: &u8| {
        let plain = byte ^ (key >> 8) as u8;
        key = u16::from(*byte)
            .wrapping_add(key)
            .wrapping_mul(52845)
            .wrapping_add(22719);
        plain
    };
    data.iter().map(step).collect()
}

fn encrypt(data: &[u8], mut key: u16) -> Vec<u8> {
    let step = |byte: &u8| {
        let cipher = byte ^ (key >> 8) as u8;
        key = u16::from(cipher)
            .wrapping_add(key)
            .wrapping_mul(52845)
            .wrapping_add(22719);
        cipher
    };
    data.iter().map(step).collect()
}

fn find(data: &[u8], what: &[u8]) -> Option<usize> {
    data.windows(what.len()).position(|at| at == what)
}

fn word(data: &[u8], at: &mut usize) -> Option<std::ops::Range<usize>> {
    while data.get(*at)?.is_ascii_whitespace() {
        *at += 1;
    }
    let start = *at;
    *at += 1;
    while data
        .get(*at)
        .is_some_and(|byte| !byte.is_ascii_whitespace() && !b"/{}[]()".contains(byte))
    {
        *at += 1;
    }
    Some(start..*at)
}

fn number(data: &[u8]) -> Option<usize> {
    std::str::from_utf8(data).ok()?.parse().ok()
}

pub(super) struct Font {
    /// What is not encrypted, before and after the program.
    clear: Vec<u8>,
    rest: Vec<u8>,
    program: Vec<u8>,
    /// Where the number of outlines is in the program, and each of them
    /// with its name.
    count: std::ops::Range<usize>,
    outlines: Vec<Outline>,
}

struct Outline {
    name: Vec<u8>,
    range: std::ops::Range<usize>,
    /// The letters it is put together from.
    parts: Vec<Vec<u8>>,
}

pub(super) struct Trimmed {
    pub data: Vec<u8>,
    /// How long the parts are: clear, encrypted and the rest.
    pub lengths: [usize; 3],
}

impl Font {
    pub fn of(data: &[u8], encrypted: Option<usize>) -> Option<Self> {
        let mut from = find(data, b"eexec")? + 5;
        while matches!(data.get(from)?, b' ' | b'\t' | b'\r' | b'\n') {
            from += 1;
        }
        let to = encrypted.map_or(data.len(), |length| (from + length).min(data.len()));
        let mut cipher = data[from..to].to_vec();
        if cipher.iter().take(4).all(u8::is_ascii_hexdigit) {
            let digit = |byte: &u8| (*byte as char).to_digit(16).map(|digit| digit as u8);
            let digits: Vec<u8> = cipher.iter().filter_map(digit).collect();
            let (pairs, _) = digits.as_chunks::<2>();
            cipher = pairs.iter().map(|[high, low]| high << 4 | low).collect();
        }
        let program = decrypt(&cipher, PROGRAM);
        let salt = find(&program, b"/lenIV").and_then(|at| {
            let mut at = at + 6;
            number(&program[word(&program, &mut at)?])
        });

        let mut at = find(&program, b"/CharStrings")? + 12;
        let count = word(&program, &mut at)?;
        number(&program[count.clone()])?;
        at += find(&program[at..], b"begin")? + 5;
        let mut outlines = Vec::new();
        loop {
            let start = at;
            let name = word(&program, &mut at)?;
            if program[name.start] != b'/' {
                // `end`
                break;
            }
            let length = number(&program[word(&program, &mut at)?])?;
            word(&program, &mut at)?;
            let from = at + 1;
            at = from.checked_add(length)?;
            let parts = parts(program.get(from..at)?, salt.unwrap_or(4));
            // Up to the next name: `ND`, or `noaccess def`.
            while !matches!(program.get(at)?, b'/') {
                let before = at;
                if &program[word(&program, &mut at)?] == b"end" {
                    at = before;
                    break;
                }
                while program.get(at)?.is_ascii_whitespace() {
                    at += 1;
                }
            }
            outlines.push(Outline {
                name: program[name.start + 1..name.end].to_vec(),
                range: start..at,
                parts,
            });
        }
        Some(Self {
            clear: data[..from].to_vec(),
            rest: data[to..].to_vec(),
            program,
            count,
            outlines,
        })
    }

    /// The entries of the font's own encoding, `dup 65 /A put`.
    fn codes(&self) -> Vec<(std::ops::Range<usize>, u8, Vec<u8>)> {
        let mut codes = Vec::new();
        let mut at = find(&self.clear, b"/Encoding").unwrap_or(self.clear.len());
        while let Some(first) = word(&self.clear, &mut at) {
            let text = |range: std::ops::Range<usize>| &self.clear[range];
            match text(first.clone()) {
                b"def" => break,
                b"dup" => {}
                _ => continue,
            }
            let after = at;
            let mut read = || {
                let code = number(text(word(&self.clear, &mut at)?))?;
                let name = text(word(&self.clear, &mut at)?).strip_prefix(b"/")?;
                (text(word(&self.clear, &mut at)?) == b"put").then_some(())?;
                Some((first.start..at, u8::try_from(code).ok()?, name.to_vec()))
            };
            match read() {
                Some(code) => codes.push(code),
                None => at = after,
            }
        }
        codes
    }

    /// The name of each code when nothing else says.
    pub fn encoding(&self) -> HashMap<u8, Vec<u8>> {
        let own = self.codes();
        if !own.is_empty() {
            return own
                .into_iter()
                .map(|(_, code, name)| (code, name))
                .collect();
        }
        let named = |code| Some((code, names::standard(code)?.as_bytes().to_vec()));
        (0..=255).filter_map(named).collect()
    }

    /// The font with only the letters in `kept`. Routines that several
    /// outlines share stay.
    pub fn trimmed(&self, kept: &HashSet<Vec<u8>>) -> Trimmed {
        let mut kept = kept.clone();
        kept.insert(b".notdef".to_vec());
        let whole = kept.clone();
        for outline in &self.outlines {
            if whole.contains(&outline.name) {
                kept.extend(outline.parts.iter().cloned());
            }
        }
        let mut clear = Vec::new();
        let mut at = 0;
        for (range, _, name) in self.codes() {
            clear.extend_from_slice(&self.clear[at..range.start]);
            if kept.contains(&name) {
                clear.extend_from_slice(&self.clear[range.clone()]);
            }
            at = range.end;
        }
        clear.extend_from_slice(&self.clear[at..]);

        let left = || {
            let outlines = self.outlines.iter();
            outlines.filter(|outline| kept.contains(&outline.name))
        };
        let mut program = self.program[..self.count.start].to_vec();
        program.extend(left().count().to_string().bytes());
        let first = self
            .outlines
            .first()
            .map_or(self.count.end, |first| first.range.start);
        let last = self.outlines.last().map_or(first, |last| last.range.end);
        program.extend_from_slice(&self.program[self.count.end..first]);
        for outline in left() {
            program.extend_from_slice(&self.program[outline.range.clone()]);
        }
        program.extend_from_slice(&self.program[last..]);
        let program = encrypt(&program, PROGRAM);
        Trimmed {
            lengths: [clear.len(), program.len(), self.rest.len()],
            data: [clear, program, self.rest.clone()].concat(),
        }
    }
}

/// The letters an accented one is put together from.
fn parts(outline: &[u8], salt: usize) -> Vec<Vec<u8>> {
    let plain = decrypt(outline, OUTLINE);
    let Some(plain) = plain.get(salt..) else {
        return Vec::new();
    };
    let mut numbers = Vec::new();
    let mut at = 0;
    while let Some(first) = plain.get(at) {
        let next = |offset: usize| i32::from(plain.get(at + offset).copied().unwrap_or(0));
        let (value, length) = match first {
            12 if next(1) == 6 => {
                let codes = numbers.iter().rev().take(2);
                let name = |code: &i32| names::standard(u8::try_from(*code).ok()?);
                return codes
                    .filter_map(name)
                    .map(|name| name.as_bytes().to_vec())
                    .collect();
            }
            12 => (None, 2),
            0..32 => (None, 1),
            32..=246 => (Some(i32::from(*first) - 139), 1),
            247..=250 => (Some((i32::from(*first) - 247) * 256 + next(1) + 108), 2),
            251..=254 => (Some(-(i32::from(*first) - 251) * 256 - next(1) - 108), 2),
            255 => (
                Some(next(1) << 24 | next(2) << 16 | next(3) << 8 | next(4)),
                5,
            ),
        };
        match value {
            Some(value) => numbers.push(value),
            None => numbers.clear(),
        }
        at += length;
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_are_taken_out_by_name() {
        // `0 0 0 65 193 seac`: an A with a grave accent.
        let accented = [139, 139, 139, 204, 247, 85, 12, 6];
        let outline = |name: &str, code: &[u8]| {
            let code = encrypt(&[&[0; 4][..], code].concat(), OUTLINE);
            let head = format!("/{name} {} RD ", code.len());
            [head.as_bytes(), &code, b" ND\n"].concat()
        };
        let program = [
            b"....dup /Private\n/CharStrings 5 dict dup begin\n".to_vec(),
            outline(".notdef", &[14]),
            outline("A", &[14]),
            outline("Q", &[14]),
            outline("grave", &[14]),
            outline("Agrave", &accented),
            b"end\nend\nmark currentfile closefile\n".to_vec(),
        ]
        .concat();
        let clear = b"%!\n/Encoding 256 array\n0 1 255 {1 index exch /.notdef put} for\n\
dup 81 /Q put\ndup 192 /Agrave put\nreadonly def\ncurrentfile eexec\n";
        let cipher = encrypt(&program, PROGRAM);
        let data = [&clear[..], &cipher, b"0000\ncleartomark"].concat();
        let font = Font::of(&data, Some(cipher.len())).unwrap();
        assert_eq!(font.encoding()[&81], b"Q");
        let trimmed = font.trimmed(&HashSet::from([b"Agrave".to_vec()]));
        assert_eq!(trimmed.lengths.iter().sum::<usize>(), trimmed.data.len());
        let small = Font::of(&trimmed.data, Some(trimmed.lengths[1])).unwrap();
        let names: Vec<&[u8]> = small
            .outlines
            .iter()
            .map(|outline| &outline.name[..])
            .collect();
        assert_eq!(names, [&b".notdef"[..], b"A", b"grave", b"Agrave"]);
        assert_eq!(&small.program[small.count.clone()], b"4");
        assert!(
            small
                .program
                .ends_with(b"end\nend\nmark currentfile closefile\n")
        );
        assert_eq!(small.encoding(), HashMap::from([(192, b"Agrave".to_vec())]));
        assert!(small.rest.ends_with(b"cleartomark"));
    }
}
