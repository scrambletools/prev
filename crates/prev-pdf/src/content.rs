//! Reads the operators of a PDF content stream, with where each part is,
//! so that small changes leave the rest as it was.

use std::ops::Range;

/// An operand. Only what redaction looks at is kept.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Operand {
    Number(f64),
    Name(Vec<u8>),
    Text(Vec<u8>),
    Array(Vec<Operand>),
    Dict(Vec<Entry>),
    /// `true`, `false`, `null` and anything malformed.
    Other,
}

/// An entry of an inline dictionary.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Entry {
    pub key: Vec<u8>,
    pub value: Operand,
    /// Key and value in the stream.
    pub range: Range<usize>,
}

/// An operator with its operands.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Operation {
    pub operator: Vec<u8>,
    pub operands: Vec<Operand>,
    /// Where each operand is.
    pub ranges: Vec<Range<usize>>,
    /// All of it, with its operands.
    pub range: Range<usize>,
}

impl Operation {
    /// The operands when all are numbers and there are `N`.
    pub fn numbers<const N: usize>(&self) -> Option<[f64; N]> {
        let mut numbers = [0.0; N];
        if self.operands.len() < N {
            return None;
        }
        let last = &self.operands[self.operands.len() - N..];
        for (number, operand) in numbers.iter_mut().zip(last) {
            let Operand::Number(value) = operand else {
                return None;
            };
            *number = *value;
        }
        Some(numbers)
    }

    /// The last operand when it is a name.
    pub fn name(&self) -> Option<&[u8]> {
        match self.operands.last() {
            Some(Operand::Name(name)) => Some(name),
            _ => None,
        }
    }

    /// The bytes a text operator shows; `None` for other operators.
    pub fn shown(&self) -> Option<Vec<u8>> {
        match self.operator.as_slice() {
            b"Tj" | b"'" | b"\"" | b"TJ" => {}
            _ => return None,
        }
        Some(match self.operands.last() {
            Some(Operand::Text(text)) => text.clone(),
            Some(Operand::Array(items)) => items
                .iter()
                .filter_map(|item| match item {
                    Operand::Text(text) => Some(text.as_slice()),
                    _ => None,
                })
                .collect::<Vec<_>>()
                .concat(),
            _ => Vec::new(),
        })
    }
}

/// The operations of a content stream, in order.
pub(crate) struct Operations<'a> {
    data: &'a [u8],
    at: usize,
}

/// Arrays and dictionaries nested deeper than this are malformed.
const DEPTH: usize = 32;

fn is_space(byte: u8) -> bool {
    matches!(byte, 0 | 9 | 10 | 12 | 13 | 32)
}

fn is_delimiter(byte: u8) -> bool {
    matches!(
        byte,
        b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%'
    )
}

fn hex(byte: u8) -> Option<u8> {
    (byte as char).to_digit(16).map(|digit| digit as u8)
}

