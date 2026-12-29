//! Metadata in TIFF files: carrying EXIF, GPS, the color profile and XMP
//! from an original TIFF into one written anew after an edit, and reading
//! XMP. img-parts, which does this for JPEG, PNG and WebP, has no TIFF.

use exif::experimental::Writer;
use exif::{Context, Field, In, Reader, Tag, Value};

/// XMLPacket, where TIFF keeps XMP.
const XMP: u16 = 700;
/// Photoshop's image resources, and the layers it saves.
const PHOTOSHOP: u16 = 34377;
const PHOTOSHOP_LAYERS: u16 = 37724;
/// The image resources that are thumbnails.
const PHOTOSHOP_THUMBNAILS: [u16; 2] = [1033, 1036];

pub fn is_tiff(file: &[u8]) -> bool {
    file.starts_with(b"II*\0") || file.starts_with(b"MM\0*")
}

/// Tags that describe how a TIFF's pixels are laid out, which come from
/// the newly written image rather than the original.
fn is_layout(tag: Tag) -> bool {
    tag.context() == Context::Tiff
        && matches!(
            tag.number(),
            254 // NewSubfileType
                | 255 // SubfileType
                | 256 // ImageWidth
                | 257 // ImageLength
                | 258 // BitsPerSample
                | 259 // Compression
                | 262 // PhotometricInterpretation
                | 266 // FillOrder
                | 273 // StripOffsets
                | 274 // Orientation: edits apply to the upright image
                | 277 // SamplesPerPixel
                | 278 // RowsPerStrip
                | 279 // StripByteCounts
                | 284 // PlanarConfiguration
                | 317 // Predictor
                | 322..=325 // Tile layout
                | 330 // SubIFDs
                | 338 // ExtraSamples
                | 339 // SampleFormat
                | 347 // JPEGTables
                | 513 | 514 // JPEG thumbnail
                | 529..=532 // YCbCr layout and reference levels
        )
}

fn uint(field: &Field) -> Vec<u32> {
    (0..)
        .map_while(|index| field.value.get_uint(index))
        .collect()
}

/// The strips of the main image of `tiff`, as byte slices.
fn strips<'a>(tiff: &'a [u8], exif: &exif::Exif) -> Option<Vec<&'a [u8]>> {
    let offsets = uint(exif.get_field(Tag::StripOffsets, In::PRIMARY)?);
    let counts = uint(exif.get_field(Tag::StripByteCounts, In::PRIMARY)?);
    if offsets.len() != counts.len() || offsets.is_empty() {
        return None;
    }
    offsets
        .iter()
        .zip(&counts)
        .map(|(offset, count)| {
            let start = *offset as usize;
            tiff.get(start..start.checked_add(*count as usize)?)
        })
        .collect()
}

/// `encoded`, a TIFF written from edited pixels, with the metadata of
/// `original` added: EXIF, GPS, the color profile, XMP and descriptive
/// TIFF tags, and the orientation reset. `None` when either cannot be
/// read, in which case the caller keeps `encoded` as it is. With `edited`,
/// pictures in the metadata stay behind.
pub fn carry(original: &[u8], encoded: &[u8], edited: bool) -> Option<Vec<u8>> {
    let reader = Reader::new();
    let source = reader.read_raw(original.to_vec()).ok()?;
    let target = reader.read_raw(encoded.to_vec()).ok()?;
    let strips = strips(encoded, &target)?;
    let mut writer = Writer::new();
    for field in target.fields().filter(|field| field.ifd_num == In::PRIMARY) {
        if is_layout(field.tag) && field.tag != Tag::Orientation {
            writer.push_field(field);
        }
    }
    let upright = Field {
        tag: Tag::Orientation,
        ifd_num: In::PRIMARY,
        value: Value::Short(vec![1]),
    };
    writer.push_field(&upright);
    let carried: Vec<Field> = source
        .fields()
        .filter(|field| field.ifd_num == In::PRIMARY && !is_layout(field.tag))
        .filter_map(|field| match edited {
            true => without_pictures(field),
            false => Some(field.clone()),
        })
        .collect();
    for field in &carried {
        writer.push_field(field);
    }
    writer.set_strips(&strips, In::PRIMARY);
    let mut out = std::io::Cursor::new(Vec::new());
    writer.write(&mut out, source.little_endian()).ok()?;
    Some(out.into_inner())
}

