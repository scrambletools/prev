//! The EXIF edits prev makes, done in place on the TIFF structure of an
//! EXIF block (or a whole TIFF file): resetting the orientation, and
//! removing GPS data or the camera's preview, including overwriting them.

const ORIENTATION: u16 = 0x0112;
const GPS_POINTER: u16 = 0x8825;
const XMP: u16 = 700;
/// Where a directory's picture is and how long it is: uncompressed or in
/// strips, in tiles, or as one JPEG.
const PICTURES: [(u16, u16); 3] = [(273, 279), (324, 325), (513, 514)];
const ENTRY: usize = 12;
/// More directories than a real file has one after another.
const MOST_DIRECTORIES: usize = 10_000;

struct Tiff<'a> {
    data: &'a mut [u8],
    big_endian: bool,
}

impl<'a> Tiff<'a> {
    fn new(data: &'a mut [u8]) -> Option<Self> {
        let big_endian = match data.get(..4)? {
            [b'I', b'I', 42, 0] => false,
            [b'M', b'M', 0, 42] => true,
            _ => return None,
        };
        Some(Self { data, big_endian })
    }

    fn u16(&self, offset: usize) -> Option<u16> {
        let bytes: [u8; 2] = self.data.get(offset..offset + 2)?.try_into().ok()?;
        Some(if self.big_endian {
            u16::from_be_bytes(bytes)
        } else {
            u16::from_le_bytes(bytes)
        })
    }

    fn u32(&self, offset: usize) -> Option<u32> {
        let bytes: [u8; 4] = self.data.get(offset..offset + 4)?.try_into().ok()?;
        Some(if self.big_endian {
            u32::from_be_bytes(bytes)
        } else {
            u32::from_le_bytes(bytes)
        })
    }

    fn put_u16(&mut self, offset: usize, value: u16) -> Option<()> {
        let bytes = if self.big_endian {
            value.to_be_bytes()
        } else {
            value.to_le_bytes()
        };
        self.data
            .get_mut(offset..offset + 2)?
            .copy_from_slice(&bytes);
        Some(())
    }

    fn zero(&mut self, start: usize, length: usize) -> Option<()> {
        self.data
            .get_mut(start..start.checked_add(length)?)?
            .fill(0);
        Some(())
    }

    fn first_ifd(&self) -> Option<usize> {
        self.u32(4).map(|offset| offset as usize)
    }

    /// Offsets of the entries of the directory at `ifd`, checked to fit.
    fn entries(&self, ifd: usize) -> Option<(usize, Vec<usize>)> {
        let count = usize::from(self.u16(ifd)?);
        let first = ifd + 2;
        let end = first.checked_add(count * ENTRY)?.checked_add(4)?;
        (end <= self.data.len()).then(|| {
            (
                count,
                (0..count).map(|index| first + index * ENTRY).collect(),
            )
        })
    }

    /// The directories that follow one another, the first one first.
    fn directories(&self) -> Vec<usize> {
        let mut found = Vec::new();
        let mut next = self.first_ifd();
        while let Some(ifd) = next.filter(|ifd| *ifd != 0 && !found.contains(ifd))
            && found.len() < MOST_DIRECTORIES
            && let Some((count, _)) = self.entries(ifd)
        {
            found.push(ifd);
            next = self
                .u32(ifd + 2 + count * ENTRY)
                .map(|offset| offset as usize);
        }
        found
    }

    /// The numbers an entry holds, for whole numbers of 16 or 32 bits.
    fn numbers(&self, entry: usize) -> Option<Vec<usize>> {
        let count = self.u32(entry + 4)? as usize;
        let size = match self.u16(entry + 2)? {
            3 => 2,
            4 | 13 => 4,
            _ => return None,
        };
        let start = match count.checked_mul(size)? {
            ..=4 => entry + 8,
            _ => self.u32(entry + 8)? as usize,
        };
        if start.checked_add(count * size)? > self.data.len() {
            return None;
        }
        (0..count)
            .map(|index| match size {
                2 => self.u16(start + index * 2).map(usize::from),
                _ => self.u32(start + index * 4).map(|value| value as usize),
            })
            .collect()
    }

