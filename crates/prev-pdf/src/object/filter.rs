//! Undoes the compression of streams, except for that of images.

use std::io::Read;

use super::Object;
use crate::engine::{Error, Result};

/// Data larger than this unpacked is taken for an attack.
const MOST: u64 = 1 << 30;

fn broken(what: &str) -> Error {
    Error::Engine(format!("cannot unpack a stream: {what}"))
}

/// The names in a stream's `/Filter`, with each one's parameters.
pub(super) fn filters(dict: &Object) -> Vec<(Vec<u8>, Option<Object>)> {
    let entry = |long: &str, short: &str| dict.get(long).or_else(|| dict.get(short));
    let parameters = entry("DecodeParms", "DP");
    let Some(filter) = entry("Filter", "F") else {
        return Vec::new();
    };
    if let Some(name) = filter.name() {
        let parameters = parameters.and_then(|parameters| match parameters.is_array() {
            true => parameters.at(0),
            false => Some(parameters),
        });
        return vec![(name, parameters)];
    }
    filter
        .items()
        .iter()
        .enumerate()
        .filter_map(|(index, name)| {
            let own = parameters.as_ref().and_then(|list| list.at(index));
            Some((name.name()?, own))
        })
        .collect()
}

/// A filter's name with its parameters.
pub(super) type Filter = (Vec<u8>, Option<Object>);

/// Unpacks `data` as far as its filters are not an image format's. Returns
/// the name of the image format it then is in, with its parameters.
pub(super) fn unpack(mut data: Vec<u8>, filters: Vec<Filter>) -> Result<(Vec<u8>, Option<Filter>)> {
    for (name, parameters) in filters {
        data = match name.as_slice() {
            b"FlateDecode" | b"Fl" => predicted(inflate(&data)?, parameters.as_ref()),
            b"LZWDecode" | b"LZW" => {
                let early = parameters
                    .as_ref()
                    .and_then(|parameters| parameters.get("EarlyChange")?.int())
                    != Some(0);
                predicted(lzw(&data, early), parameters.as_ref())
            }
            b"ASCIIHexDecode" | b"AHx" => ascii_hex(&data),
            b"ASCII85Decode" | b"A85" => ascii_85(&data),
            b"RunLengthDecode" | b"RL" => run_length(&data),
            b"BrotliDecode" | b"Br" => {
                let mut out = Vec::new();
                let read = brotli_decompressor::Decompressor::new(data.as_slice(), 4096)
                    .take(MOST)
                    .read_to_end(&mut out);
                if read.is_err() && out.is_empty() {
                    return Err(broken("Brotli"));
                }
                predicted(out, parameters.as_ref())
            }
            b"Crypt" => data,
            b"DCTDecode" | b"DCT" | b"JPXDecode" | b"JBIG2Decode" | b"CCITTFaxDecode" | b"CCF" => {
                return Ok((data, Some((name, parameters))));
            }
            other => return Err(broken(&String::from_utf8_lossy(other))),
        };
    }
    Ok((data, None))
}

/// Unpacks as much as is readable: files are often cut short or have a wrong
/// checksum.
fn inflate(data: &[u8]) -> Result<Vec<u8>> {
    let attempt = |reader: &mut dyn Read| {
        let mut out = Vec::new();
        let whole = reader.take(MOST).read_to_end(&mut out).is_ok();
        (out, whole)
    };
    let start = data
        .iter()
        .position(|byte| !matches!(byte, b'\r' | b'\n'))
        .unwrap_or(0);
    let (out, whole) = attempt(&mut flate2::read::ZlibDecoder::new(&data[start..]));
    if whole || !out.is_empty() {
        return Ok(out);
    }
    let bare = data.get(start + 2..).unwrap_or_default();
    let (out, whole) = attempt(&mut flate2::read::DeflateDecoder::new(bare));
    if whole || !out.is_empty() || data.len() <= 8 {
        return Ok(out);
    }
    Err(broken("Flate"))
}

fn lzw(data: &[u8], early: bool) -> Vec<u8> {
    use weezl::{BitOrder, decode::Decoder};
    let mut decoder = match early {
        true => Decoder::with_tiff_size_switch(BitOrder::Msb, 8),
        false => Decoder::new(BitOrder::Msb, 8),
    };
    let mut out = Vec::new();
    // What was read before an error stands.
    let _ = decoder.into_vec(&mut out).decode_all(data);
    out
}

fn ascii_hex(data: &[u8]) -> Vec<u8> {
    let digits: Vec<u8> = data
        .iter()
        .take_while(|byte| **byte != b'>')
        .filter_map(|byte| (*byte as char).to_digit(16).map(|digit| digit as u8))
        .collect();
    digits
        .chunks(2)
        .map(|pair| pair[0] << 4 | pair.get(1).copied().unwrap_or(0))
        .collect()
}