impl<'a> Operations<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, at: 0 }
    }

    fn peek(&self) -> Option<u8> {
        self.data.get(self.at).copied()
    }

    fn skip_space(&mut self) {
        while let Some(byte) = self.peek() {
            if byte == b'%' {
                while self
                    .peek()
                    .is_some_and(|byte| byte != b'\n' && byte != b'\r')
                {
                    self.at += 1;
                }
            } else if is_space(byte) {
                self.at += 1;
            } else {
                break;
            }
        }
    }

    fn name(&mut self) -> Vec<u8> {
        self.at += 1;
        let mut name = Vec::new();
        while let Some(byte) = self.peek() {
            if is_space(byte) || is_delimiter(byte) {
                break;
            }
            let escaped = (byte == b'#')
                .then(|| {
                    let high = hex(*self.data.get(self.at + 1)?)?;
                    let low = hex(*self.data.get(self.at + 2)?)?;
                    Some(high << 4 | low)
                })
                .flatten();
            name.push(escaped.unwrap_or(byte));
            self.at += if escaped.is_some() { 3 } else { 1 };
        }
        name
    }

    fn literal_text(&mut self) -> Vec<u8> {
        self.at += 1;
        let mut text = Vec::new();
        let mut depth = 1;
        while let Some(byte) = self.peek() {
            self.at += 1;
            match byte {
                b'(' => depth += 1,
                b')' => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                b'\\' => {
                    let Some(escaped) = self.peek() else { break };
                    self.at += 1;
                    match escaped {
                        b'n' => text.push(b'\n'),
                        b'r' => text.push(b'\r'),
                        b't' => text.push(b'\t'),
                        b'b' => text.push(8),
                        b'f' => text.push(12),
                        b'\r' => {
                            if self.peek() == Some(b'\n') {
                                self.at += 1;
                            }
                        }
                        b'\n' => {}
                        b'0'..=b'7' => {
                            let mut code = u32::from(escaped - b'0');
                            for _ in 0..2 {
                                let Some(digit @ b'0'..=b'7') = self.peek() else {
                                    break;
                                };
                                code = code * 8 + u32::from(digit - b'0');
                                self.at += 1;
                            }
                            text.push(code as u8);
                        }
                        other => text.push(other),
                    }
                    continue;
                }
                b'\r' => {
                    // A line end in a string is always a line feed.
                    if self.peek() == Some(b'\n') {
                        self.at += 1;
                    }
                    text.push(b'\n');
                    continue;
                }
                _ => {}
            }
            text.push(byte);
        }
        text
    }

    fn hex_text(&mut self) -> Vec<u8> {
        self.at += 1;
        let mut digits = Vec::new();
        while let Some(byte) = self.peek() {
            self.at += 1;
            if byte == b'>' {
                break;
            }
            digits.extend(hex(byte));
        }
        digits
            .chunks(2)
            .map(|pair| pair[0] << 4 | pair.get(1).copied().unwrap_or(0))
            .collect()
    }

    /// Reads one operand, or an operator's word as `Err`. `None` at the end.
    fn token(&mut self, depth: usize) -> Option<Result<Operand, Vec<u8>>> {
        self.skip_space();
        let byte = self.peek()?;
        Some(Ok(match byte {
            b'/' => Operand::Name(self.name()),
            b'(' => Operand::Text(self.literal_text()),
            b'<' if self.data.get(self.at + 1) == Some(&b'<') => {
                self.at += 2;
                self.dict(depth)
            }
            b'<' => Operand::Text(self.hex_text()),
            b'[' => {
                self.at += 1;
                let mut items = Vec::new();
                loop {
                    self.skip_space();
                    match self.peek() {
                        None => break,
                        Some(b']') => {
                            self.at += 1;
                            break;
                        }
                        Some(_) if depth >= DEPTH => self.at += 1,
                        Some(_) => match self.token(depth + 1) {
                            Some(Ok(item)) => items.push(item),
                            Some(Err(_)) => {}
                            None => break,
                        },
                    }
                }
                Operand::Array(items)
            }
            b')' | b'>' | b']' | b'{' | b'}' => {
                self.at += 1;
                Operand::Other
            }
            _ => {
                let start = self.at;
                while self
                    .peek()
                    .is_some_and(|byte| !is_space(byte) && !is_delimiter(byte))
                {
                    self.at += 1;
                }
                let word = &self.data[start..self.at];
                if matches!(byte, b'0'..=b'9' | b'+' | b'-' | b'.') {
                    Operand::Number(number(word))
                } else if matches!(word, b"true" | b"false" | b"null") {
                    Operand::Other
                } else {
                    return Some(Err(word.to_vec()));
                }
            }
        }))
    }

    /// The entries of a dictionary up to `>>`, past its `<<`.
    fn dict(&mut self, depth: usize) -> Operand {
        let mut entries = Vec::new();
        loop {
            self.skip_space();
            match self.peek() {
                None => break,
                Some(b'>') => {
                    self.at += 1;
                    if self.peek() == Some(b'>') {
                        self.at += 1;
                    }
                    break;
                }
                Some(b'/') if depth < DEPTH => {
                    let start = self.at;
                    let key = self.name();
                    self.skip_space();
                    let value = match self.peek() {
                        None | Some(b'>') => Operand::Other,
                        Some(_) => match self.token(depth + 1) {
                            Some(Ok(value)) => value,
                            _ => Operand::Other,
                        },
                    };
                    entries.push(Entry {
                        key,
                        value,
                        range: start..self.at,
                    });
                }
                Some(_) => self.at += 1,
            }
        }
        Operand::Dict(entries)
    }

    /// Moves past an inline image's data and its `EI`, from after `ID`.
    fn skip_image(&mut self) {
        let mut at = self.at + 1;
        while at < self.data.len() {
            let ends = self.data[at..].starts_with(b"EI")
                && is_space(self.data[at - 1])
                && self.data.get(at + 2).is_none_or(|byte| is_space(*byte))
                // Image data can hold these letters; what follows the
                // image is text.
                && self.data[at + 2..]
                    .iter()
                    .take(16)
                    .all(|byte| is_space(*byte) && *byte != 0 || (32..127).contains(byte));
            if ends {
                self.at = at + 2;
                return;
            }
            at += 1;
        }
        self.at = self.data.len();
    }
}