    fn find(&self, ifd: usize, tag: u16) -> Option<usize> {
        self.entries(ifd)?
            .1
            .into_iter()
            .find(|entry| self.u16(*entry) == Some(tag))
    }

    /// Bytes of an entry's value when it does not fit in the entry itself.
    fn external_value(&self, entry: usize) -> Option<(usize, usize)> {
        let unit = match self.u16(entry + 2)? {
            1 | 2 | 6 | 7 => 1,
            3 | 8 => 2,
            4 | 9 | 11 => 4,
            5 | 10 | 12 => 8,
            _ => return None,
        };
        let length = unit * self.u32(entry + 4)? as usize;
        (length > 4)
            .then(|| (self.u32(entry + 8).map(|offset| offset as usize), length))
            .and_then(|(offset, length)| {
                let offset = offset?;
                (offset.checked_add(length)? <= self.data.len()).then_some((offset, length))
            })
    }
}

/// Sets the orientation to 1 (upright). Returns whether it changed.
pub fn reset_orientation(tiff: &mut [u8]) -> bool {
    let Some(mut tiff) = Tiff::new(tiff) else {
        return false;
    };
    let Some(ifd) = tiff.first_ifd() else {
        return false;
    };
    let Some(entry) = tiff.find(ifd, ORIENTATION) else {
        return false;
    };
    if tiff.u16(entry + 2) != Some(3) || tiff.u16(entry + 8) == Some(1) {
        return false;
    }
    tiff.put_u16(entry + 8, 1).is_some()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExifError;

impl std::fmt::Display for ExifError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("the EXIF data is malformed")
    }
}

impl std::error::Error for ExifError {}

/// Removes the GPS directories: their entries in the directories that lead
/// to them, and their data overwritten with zeros. Returns whether there
/// were any.
pub fn remove_gps(tiff: &mut [u8]) -> Result<bool, ExifError> {
    let mut tiff = Tiff::new(tiff).ok_or(ExifError)?;
    let directories = tiff.directories();
    if directories.is_empty() {
        return Err(ExifError);
    }
    let mut removed = false;
    for ifd in directories {
        removed |= remove_gps_from(&mut tiff, ifd)?;
    }
    Ok(removed)
}

fn remove_gps_from(tiff: &mut Tiff, ifd: usize) -> Result<bool, ExifError> {
    let malformed = ExifError;
    let (count, entries) = tiff.entries(ifd).ok_or(malformed.clone())?;
    let Some(position) = entries
        .iter()
        .position(|entry| tiff.u16(*entry) == Some(GPS_POINTER))
    else {
        return Ok(false);
    };
    let gps = tiff.u32(entries[position] + 8).ok_or(malformed.clone())? as usize;

    // Overwrite the GPS values, then the GPS directory itself.
    if let Some((gps_count, gps_entries)) = tiff.entries(gps) {
        for entry in gps_entries {
            if let Some((offset, length)) = tiff.external_value(entry) {
                tiff.zero(offset, length).ok_or(malformed.clone())?;
            }
        }
        tiff.zero(gps, 2 + gps_count * ENTRY + 4)
            .ok_or(malformed.clone())?;
    }

    // Drop the pointer entry: shift the later entries and the next
    // directory offset up by one entry, and clear the freed tail.
    let start = entries[position];
    let tail_end = ifd + 2 + count * ENTRY + 4;
    tiff.data.copy_within(start + ENTRY..tail_end, start);
    tiff.zero(tail_end - ENTRY, ENTRY)
        .ok_or(malformed.clone())?;
    tiff.put_u16(ifd, (count - 1) as u16).ok_or(malformed)?;
    Ok(true)
}

