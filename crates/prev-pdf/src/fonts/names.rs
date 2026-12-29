//! The names simple fonts know their letters by.

use skrifa::raw::tables::post::DEFAULT_GLYPH_NAMES;
use skrifa::raw::tables::postscript::{STANDARD_STRINGS, StringId};

/// Windows' letters from 0x80.
const WINDOWS: &str = "Euro bullet quotesinglbase florin quotedblbase ellipsis dagger daggerdbl \
circumflex perthousand Scaron guilsinglleft OE bullet Zcaron bullet bullet quoteleft quoteright \
quotedblleft quotedblright bullet endash emdash tilde trademark scaron guilsinglright oe bullet \
zcaron Ydieresis space exclamdown cent sterling currency yen brokenbar section dieresis copyright \
ordfeminine guillemotleft logicalnot hyphen registered macron degree plusminus twosuperior \
threesuperior acute mu paragraph periodcentered cedilla onesuperior ordmasculine guillemotright \
onequarter onehalf threequarters questiondown Agrave Aacute Acircumflex Atilde Adieresis Aring AE \
Ccedilla Egrave Eacute Ecircumflex Edieresis Igrave Iacute Icircumflex Idieresis Eth Ntilde Ograve \
Oacute Ocircumflex Otilde Odieresis multiply Oslash Ugrave Uacute Ucircumflex Udieresis Yacute \
Thorn germandbls agrave aacute acircumflex atilde adieresis aring ae ccedilla egrave eacute \
ecircumflex edieresis igrave iacute icircumflex idieresis eth ntilde ograve oacute ocircumflex \
otilde odieresis divide oslash ugrave uacute ucircumflex udieresis yacute thorn ydieresis";

/// The characters of those from 0x80 to 0x9f; from there on they are
/// Unicode's own.
const WINDOWS_CHARACTERS: [u16; 32] = [
    0x20ac, 0x2022, 0x201a, 0x0192, 0x201e, 0x2026, 0x2020, 0x2021, 0x02c6, 0x2030, 0x0160, 0x2039,
    0x0152, 0x2022, 0x017d, 0x2022, 0x2022, 0x2018, 0x2019, 0x201c, 0x201d, 0x2022, 0x2013, 0x2014,
    0x02dc, 0x2122, 0x0161, 0x203a, 0x0153, 0x2022, 0x017e, 0x0178,
];

/// Adobe's standard letters from 0xa1, as numbers of standard strings.
const STANDARD: [u8; 95] = [
    96, 97, 98, 99, 100, 101, 102, 103, 104, 105, 106, 107, 108, 109, 110, 0, 111, 112, 113, 114,
    0, 115, 116, 117, 118, 119, 120, 121, 122, 0, 123, 0, 124, 125, 126, 127, 128, 129, 130, 131,
    0, 132, 133, 0, 134, 135, 136, 137, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 138, 0,
    139, 0, 0, 0, 0, 140, 141, 142, 143, 0, 0, 0, 0, 0, 144, 0, 0, 0, 145, 0, 0, 146, 147, 148,
    149, 0, 0, 0, 0,
];

pub(super) fn standard(code: u8) -> Option<&'static str> {
    let string = match code {
        0x20..=0x7e => code - 0x1f,
        0xa1.. => STANDARD[usize::from(code) - 0xa1],
        _ => 0,
    };
    (string > 0).then(|| STANDARD_STRINGS[usize::from(string)])
}

pub(super) fn windows(code: u8) -> Option<&'static str> {
    match code {
        0x27 => Some("quotesingle"),
        0x60 => Some("grave"),
        0x80.. => WINDOWS.split(' ').nth(usize::from(code) - 0x80),
        _ => standard(code),
    }
}

pub(super) fn macintosh(code: u8) -> Option<&'static str> {
    // The standard order of a TrueType font's names is that of its codes.
    match code {
        0x20..=0x7e => Some(DEFAULT_GLYPH_NAMES[usize::from(code) - 0x20 + 3]),
        0xca => Some("space"),
        0x80.. => Some(DEFAULT_GLYPH_NAMES[usize::from(code) - 0x80 + 98]),
        _ => None,
    }
}

/// The name of a string of a compact font.
pub(super) fn string(id: u16) -> Option<&'static str> {
    let name = StringId::new(id).standard_string().ok()?;
    std::str::from_utf8(name.bytes()).ok()
}

/// The character a letter's name says, for the names that are common.
pub(super) fn character(name: &str) -> Option<u32> {
    let mut letters = name.chars();
    if let (Some(letter @ ('A'..='Z' | 'a'..='z')), None) = (letters.next(), letters.next()) {
        return Some(letter.into());
    }
    let digits = name.strip_prefix("uni").or(name.strip_prefix('u'));
    if let Some(digits) = digits.filter(|digits| (4..=6).contains(&digits.len()))
        && let Ok(character) = u32::from_str_radix(digits, 16)
    {
        return Some(character);
    }
    let code = (0x20..=0xff).find(|code| windows(*code) == Some(name))?;
    Some(windows_character(code))
}

pub(super) fn windows_character(code: u8) -> u32 {
    match code {
        0x80..=0x9f => WINDOWS_CHARACTERS[usize::from(code) - 0x80].into(),
        _ => code.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_have_their_names() {
        assert_eq!(WINDOWS.split(' ').count(), 128);
        assert_eq!(windows(0xff), Some("ydieresis"));
        assert_eq!(windows(0x92), Some("quoteright"));
        assert_eq!(windows(b'A'), Some("A"));
        assert_eq!(standard(0x27), Some("quoteright"));
        assert_eq!(standard(0xae), Some("fi"));
        assert_eq!(standard(0xfb), Some("germandbls"));
        assert_eq!(standard(0x80), None);
        assert_eq!(macintosh(0x80), Some("Adieresis"));
        assert_eq!(macintosh(0xff), Some("caron"));
        assert_eq!(macintosh(b'~'), Some("asciitilde"));
        assert_eq!(character("uni017D"), Some(0x17d));
        assert_eq!(character("Zcaron"), Some(0x17d));
        assert_eq!(character("comma"), Some(0x2c));
        assert_eq!(string(1), Some("space"));
    }
}