fn number(word: &[u8]) -> f64 {
    let text = std::str::from_utf8(word).unwrap_or_default();
    text.parse().unwrap_or_else(|_| {
        // Such as "--5" or "1.2.3" or "12-3": as much as makes sense.
        let sign = if text.starts_with('-') { -1.0 } else { 1.0 };
        let digits = text.trim_start_matches(['-', '+']);
        let mut end = 0;
        let mut point = false;
        for byte in digits.bytes() {
            match byte {
                b'0'..=b'9' => {}
                b'.' if !point => point = true,
                _ => break,
            }
            end += 1;
        }
        sign * digits[..end].parse::<f64>().unwrap_or(0.0)
    })
}

impl Iterator for Operations<'_> {
    type Item = Operation;

    fn next(&mut self) -> Option<Operation> {
        let mut operands = Vec::new();
        let mut ranges = Vec::new();
        self.skip_space();
        let begin = self.at;
        loop {
            self.skip_space();
            let start = self.at;
            match self.token(0)? {
                Ok(operand) => {
                    operands.push(operand);
                    ranges.push(start..self.at);
                }
                // An inline image counts as one operation, `BI`.
                Err(word) if word == b"BI" => {}
                Err(word) => {
                    let operator = if word == b"ID" {
                        self.skip_image();
                        b"BI".to_vec()
                    } else {
                        word
                    };
                    return Some(Operation {
                        operator,
                        operands,
                        ranges,
                        range: begin..self.at,
                    });
                }
            }
        }
    }
}

/// Changes to a stream: ranges, in order, and what takes their place.
#[derive(Debug, Default)]
pub(crate) struct Edits(Vec<(Range<usize>, Vec<u8>)>);

impl Edits {
    pub fn replace(&mut self, range: Range<usize>, with: Vec<u8>) {
        self.0.push((range, with));
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn apply(mut self, data: &[u8]) -> Vec<u8> {
        self.0.sort_by_key(|(range, _)| range.start);
        let mut out = Vec::with_capacity(data.len());
        let mut at = 0;
        for (range, with) in self.0 {
            if range.start < at {
                continue;
            }
            out.extend_from_slice(&data[at..range.start]);
            out.extend_from_slice(&with);
            at = range.end;
        }
        out.extend_from_slice(&data[at..]);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn operators(data: &[u8]) -> Vec<String> {
        Operations::new(data)
            .map(|operation| String::from_utf8(operation.operator).unwrap())
            .collect()
    }

    #[test]
    fn reads_strings_names_and_numbers() {
        let data =
            b"/F#31 -1.5 Tf % a (comment\n[(a\\(b\\051\\n) -20 <4142 4>] TJ (x(y)z)' .5 --3 Td";
        let read: Vec<Operation> = Operations::new(data).collect();
        assert_eq!(read[0].operands[0], Operand::Name(b"F1".to_vec()));
        assert_eq!(read[0].operands[1], Operand::Number(-1.5));
        assert_eq!(read[1].shown().unwrap(), b"a(b)\nAB@");
        assert_eq!(read[2].shown().unwrap(), b"x(y)z");
        assert_eq!(read[3].numbers::<2>(), Some([0.5, -3.0]));
        assert_eq!(read[3].shown(), None);
    }

    #[test]
    fn inline_images_are_one_operation() {
        let data = b"q BI /W 2 /H 2 /BPC 8 /CS /G ID a EI\xff\x00( EI Q\nBT ET";
        assert_eq!(operators(data), ["q", "BI", "Q", "BT", "ET"]);
    }

    #[test]
    fn edits_leave_the_rest_alone() {
        let data = b"/Span <</ActualText (a>>b) /MCID 3>> BDC EMC";
        let read = Operations::new(data).next().unwrap();
        let Operand::Dict(entries) = &read.operands[1] else {
            panic!("not a dictionary");
        };
        assert_eq!(entries[1].value, Operand::Number(3.0));
        let mut edits = Edits::default();
        edits.replace(entries[0].range.clone(), Vec::new());
        assert_eq!(edits.apply(data), b"/Span << /MCID 3>> BDC EMC");
    }

    #[test]
    fn broken_streams_end() {
        for data in [
            &b"<< /A"[..],
            b"[ (",
            b">> ] ) }",
            b"BI /W 1 ID",
            b"/",
            b"<<<<<<",
            &[b'['; 5000],
        ] {
            assert!(Operations::new(data).count() <= 1);
        }
    }
}