/// Removes the small copies of the picture that cameras put beside it:
/// the directories after the first, with their pictures overwritten, and
/// any JPEG a maker keeps among its own data.
pub fn remove_previews(tiff: &mut [u8]) -> Result<(), ExifError> {
    blank_jpegs(tiff);
    let mut tiff = Tiff::new(tiff).ok_or(ExifError)?;
    let directories = tiff.directories();
    let first = *directories.first().ok_or(ExifError)?;
    for &ifd in &directories[1..] {
        for (at, length) in PICTURES {
            let numbers = |tag| tiff.find(ifd, tag).and_then(|entry| tiff.numbers(entry));
            let (Some(starts), Some(lengths)) = (numbers(at), numbers(length)) else {
                continue;
            };
            for (start, length) in starts.into_iter().zip(lengths) {
                // A length that runs over the end is still a picture.
                let length = length.min(tiff.data.len().saturating_sub(start));
                tiff.zero(start, length);
            }
        }
    }
    let count = tiff.entries(first).ok_or(ExifError)?.0;
    tiff.zero(first + 2 + count * ENTRY, 4).ok_or(ExifError)
}

/// Overwrites every JPEG in `data` with zeros.
pub(crate) fn blank_jpegs(data: &mut [u8]) {
    let mut at = 0;
    while let Some(found) = data[at..]
        .windows(4)
        // The first marker after the start is a table, a frame or a note.
        .position(|bytes| {
            bytes[..3] == [0xff, 0xd8, 0xff]
                && matches!(bytes[3], 0xc0..=0xc4 | 0xdb | 0xdd | 0xe0..=0xef | 0xfe)
        })
    {
        let start = at + found;
        let end = start + jpeg_length(&data[start..]);
        data[start..end].fill(0);
        at = end;
    }
}

/// How far the JPEG that `data` starts with goes, or all of `data` when it
/// has no end.
fn jpeg_length(data: &[u8]) -> usize {
    let mut at = 2;
    while let Some(&[0xff, marker]) = data.get(at..at + 2) {
        match marker {
            0xd9 => return at + 2,
            // Fill, and markers that stand alone.
            0xff => at += 1,
            0x01 | 0xd0..=0xd8 => at += 2,
            _ => {
                let Some(&[high, low]) = data.get(at + 2..at + 4) else {
                    return data.len();
                };
                at += 2 + usize::from(u16::from_be_bytes([high, low]));
                if marker != 0xda {
                    continue;
                }
                // The scan goes on to the next marker that is not part of it.
                while let Some(&[byte, next]) = data.get(at..at + 2) {
                    if byte == 0xff && !matches!(next, 0 | 0xd0..=0xd7) {
                        break;
                    }
                    at += 1;
                }
            }
        }
    }
    data.len()
}

/// Has `edit` change the XMP of each picture in a TIFF file. The new
/// packet goes where the old one was, so it must not be longer; blanks,
/// which XMP allows at its end, fill what is left.
pub(crate) fn edit_xmp(
    tiff: &mut [u8],
    edit: impl Fn(&[u8]) -> Result<Vec<u8>, ExifError>,
) -> Result<(), ExifError> {
    let tiff = Tiff::new(tiff).ok_or(ExifError)?;
    for ifd in tiff.directories() {
        let Some(entry) = tiff.find(ifd, XMP) else {
            continue;
        };
        let Some((start, length)) = tiff.external_value(entry) else {
            continue;
        };
        let place = &mut tiff.data[start..start + length];
        let mut packet = edit(place)?;
        if packet.len() > length {
            return Err(ExifError);
        }
        packet.resize(length, b' ');
        place.copy_from_slice(&packet);
    }
    Ok(())
}

