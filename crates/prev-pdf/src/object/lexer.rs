//! Reads PDF syntax into values.

use std::cell::RefCell;
use std::rc::Rc;

use super::{Dict, Value};

/// Arrays and dictionaries nested deeper than this are malformed.
const DEPTH: usize = 100;

pub(super) fn is_space(byte: u8) -> bool {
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

/// Undoes the encryption of a string.
pub(super) type Decrypt<'a> = &'a dyn Fn(Vec<u8>) -> Vec<u8>;

pub(super) struct Lexer<'a> {
    pub data: &'a [u8],
    pub at: usize,
    pub decrypt: Option<Decrypt<'a>>,
}

impl<'a> Lexer<'a> {
    pub fn new(data: &'a [u8], at: usize) -> Self {
        Self {
            data,
            at,
            decrypt: None,
        }
    }

    pub fn peek(&self) -> Option<u8> {
        self.data.get(self.at).copied()
    }

    pub fn skip_space(&mut self) {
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

    /// Moves past `word` if it is next.
    pub fn accept(&mut self, word: &[u8]) -> bool {
        self.skip_space();
        let found = self
            .data
            .get(self.at..)
            .is_some_and(|rest| rest.starts_with(word));
        if found {
            self.at += word.len();
        }
        found
    }

    /// A whole number without a sign, if one is next.
    pub fn unsigned(&mut self) -> Option<u64> {
        self.skip_space();
        let start = self.at;
        while self.peek().is_some_and(|byte| byte.is_ascii_digit()) {
            self.at += 1;
        }
        let digits = std::str::from_utf8(&self.data[start..self.at]).ok()?;
        let number = digits.parse().ok();
        if number.is_none() {
            self.at = start;
        }
        number
    }

    fn name(&mut self) -> Rc<[u8]> {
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
        name.into()
    }

    fn literal(&mut self) -> Vec<u8> {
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

    fn text(&self, bytes: Vec<u8>) -> Value {
        Value::Text(match self.decrypt {
            Some(decrypt) => decrypt(bytes).into(),
            None => bytes.into(),
        })
    }

    /// The value next, or `None` at the end or at a word that is no value.
    pub fn value(&mut self) -> Option<Value> {
        self.nested(0)
    }

    fn nested(&mut self, depth: usize) -> Option<Value> {
        self.skip_space();
        let byte = self.peek()?;
        match byte {
            b'/' => Some(Value::Name(self.name())),
            b'(' => {
                let text = self.literal();
                Some(self.text(text))
            }
            b'<' if self.data.get(self.at + 1) == Some(&b'<') => {
                self.at += 2;
                Some(Value::Dict(Rc::new(RefCell::new(self.dict(depth)))))
            }
            b'<' => {
                let text = self.hex_text();
                Some(self.text(text))
            }
            b'[' => {
                self.at += 1;
                Some(Value::Array(Rc::new(RefCell::new(self.array(depth)))))
            }
            b'0'..=b'9' | b'+' | b'-' | b'.' => Some(self.number()),
            _ => {
                let start = self.at;
                match self.word() {
                    b"true" => Some(Value::Bool(true)),
                    b"false" => Some(Value::Bool(false)),
                    b"null" => Some(Value::Null),
                    _ => {
                        self.at = start;
                        None
                    }
                }
            }
        }
    }

    pub fn word(&mut self) -> &'a [u8] {
        self.skip_space();
        let start = self.at;
        while self
            .peek()
            .is_some_and(|byte| !is_space(byte) && !is_delimiter(byte))
        {
            self.at += 1;
        }
        &self.data[start..self.at]
    }

    /// A number, or the reference it starts.
    fn number(&mut self) -> Value {
        let word = self.word();
        if word.iter().all(u8::is_ascii_digit) {
            let after = self.at;
            if let Some(object) = std::str::from_utf8(word)
                .ok()
                .and_then(|word| word.parse::<i32>().ok())
                && self.peek().is_some_and(is_space)
                && self.unsigned().is_some()
                && self.accept(b"R")
                && self
                    .peek()
                    .is_none_or(|byte| is_space(byte) || is_delimiter(byte))
            {
                return Value::Ref(object);
            }
            self.at = after;
        }
        number(word)
    }

    fn array(&mut self, depth: usize) -> Vec<Value> {
        let mut items = Vec::new();
        loop {
            self.skip_space();
            match self.peek() {
                None => break,
                Some(b']') => {
                    self.at += 1;
                    break;
                }
                // The end of what holds an array left open.
                Some(b'>') if self.data.get(self.at + 1) == Some(&b'>') => break,
                Some(_) if depth >= DEPTH => self.at += 1,
                Some(_) => match self.nested(depth + 1) {
                    Some(value) => items.push(value),
                    None => {
                        let start = self.at;
                        let word = self.word();
                        if matches!(word, b"endobj" | b"stream" | b"obj") {
                            self.at = start;
                            break;
                        }
                        if word.is_empty() {
                            self.at += 1;
                        }
                    }
                },
            }
        }
        items
    }

    fn dict(&mut self, depth: usize) -> Dict {
        let mut entries: Dict = Vec::new();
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
                    let key = self.name();
                    self.skip_space();
                    if self.peek() == Some(b'>') && self.data.get(self.at + 1) == Some(&b'>') {
                        continue;
                    }
                    let Some(value) = self.nested(depth + 1) else {
                        continue;
                    };
                    // The last of two entries with one name counts.
                    match entries.iter_mut().find(|(known, _)| *known == key) {
                        Some((_, old)) => *old = value,
                        None => entries.push((key, value)),
                    }
                }
                Some(_) => {
                    let start = self.at;
                    let word = self.word();
                    if matches!(word, b"endobj" | b"stream") {
                        self.at = start;
                        break;
                    }
                    if word.is_empty() {
                        self.at += 1;
                    }
                }
            }
        }
        entries
    }
}

/// A number as well as it can be read, such as "--5", "1.2.3" or "12-3".
fn number(word: &[u8]) -> Value {
    let text = std::str::from_utf8(word).unwrap_or_default();
    if let Ok(whole) = text.parse::<i64>() {
        return Value::Int(whole);
    }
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
    Value::Real(sign * digits[..end].parse::<f64>().unwrap_or(0.0))
}