/// The field without any picture its value holds, or none when it is all
/// picture.
fn without_pictures(field: &Field) -> Option<Field> {
    let mut field = field.clone();
    let tag = match field.tag.context() {
        Context::Tiff => field.tag.number(),
        _ => 0,
    };
    let bytes = match &mut field.value {
        Value::Byte(bytes) | Value::Undefined(bytes, _) => bytes,
        _ => return (tag != PHOTOSHOP_LAYERS).then_some(field),
    };
    match tag {
        PHOTOSHOP_LAYERS => return None,
        PHOTOSHOP => *bytes = without_thumbnails(bytes),
        XMP => *bytes = crate::metadata::without_previews(bytes)?,
        // A maker's own data can have a preview in it.
        _ => crate::exif_edit::blank_jpegs(bytes),
    }
    Some(field)
}

/// Photoshop image resources without the thumbnails: each is "8BIM", a
/// number, a name and its data, name and data padded to even lengths.
fn without_thumbnails(resources: &[u8]) -> Vec<u8> {
    let mut kept = Vec::new();
    let mut rest = resources;
    let even = |length: usize| length + length % 2;
    while let Some([_, _, _, _, high, low, name, ..]) = rest.get(..7) {
        let number = u16::from_be_bytes([*high, *low]);
        let head = 6 + even(1 + usize::from(*name));
        let Some(length) = rest
            .get(head..head + 4)
            .and_then(|length| length.try_into().ok())
            .map(|length| u32::from_be_bytes(length) as usize)
        else {
            break;
        };
        let end = head.saturating_add(4).saturating_add(even(length));
        let (resource, after) = rest.split_at(end.min(rest.len()));
        if !PHOTOSHOP_THUMBNAILS.contains(&number) {
            kept.extend_from_slice(resource);
        }
        rest = after;
    }
    kept
}