/// Test fixtures: a little-endian EXIF block with a make, an orientation
/// and a GPS directory.
#[cfg(test)]
pub(crate) mod fixture {
    fn entry(out: &mut Vec<u8>, tag: u16, kind: u16, count: u32, value: u32) {
        out.extend_from_slice(&tag.to_le_bytes());
        out.extend_from_slice(&kind.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&value.to_le_bytes());
    }

    /// The camera's preview, one a maker keeps in its own data, and one
    /// without compression, as `exif_with_previews` has them.
    pub const PREVIEWS: [&[u8]; 3] = [
        b"\xff\xd8\xff\xdb\0\x04ab\xff\xda\0\x02whole picture\xff\0\xff\xd9",
        b"\xff\xd8\xff\xe0\0\x04cd\xff\xda\0\x02the maker's copy\xff\xd9",
        b"uncompressed copy",
    ];

    /// `exif(1)` with a maker's data, a second directory with a JPEG and a
    /// third with a strip.
    pub fn exif_with_previews() -> Vec<u8> {
        let [camera, maker, strip] = PREVIEWS;
        let mut out = exif(1);
        // The first directory again at the end, with one entry more.
        let first = out.len() as u32;
        out[4..8].copy_from_slice(&first.to_le_bytes());
        let mut directory = out[8..8 + 2 + 3 * 12].to_vec();
        directory[0] = 4;
        let second = first + 2 + 4 * 12 + 4;
        let third = second + 2 + 2 * 12 + 4;
        let pictures = third + 2 + 2 * 12 + 4;
        let maker_length = (maker.len() + 8) as u32;
        entry(&mut directory, 0x927C, 7, maker_length, pictures);
        out.extend(directory);
        out.extend(second.to_le_bytes());
        let camera_at = pictures + maker_length;
        out.extend(2u16.to_le_bytes());
        entry(&mut out, 0x0201, 4, 1, camera_at);
        entry(&mut out, 0x0202, 4, 1, camera.len() as u32);
        out.extend(third.to_le_bytes());
        out.extend(2u16.to_le_bytes());
        entry(&mut out, 0x0111, 4, 1, camera_at + camera.len() as u32);
        entry(&mut out, 0x0117, 3, 1, strip.len() as u32);
        out.extend(0u32.to_le_bytes());
        out.extend(b"note");
        out.extend(maker);
        out.extend(b"more");
        out.extend(camera);
        out.extend(strip);
        out
    }

    pub const LATITUDE: [u32; 6] = [52, 1, 30, 1, 0, 1];
    pub const LONGITUDE: [u32; 6] = [13, 1, 24, 1, 0, 1];