fn ascii_85(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() / 5 * 4);
    let mut group = [0_u32; 5];
    let mut count = 0;
    let data = data.strip_prefix(b"<~").unwrap_or(data);
    for byte in data {
        match byte {
            b'~' => break,
            b'z' if count == 0 => out.extend([0; 4]),
            b'!'..=b'u' => {
                group[count] = u32::from(byte - b'!');
                count += 1;
                if count == 5 {
                    let value = group.iter().fold(0_u32, |value, digit| {
                        value.wrapping_mul(85).wrapping_add(*digit)
                    });
                    out.extend(value.to_be_bytes());
                    count = 0;
                }
            }
            _ => {}
        }
    }
    if count > 1 {
        group[count..].fill(84);
        let value = group.iter().fold(0_u32, |value, digit| {
            value.wrapping_mul(85).wrapping_add(*digit)
        });
        out.extend(&value.to_be_bytes()[..count - 1]);
    }
    out
}

fn run_length(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(length) = data.get(at) {
        at += 1;
        match length {
            0..=127 => {
                let end = (at + usize::from(*length) + 1).min(data.len());
                out.extend(&data[at..end]);
                at = end;
            }
            128 => break,
            129..=255 => {
                let Some(byte) = data.get(at) else { break };
                out.extend(std::iter::repeat_n(*byte, 257 - usize::from(*length)));
                at += 1;
            }
        }
    }
    out
}

/// Undoes the prediction of each byte from those before it.
fn predicted(data: Vec<u8>, parameters: Option<&Object>) -> Vec<u8> {
    let number = |key: &str, other: usize| {
        parameters
            .and_then(|parameters| parameters.get(key)?.int())
            .and_then(|number| usize::try_from(number).ok())
            .filter(|number| *number > 0)
            .unwrap_or(other)
    };
    let predictor = number("Predictor", 1);
    if predictor < 2 {
        return data;
    }
    let (colors, bits, columns) = (
        number("Colors", 1).min(64),
        number("BitsPerComponent", 8).min(16),
        number("Columns", 1).min(1 << 24),
    );
    let pixel = (colors * bits).div_ceil(8);
    let row = (colors * bits * columns).div_ceil(8);
    if predictor == 2 {
        return tiff(data, row, colors, bits);
    }
    let mut out: Vec<u8> = Vec::with_capacity(data.len());
    let mut before = vec![0_u8; row];
    for line in data.chunks(row + 1) {
        let mut now = line[1..].to_vec();
        now.resize(row, 0);
        for index in 0..row {
            let left = if index >= pixel {
                now[index - pixel]
            } else {
                0
            };
            let up = before[index];
            let corner = if index >= pixel {
                before[index - pixel]
            } else {
                0
            };
            let guess = match line[0] {
                1 => left,
                2 => up,
                3 => ((u16::from(left) + u16::from(up)) / 2) as u8,
                4 => paeth(left, up, corner),
                _ => 0,
            };
            now[index] = now[index].wrapping_add(guess);
        }
        out.extend(&now);
        before = now;
    }
    out
}

fn paeth(left: u8, up: u8, corner: u8) -> u8 {
    let guess = i16::from(left) + i16::from(up) - i16::from(corner);
    let far = |from: u8| (guess - i16::from(from)).abs();
    if far(left) <= far(up) && far(left) <= far(corner) {
        left
    } else if far(up) <= far(corner) {
        up
    } else {
        corner
    }
}

fn tiff(mut data: Vec<u8>, row: usize, colors: usize, bits: usize) -> Vec<u8> {
    for line in data.chunks_mut(row) {
        match bits {
            8 => {
                for index in colors..line.len() {
                    line[index] = line[index].wrapping_add(line[index - colors]);
                }
            }
            16 => {
                for index in (colors * 2..line.len().saturating_sub(1)).step_by(2) {
                    let before = u16::from_be_bytes([
                        line[index - colors * 2],
                        line[index - colors * 2 + 1],
                    ]);
                    let now = u16::from_be_bytes([line[index], line[index + 1]]);
                    line[index..index + 2].copy_from_slice(&now.wrapping_add(before).to_be_bytes());
                }
            }
            _ => {
                let mask = (1_u8 << bits) - 1;
                let mut before = vec![0_u8; colors];
                let samples = line.len() * 8 / bits;
                for sample in 0..samples {
                    let shift = 8 - bits - sample * bits % 8;
                    let byte = &mut line[sample * bits / 8];
                    let value =
                        (*byte >> shift & mask).wrapping_add(before[sample % colors]) & mask;
                    *byte = *byte & !(mask << shift) | value << shift;
                    before[sample % colors] = value;
                }
            }
        }
    }
    data
}

pub(crate) fn deflate(data: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    // Writing to memory does not fail.
    let _ = encoder.write_all(data);
    encoder.finish().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unpacks_text_encodings() {
        assert_eq!(ascii_hex(b"48 65 6C6c 6F>"), b"Hello");
        assert_eq!(ascii_85(b"<~87cURDZ~>"), b"Hello");
        assert_eq!(run_length(&[1, b'a', b'b', 254, b'c', 128, 9]), b"abccc");
        assert_eq!(inflate(&deflate(b"some text")).unwrap(), b"some text");
    }
}