/// The XMP packet of a TIFF file, from its first image's tags.
pub fn xmp(file: &[u8]) -> Option<Vec<u8>> {
    if !is_tiff(file) {
        return None;
    }
    let exif = Reader::new().read_raw(file.to_vec()).ok()?;
    let field = exif.get_field(Tag(Context::Tiff, XMP), In::PRIMARY)?;
    let mut packet = match &field.value {
        Value::Byte(bytes) | Value::Undefined(bytes, _) => bytes.clone(),
        Value::Ascii(parts) => parts.concat(),
        _ => return None,
    };
    // Some programs end it with zeros, which XML does not have.
    while packet.last() == Some(&0) {
        packet.pop();
    }
    Some(packet)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small TIFF with a make, an EXIF exposure time, GPS, an ICC profile
    /// stand-in, XMP and a sideways orientation.
    fn original() -> Vec<u8> {
        let pixels = vec![200u8; 4 * 3 * 3];
        let fields = [
            Field {
                tag: Tag::ImageWidth,
                ifd_num: In::PRIMARY,
                value: Value::Long(vec![4]),
            },
            Field {
                tag: Tag::ImageLength,
                ifd_num: In::PRIMARY,
                value: Value::Long(vec![3]),
            },
            Field {
                tag: Tag::BitsPerSample,
                ifd_num: In::PRIMARY,
                value: Value::Short(vec![8, 8, 8]),
            },
            Field {
                tag: Tag::Compression,
                ifd_num: In::PRIMARY,
                value: Value::Short(vec![1]),
            },
            Field {
                tag: Tag::PhotometricInterpretation,
                ifd_num: In::PRIMARY,
                value: Value::Short(vec![2]),
            },
            Field {
                tag: Tag::SamplesPerPixel,
                ifd_num: In::PRIMARY,
                value: Value::Short(vec![3]),
            },
            Field {
                tag: Tag::RowsPerStrip,
                ifd_num: In::PRIMARY,
                value: Value::Long(vec![3]),
            },
            Field {
                tag: Tag::Orientation,
                ifd_num: In::PRIMARY,
                value: Value::Short(vec![6]),
            },
            Field {
                tag: Tag::Make,
                ifd_num: In::PRIMARY,
                value: Value::Ascii(vec![b"Prevcam".to_vec()]),
            },
            Field {
                tag: Tag::ExposureTime,
                ifd_num: In::PRIMARY,
                value: Value::Rational(vec![(1, 250).into()]),
            },
            Field {
                tag: Tag::GPSLatitudeRef,
                ifd_num: In::PRIMARY,
                value: Value::Ascii(vec![b"N".to_vec()]),
            },
            Field {
                tag: Tag(Context::Tiff, 34675),
                ifd_num: In::PRIMARY,
                value: Value::Undefined(b"icc-profile".to_vec(), 0),
            },
            Field {
                tag: Tag(Context::Tiff, XMP),
                ifd_num: In::PRIMARY,
                value: Value::Byte(b"<x:xmpmeta/>".to_vec()),
            },
        ];
        let strips: [&[u8]; 1] = [&pixels];
        let mut writer = Writer::new();
        for field in &fields {
            writer.push_field(field);
        }
        writer.set_strips(&strips, In::PRIMARY);
        let mut out = std::io::Cursor::new(Vec::new());
        writer.write(&mut out, true).unwrap();
        out.into_inner()
    }

    fn edited() -> Vec<u8> {
        // As the editor writes it: through the image crate, without metadata.
        let image = image::RgbaImage::from_pixel(3, 4, image::Rgba([10, 20, 30, 255]));
        let mut out = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(image)
            .write_to(&mut out, image::ImageFormat::Tiff)
            .unwrap();
        out.into_inner()
    }

    #[test]
    fn edited_tiffs_keep_the_metadata() {
        let carried = carry(&original(), &edited(), true).unwrap();
        let exif = Reader::new().read_raw(carried.clone()).unwrap();
        let text = |tag| {
            exif.get_field(tag, In::PRIMARY)
                .map(|field| field.display_value().to_string())
        };
        assert_eq!(text(Tag::Make).as_deref(), Some("\"Prevcam\""));
        assert!(exif.get_field(Tag::ExposureTime, In::PRIMARY).is_some());
        assert!(exif.get_field(Tag::GPSLatitudeRef, In::PRIMARY).is_some());
        assert!(
            exif.get_field(Tag(Context::Tiff, 34675), In::PRIMARY)
                .is_some()
        );
        assert_eq!(xmp(&carried).as_deref(), Some(&b"<x:xmpmeta/>"[..]));
        // The new pixels and layout, upright.
        assert_eq!(
            uint(exif.get_field(Tag::ImageWidth, In::PRIMARY).unwrap()),
            [3]
        );
        assert_eq!(
            uint(exif.get_field(Tag::Orientation, In::PRIMARY).unwrap()),
            [1]
        );
        let image = image::load_from_memory(&carried).unwrap().into_rgba8();
        assert_eq!(image.dimensions(), (3, 4));
        assert_eq!(image.get_pixel(1, 1).0, [10, 20, 30, 255]);
    }

    fn tiff(fields: &[Field]) -> Vec<u8> {
        let mut writer = Writer::new();
        for field in fields {
            writer.push_field(field);
        }
        let mut out = std::io::Cursor::new(Vec::new());
        writer.write(&mut out, false).unwrap();
        out.into_inner()
    }

    fn field(tag: u16, value: Value) -> Field {
        Field {
            tag: Tag(Context::Tiff, tag),
            ifd_num: In::PRIMARY,
            value,
        }
    }

    #[test]
    fn previews_do_not_go_into_an_edited_tiff() {
        let resource = |number: u16, data: &[u8]| {
            let mut out = b"8BIM".to_vec();
            out.extend(number.to_be_bytes());
            out.extend(b"\0\0");
            out.extend((data.len() as u32).to_be_bytes());
            out.extend(data);
            out.resize(out.len().next_multiple_of(2), 0);
            out
        };
        let resources = [
            resource(1005, b"resolution"),
            resource(1036, b"old picture"),
            resource(1028, b"caption"),
        ];
        let maker = b"note\xff\xd8\xff\xdb\0\x04ab\xff\xda\0\x02old picture\xff\xd9more";
        let original = tiff(&[
            field(271, Value::Ascii(vec![b"Prevcam".to_vec()])),
            field(PHOTOSHOP, Value::Byte(resources.concat())),
            field(
                PHOTOSHOP_LAYERS,
                Value::Undefined(b"old picture".to_vec(), 0),
            ),
            field(
                XMP,
                Value::Byte(b"<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"/>\0".to_vec()),
            ),
            Field {
                tag: Tag::MakerNote,
                ifd_num: In::PRIMARY,
                value: Value::Undefined(maker.to_vec(), 0),
            },
        ]);
        let count = |file: &[u8]| {
            let old = b"old picture";
            file.windows(old.len()).filter(|part| part == old).count()
        };
        assert_eq!(count(&carry(&original, &edited(), false).unwrap()), 3);
        let carried = carry(&original, &edited(), true).unwrap();
        assert_eq!(count(&carried), 0);
        let exif = Reader::new().read_raw(carried.clone()).unwrap();
        let value = |tag| &exif.get_field(tag, In::PRIMARY).unwrap().value;
        assert!(matches!(
            value(Tag(Context::Tiff, PHOTOSHOP)),
            Value::Byte(bytes) if *bytes == [&resources[0][..], &resources[2]].concat()
        ));
        assert!(matches!(
            value(Tag::MakerNote),
            Value::Undefined(bytes, _) if bytes.starts_with(b"note") && bytes.ends_with(b"more")
        ));
        assert!(exif.get_field(Tag::Make, In::PRIMARY).is_some());
        assert_eq!(
            xmp(&carried).unwrap(),
            b"<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"/>"
        );
    }

    #[test]
    fn a_tiff_loses_its_location_in_exif_and_xmp() {
        let packet = "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF \
xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"><rdf:Description \
xmlns:exif=\"http://ns.adobe.com/exif/1.0/\" exif:GPSLatitude=\"52,30.0N\" \
exif:ExposureTime=\"1/200\"><exif:GPSLongitude>13,24.0W</exif:GPSLongitude>\
</rdf:Description></rdf:RDF></x:xmpmeta>";
        let with_packet = |packet: &[u8]| {
            tiff(&[
                field(271, Value::Ascii(vec![b"Prevcam".to_vec()])),
                field(XMP, Value::Byte(packet.to_vec())),
                Field {
                    tag: Tag::GPSLatitudeRef,
                    ifd_num: In::PRIMARY,
                    value: Value::Ascii(vec![b"N".to_vec()]),
                },
            ])
        };
        // Some programs end the packet with zeros.
        for end in ["", "\0\0"] {
            let original = with_packet(format!("{packet}{end}").as_bytes());
            assert!(crate::metadata::read(&original).location.is_some());
            let cleaned = crate::metadata::remove_location(original.clone()).unwrap();
            assert_eq!(cleaned.len(), original.len(), "changed in its place");
            assert_eq!(crate::metadata::read(&cleaned).location, None);
            assert!(!cleaned.windows(8).any(|part| part == b"52,30.0N"));
            assert!(!cleaned.windows(8).any(|part| part == b"13,24.0W"));
            let left = String::from_utf8(xmp(&cleaned).unwrap()).unwrap();
            assert!(left.contains("exif:ExposureTime=\"1/200\""), "{left}");
            let exif = Reader::new().read_raw(cleaned).unwrap();
            assert!(exif.get_field(Tag::Make, In::PRIMARY).is_some());
            assert!(exif.get_field(Tag::GPSLatitudeRef, In::PRIMARY).is_none());
        }
        // Better to say so than to leave a location in.
        let unreadable = with_packet(b"<broken exif:GPSLatitude=\"52,30.0N\"");
        assert!(crate::metadata::remove_location(unreadable).is_err());
    }

    #[test]
    fn xmp_is_read_from_tiffs_only() {
        assert_eq!(xmp(&original()).as_deref(), Some(&b"<x:xmpmeta/>"[..]));
        assert!(xmp(&edited()).is_none());
        assert!(xmp(b"\xff\xd8 not a tiff").is_none());
    }
}
