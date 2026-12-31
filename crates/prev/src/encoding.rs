//! Reads text files in the encodings Windows left behind, and writes each back in its own.

use std::io;
use std::path::Path;

const UTF8_MARK: &[u8] = b"\xef\xbb\xbf";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Encoding {
    Utf8,
    MarkedUtf8,
    Utf16Le,
    Utf16Be,
    Windows1252,
}

/// The UTF-16 units after a byte order mark, if there is one.
pub fn utf16_units(bytes: &[u8]) -> Option<Vec<u16>> {
    let (rest, unit): (_, fn([u8; 2]) -> u16) = match bytes {
        [0xff, 0xfe, rest @ ..] => (rest, u16::from_le_bytes),
        [0xfe, 0xff, rest @ ..] => (rest, u16::from_be_bytes),
        _ => return None,
    };
    let (pairs, _) = rest.as_chunks::<2>();
    Some(pairs.iter().map(|&pair| unit(pair)).collect())
}

fn decode(bytes: Vec<u8>) -> Option<(String, Encoding)> {
    if let Some(units) = utf16_units(&bytes) {
        let encoding = if bytes[0] == 0xff {
            Encoding::Utf16Le
        } else {
            Encoding::Utf16Be
        };
        let whole = bytes.len().is_multiple_of(2);
        let text = String::from_utf16(&units).ok()?;
        return (whole && !text.contains('\0')).then_some((text, encoding));
    }
    match String::from_utf8(bytes) {
        Ok(text) => Some(match text.strip_prefix('\u{feff}') {
            Some(rest) => (rest.to_owned(), Encoding::MarkedUtf8),
            None => (text, Encoding::Utf8),
        }),
        Err(error) if error.as_bytes().contains(&0) => None,
        Err(error) => {
            let (text, _) = encoding_rs::WINDOWS_1252.decode_without_bom_handling(error.as_bytes());
            Some((text.into_owned(), Encoding::Windows1252))
        }
    }
}

fn encode(text: &str, encoding: Encoding) -> Vec<u8> {
    let marked = std::iter::once(0xfeff).chain(text.encode_utf16());
    match encoding {
        Encoding::Utf8 => text.as_bytes().to_vec(),
        Encoding::MarkedUtf8 => [UTF8_MARK, text.as_bytes()].concat(),
        Encoding::Utf16Le => marked.flat_map(u16::to_le_bytes).collect(),
        Encoding::Utf16Be => marked.flat_map(u16::to_be_bytes).collect(),
        Encoding::Windows1252 => match encoding_rs::WINDOWS_1252.encode(text) {
            (bytes, _, false) => bytes.into_owned(),
            _ => text.as_bytes().to_vec(),
        },
    }
}

pub fn read(path: &Path) -> io::Result<String> {
    decode(std::fs::read(path)?)
        .map(|(text, _)| text)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "the file is not text"))
}

/// `text` as the file at `path` would hold it, in the encoding that file has now.
pub fn for_file(path: &Path, text: &str) -> Vec<u8> {
    let encoding = std::fs::read(path)
        .ok()
        .and_then(decode)
        .map_or(Encoding::Utf8, |(_, encoding)| encoding);
    encode(text, encoding)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_encoding_comes_back_as_it_was() {
        let every_byte: Vec<u8> = (1..=255).collect();
        let files: [(&[u8], Encoding); 6] = [
            ("caf\u{e9}".as_bytes(), Encoding::Utf8),
            (b"\xef\xbb\xbf# Title", Encoding::MarkedUtf8),
            (b"\xff\xfea\0\x3d\xd8\x00\xde", Encoding::Utf16Le),
            (b"\xfe\xff\0a", Encoding::Utf16Be),
            (b"caf\xe9 \x80", Encoding::Windows1252),
            (&every_byte, Encoding::Windows1252),
        ];
        for (bytes, expected) in files {
            let (text, encoding) = decode(bytes.to_vec()).unwrap();
            assert_eq!(encoding, expected);
            assert!(!text.starts_with('\u{feff}'));
            assert_eq!(encode(&text, encoding), bytes);
        }
    }

    #[test]
    fn what_is_not_text_is_refused() {
        assert_eq!(decode(b"\xff\xfea".to_vec()), None);
        assert_eq!(decode(b"\xff\xfe\x00\xd8".to_vec()), None);
        assert_eq!(decode(b"\xe9\0".to_vec()), None);
    }

    #[test]
    fn saving_keeps_the_encoding_the_file_has() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("notes.txt");
        assert_eq!(for_file(&path, "\u{e9}"), "\u{e9}".as_bytes());
        std::fs::write(&path, b"caf\xe9").unwrap();
        assert_eq!(read(&path).unwrap(), "caf\u{e9}");
        assert_eq!(for_file(&path, "th\u{e9}"), b"th\xe9");
        // What the old encoding lacks turns the file into UTF-8.
        assert_eq!(for_file(&path, "\u{5d0}"), "\u{5d0}".as_bytes());
    }
}