    /// Make "prevcam", the given orientation, and GPS 52°30' N, 13°24' W.
    pub fn exif(orientation: u16) -> Vec<u8> {
        let mut out = b"II*\0".to_vec();
        out.extend_from_slice(&8u32.to_le_bytes());
        // IFD0 at 8: make, orientation, GPS pointer.
        let ifd0_size = 2 + 3 * 12 + 4;
        let make_offset = 8 + ifd0_size;
        let make = b"prevcam\0";
        let gps_offset = make_offset + make.len();
        out.extend_from_slice(&3u16.to_le_bytes());
        entry(&mut out, 0x010F, 2, make.len() as u32, make_offset as u32);
        entry(&mut out, 0x0112, 3, 1, u32::from(orientation));
        entry(&mut out, 0x8825, 4, 1, gps_offset as u32);
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(make);
        // GPS IFD: references and three rationals each for latitude and longitude.
        let values_offset = gps_offset + 2 + 4 * 12 + 4;
        out.extend_from_slice(&4u16.to_le_bytes());
        entry(&mut out, 0x0001, 2, 2, u32::from_le_bytes(*b"N\0\0\0"));
        entry(&mut out, 0x0002, 5, 3, values_offset as u32);
        entry(&mut out, 0x0003, 2, 2, u32::from_le_bytes(*b"W\0\0\0"));
        entry(&mut out, 0x0004, 5, 3, (values_offset + 24) as u32);
        out.extend_from_slice(&0u32.to_le_bytes());
        for value in LATITUDE.iter().chain(&LONGITUDE) {
            out.extend_from_slice(&value.to_le_bytes());
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(tiff: &[u8]) -> exif::Exif {
        exif::Reader::new().read_raw(tiff.to_vec()).unwrap()
    }

    #[test]
    fn resets_orientation() {
        let mut data = fixture::exif(6);
        assert!(reset_orientation(&mut data));
        let exif = read(&data);
        assert_eq!(
            exif.get_field(exif::Tag::Orientation, exif::In::PRIMARY)
                .unwrap()
                .value
                .get_uint(0),
            Some(1)
        );
        assert!(!reset_orientation(&mut data), "already upright");
        assert!(!reset_orientation(&mut b"not tiff".to_vec()));
    }

    #[test]
    fn removes_gps_and_overwrites_it() {
        let mut data = fixture::exif(1);
        assert!(
            read(&data)
                .get_field(exif::Tag::GPSLatitude, exif::In::PRIMARY)
                .is_some()
        );
        assert_eq!(remove_gps(&mut data), Ok(true));
        let exif = read(&data);
        assert!(
            exif.get_field(exif::Tag::GPSLatitude, exif::In::PRIMARY)
                .is_none()
        );
        assert!(
            exif.get_field(exif::Tag::GPSInfoIFDPointer, exif::In::PRIMARY)
                .is_none()
        );
        assert!(
            exif.get_field(exif::Tag::Make, exif::In::PRIMARY).is_some(),
            "other tags survive"
        );
        let latitude: Vec<u8> = fixture::LATITUDE
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect();
        assert!(
            !data
                .windows(latitude.len())
                .any(|window| window == latitude),
            "GPS values are overwritten"
        );
        assert_eq!(remove_gps(&mut data), Ok(false), "nothing left to remove");
    }

    #[test]
    fn removes_previews_and_nothing_else() {
        let mut data = fixture::exif_with_previews();
        assert_eq!(
            read(&data)
                .fields()
                .filter(|field| field.ifd_num != exif::In::PRIMARY)
                .count(),
            4
        );
        let before: Vec<String> = primary(&read(&data));
        remove_previews(&mut data).unwrap();
        for preview in fixture::PREVIEWS {
            assert!(!data.windows(preview.len()).any(|part| part == preview));
        }
        let exif = read(&data);
        assert!(
            exif.fields()
                .all(|field| field.ifd_num == exif::In::PRIMARY)
        );
        assert_eq!(primary(&exif), before);
        // What the maker wrote around its preview is still there.
        assert!(data.windows(4).any(|part| part == b"note"));
        assert!(data.windows(4).any(|part| part == b"more"));
        assert_eq!(remove_previews(&mut b"not tiff".to_vec()), Err(ExifError));
    }

    /// The fields of the first directory, but for the maker's data.
    fn primary(exif: &exif::Exif) -> Vec<String> {
        exif.fields()
            .filter(|field| field.ifd_num == exif::In::PRIMARY && field.tag.number() != 0x927C)
            .map(|field| format!("{} {}", field.tag, field.display_value()))
            .collect()
    }

    #[test]
    fn malformed_data_is_an_error_not_a_panic() {
        assert!(remove_gps(&mut b"not tiff".to_vec()).is_err());
        let mut truncated = fixture::exif(1);
        truncated.truncate(20);
        assert!(remove_gps(&mut truncated).is_err());
        for length in 0..fixture::exif_with_previews().len() {
            let mut cut = fixture::exif(6);
            cut.truncate(length);
            let _ = remove_gps(&mut cut);
            let _ = reset_orientation(&mut cut);
            let mut cut = fixture::exif_with_previews();
            cut.truncate(length);
            let _ = remove_previews(&mut cut);
        }
    }
}
