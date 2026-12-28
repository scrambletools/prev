//! Hand-built PDF fixtures.

#![allow(dead_code)]

/// Assembles a PDF from numbered object bodies, computing the xref table.
/// `trailer_extra` is added to the trailer dictionary.
pub fn assemble_pdf_with_trailer(objects: &[Vec<u8>], trailer_extra: &str) -> Vec<u8> {
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", index + 1).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref_offset = out.len();
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R {trailer_extra} >>\nstartxref\n{xref_offset}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out
}

pub fn assemble_pdf(objects: &[Vec<u8>]) -> Vec<u8> {
    assemble_pdf_with_trailer(objects, "")
}

pub fn stream_object(dict: &str, data: &[u8]) -> Vec<u8> {
    let mut body = format!("<< {dict} /Length {} >>\nstream\n", data.len()).into_bytes();
    body.extend_from_slice(data);
    body.extend_from_slice(b"\nendstream");
    body
}

/// Three pages: portrait with two text lines and two links, landscape, and
/// a portrait page rotated 90 degrees. Has a title, page labels
/// (i, ii, 1) and a two-level outline.
pub fn navigation_fixture() -> Vec<u8> {
    let objects: Vec<Vec<u8>> = vec![
        // 1
        b"<< /Type /Catalog /Pages 2 0 R /Outlines 9 0 R \
/PageLabels << /Nums [0 << /S /r >> 2 << /S /D /St 1 >>] >> >>"
            .to_vec(),
        // 2
        b"<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>".to_vec(),
        // 3
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 6 0 R \
/Resources << /Font << /F1 16 0 R >> >> /Annots [10 0 R 11 0 R] >>"
            .to_vec(),
        // 4
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 842 595] /Contents 7 0 R \
/Resources << /Font << /F1 16 0 R >> >> >>"
            .to_vec(),
        // 5
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Rotate 90 /Contents 8 0 R \
/Resources << /Font << /F1 16 0 R >> >> >>"
            .to_vec(),
        // 6
        stream_object(
            "",
            b"BT /F1 24 Tf 72 700 Td (Hello world) Tj ET\nBT /F1 24 Tf 72 670 Td (Second line here) Tj ET\n",
        ),
        // 7
        stream_object("", b"BT /F1 24 Tf 72 500 Td (Page two text) Tj ET\n"),
        // 8
        stream_object("", b"BT /F1 24 Tf 72 700 Td (Rotated page) Tj ET\n"),
        // 9
        b"<< /Type /Outlines /First 12 0 R /Last 13 0 R /Count 3 >>".to_vec(),
        // 10
        b"<< /Type /Annot /Subtype /Link /Rect [72 690 200 720] /Border [0 0 0] \
/Dest [4 0 R /XYZ 0 400 0] >>"
            .to_vec(),
        // 11
        b"<< /Type /Annot /Subtype /Link /Rect [72 660 250 690] /Border [0 0 0] \
/A << /S /URI /URI (https://example.org/) >> >>"
            .to_vec(),
        // 12
        b"<< /Title (Chapter One) /Parent 9 0 R /Next 13 0 R /First 14 0 R /Last 14 0 R /Count 1 \
/Dest [3 0 R /XYZ 0 792 0] >>"
            .to_vec(),
        // 13
        b"<< /Title (Chapter Two) /Parent 9 0 R /Prev 12 0 R /Dest [4 0 R /Fit] >>".to_vec(),
        // 14
        b"<< /Title (Section 1.1) /Parent 12 0 R /Dest [5 0 R /XYZ 100 500 0] >>".to_vec(),
        // 15
        b"<< /Title (Engine Fixture) >>".to_vec(),
        // 16
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
    ];
    assemble_pdf_with_trailer(&objects, "/Info 15 0 R")
}

/// One letter page whose form keeps its fields under a container node, as
/// the IRS's forms do: "page1" holds a text field and two checkboxes, each
/// a field of its own with its own name, the boxes on as "1" and "2".
pub fn nested_form_fixture() -> Vec<u8> {
    assemble_pdf(&[
        // 1
        b"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [6 0 R] \
/DA (/Helv 12 Tf 0 g) /DR << /Font << /Helv 5 0 R >> >> >> >>"
            .to_vec(),
        // 2
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        // 3
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R \
/Resources << /Font << /F1 5 0 R >> >> /Annots [7 0 R 8 0 R 9 0 R] >>"
            .to_vec(),
        // 4
        stream_object("", b""),
        // 5
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        // 6: the container, a field with no value of its own
        b"<< /T (page1) /Kids [7 0 R 8 0 R 9 0 R] >>".to_vec(),
        // 7: text field
        b"<< /Type /Annot /Subtype /Widget /FT /Tx /T (first) /Parent 6 0 R \
/Rect [72 600 300 624] /DA (/Helv 12 Tf 0 g) /P 3 0 R /F 4 >>"
            .to_vec(),
        // 8: checkbox "yes"
        b"<< /Type /Annot /Subtype /Widget /FT /Btn /T (yes) /Parent 6 0 R \
/Rect [72 560 90 578] /P 3 0 R /F 4 /AS /Off /MK << /CA (4) >> /DA (/ZaDb 0 Tf 0 g) \
/AP << /N << /1 10 0 R /Off 11 0 R >> >> >>"
            .to_vec(),
        // 9: checkbox "no"
        b"<< /Type /Annot /Subtype /Widget /FT /Btn /T (no) /Parent 6 0 R \
/Rect [120 560 138 578] /P 3 0 R /F 4 /AS /Off /MK << /CA (4) >> /DA (/ZaDb 0 Tf 0 g) \
/AP << /N << /2 10 0 R /Off 11 0 R >> >> >>"
            .to_vec(),
        // 10
        stream_object("/BBox [0 0 18 18]", b"0 g 3 3 12 12 re f"),
        // 11
        stream_object("/BBox [0 0 18 18]", b""),
    ])
}

/// One letter page with a line of text at the top, and a form with a text
/// field, a checkbox, two radio buttons and a drop-down menu.
pub fn form_fixture() -> Vec<u8> {
    let content = b"BT /F1 24 Tf 72 700 Td (Annotate this line) Tj ET\n";
    assemble_pdf(&[
        // 1
        b"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [6 0 R 7 0 R 8 0 R 11 0 R] \
/DA (/Helv 12 Tf 0 g) /DR << /Font << /Helv 5 0 R >> >> >> >>"
            .to_vec(),
        // 2
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        // 3
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R \
/Resources << /Font << /F1 5 0 R >> >> /Annots [6 0 R 7 0 R 9 0 R 10 0 R 11 0 R] >>"
            .to_vec(),
        // 4
        stream_object("", content),
        // 5
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        // 6: text field
        b"<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /Rect [72 600 300 624] \
/DA (/Helv 12 Tf 0 g) /P 3 0 R /F 4 >>"
            .to_vec(),
        // 7: checkbox
        b"<< /Type /Annot /Subtype /Widget /FT /Btn /T (agree) /Rect [72 560 90 578] /P 3 0 R /F 4 \
/V /Off /AS /Off /MK << /CA (4) >> /DA (/ZaDb 0 Tf 0 g) \
/AP << /N << /Yes 12 0 R /Off 13 0 R >> >> >>"
            .to_vec(),
        // 8: radio group
        b"<< /FT /Btn /Ff 49152 /T (size) /V /Off /Kids [9 0 R 10 0 R] >>".to_vec(),
        // 9
        b"<< /Type /Annot /Subtype /Widget /Parent 8 0 R /Rect [72 520 90 538] /P 3 0 R /F 4 \
/AS /Off /MK << /CA (l) >> /DA (/ZaDb 0 Tf 0 g) /AP << /N << /Small 12 0 R /Off 13 0 R >> >> >>"
            .to_vec(),
        // 10
        b"<< /Type /Annot /Subtype /Widget /Parent 8 0 R /Rect [120 520 138 538] /P 3 0 R /F 4 \
/AS /Off /MK << /CA (l) >> /DA (/ZaDb 0 Tf 0 g) /AP << /N << /Large 12 0 R /Off 13 0 R >> >> >>"
            .to_vec(),
        // 11: drop-down menu
        b"<< /Type /Annot /Subtype /Widget /FT /Ch /Ff 131072 /T (color) /Rect [72 470 200 494] \
/Opt [(Red) (Green) (Blue)] /V (Red) /DA (/Helv 12 Tf 0 g) /P 3 0 R /F 4 >>"
            .to_vec(),
        // 12
        stream_object("/BBox [0 0 18 18]", b"0 g 3 3 12 12 re f"),
        // 13
        stream_object("/BBox [0 0 18 18]", b""),
    ])
}

/// One page of Arabic, set the way Chrome does in fonts such as Noto Naskh
/// Arabic: a dotted letter is two glyphs, its dots and its shape, and the
/// letter is the actual text of the two. Each line is in reading order, set
/// leftward from `x` = 500 at 20 points, 10 points to a letter and 5 to a
/// space.
pub fn arabic_fixture(lines: &[&str]) -> Vec<u8> {
    const DOTS: u32 = 1;
    const SHAPE: u32 = 2;
    let mut content = String::from("BT /F1 20 Tf\n");
    let mut widths = format!("{DOTS} [0] {SHAPE} [500] 32 [250]");
    let mut characters = String::from("<0020> <0020>\n");
    let mut plain = vec![' '];
    for (row, line) in lines.iter().enumerate() {
        let y = 700 - row * 40;
        let mut x = 500;
        let mut glyphs = Vec::new();
        for letter in line.chars() {
            x -= if letter == ' ' { 5 } else { 10 };
            let code = letter as u32;
            if "بتثجخذزشضظغفقنية".contains(letter) {
                glyphs.push(format!(
                    "/Span << /ActualText <FEFF{code:04X}> >> BDC\n\
1 0 0 1 {x} {} Tm <{DOTS:04X}> Tj\n1 0 0 1 {x} {y} Tm <{SHAPE:04X}> Tj\nEMC\n",
                    y + 6
                ));
                continue;
            }
            glyphs.push(format!("1 0 0 1 {x} {y} Tm <{code:04X}> Tj\n"));
            if !plain.contains(&letter) {
                plain.push(letter);
                widths.push_str(&format!(" {code} [500]"));
                characters.push_str(&format!("<{code:04X}> <{code:04X}>\n"));
            }
        }
        // Drawn from left to right.
        content.extend(glyphs.into_iter().rev());
    }
    content.push_str("ET\n");

    let to_unicode = format!(
        "/CIDInit /ProcSet findresource begin 12 dict begin begincmap\n\
/CMapName /Letters def /CMapType 2 def\n\
1 begincodespacerange <0000> <FFFF> endcodespacerange\n\
{} beginbfchar\n{characters}endbfchar\nendcmap end end\n",
        plain.len()
    );
    assemble_pdf(&[
        // 1
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        // 2
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        // 3
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R \
/Resources << /Font << /F1 5 0 R >> >> >>"
            .to_vec(),
        // 4
        stream_object("", content.as_bytes()),
        // 5
        b"<< /Type /Font /Subtype /Type0 /BaseFont /Letters /Encoding /Identity-H \
/DescendantFonts [6 0 R] /ToUnicode 8 0 R >>"
            .to_vec(),
        // 6
        format!(
            "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Letters /FontDescriptor 7 0 R \
/CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /W [{widths}] \
/CIDToGIDMap 9 0 R >>"
        )
        .into_bytes(),
        // 7
        b"<< /Type /FontDescriptor /FontName /Letters /Flags 4 /FontBBox [0 -200 1000 800] \
/ItalicAngle 0 /Ascent 800 /Descent -200 /CapHeight 700 /StemV 80 /FontFile2 10 0 R >>"
            .to_vec(),
        // 8
        stream_object("", to_unicode.as_bytes()),
        // 9: a letter is the font's box, dots its dot, and a space nothing
        stream_object(
            "",
            &(0..0x700_u16)
                .flat_map(|code| match u32::from(code) {
                    32 => [0, 0],
                    DOTS => [0, 2],
                    _ => [0, 1],
                })
                .collect::<Vec<u8>>(),
        ),
        // 10
        stream_object("", &box_font()),
    ])
}

/// A TrueType font with an empty glyph, a box and a dot.
fn box_font() -> Vec<u8> {
    let words = |words: &[i32]| -> Vec<u8> {
        let words = words.iter().map(|word| *word as i16);
        words.flat_map(i16::to_be_bytes).collect()
    };
    // One outline of four points.
    let square = |x: i32, width: i32, height: i32| {
        [
            words(&[1, x, 0, x + width, height, 3, 0]),
            vec![1; 4],
            words(&[x, 0, width, 0, 0, height, 0, -height]),
        ]
        .concat()
    };
    let glyphs = [square(0, 500, 500), square(200, 100, 100)].concat();
    let end = glyphs.len() as i32 / 2;
    let magic = [0x5f0f, 0x3cf5];
    let head = [
        1, 0, 1, 0, 0, 0, magic[0], magic[1], 0, 1000, 0, 0, 0, 0, 0, 0, 0, 0,
    ];
    let box_and_style = [0, 0, 500, 500, 0, 8, 2, 0, 0];
    let tables: [(&[u8; 4], Vec<u8>); 6] = [
        (b"glyf", glyphs),
        (b"head", [words(&head), words(&box_and_style)].concat()),
        (
            b"hhea",
            words(&[
                1, 0, 800, -200, 0, 500, 0, 0, 500, 1, 0, 0, 0, 0, 0, 0, 0, 1,
            ]),
        ),
        (b"hmtx", words(&[500, 0, 0, 200])),
        (b"loca", words(&[0, 0, end / 2, end])),
        (
            b"maxp",
            words(&[1, 0, 3, 4, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0]),
        ),
    ];
    let mut font = words(&[1, 0, tables.len() as i32, 64, 2, 32]);
    let mut data = Vec::new();
    for (tag, table) in tables {
        font.extend(tag);
        let start = 12 + 6 * 16 + data.len() as u32;
        for number in [0, start, table.len() as u32] {
            font.extend(number.to_be_bytes());
        }
        data.extend(&table);
        data.resize(data.len().next_multiple_of(4), 0);
    }
    font.extend(data);
    font
}

/// The PDF encrypted with AES-256, by other code than prev's own.
pub fn encrypted(pdf: &[u8], user: &str, owner: &str) -> Vec<u8> {
    use lopdf::encryption::crypt_filters::{Aes256CryptFilter, CryptFilter};
    use lopdf::{EncryptionState, EncryptionVersion, Permissions};
    let mut document = lopdf::Document::load_mem(pdf).unwrap();
    let filter: std::sync::Arc<dyn CryptFilter> = std::sync::Arc::new(Aes256CryptFilter);
    let version = EncryptionVersion::V5 {
        encrypt_metadata: true,
        crypt_filters: [(b"StdCF".to_vec(), filter)].into(),
        file_encryption_key: &[7; 32],
        stream_filter: b"StdCF".to_vec(),
        string_filter: b"StdCF".to_vec(),
        owner_password: owner,
        user_password: user,
        permissions: Permissions::all(),
    };
    let state = EncryptionState::try_from(version).unwrap();
    document.encrypt(&state).unwrap();
    let mut bytes = Vec::new();
    document.save_to(&mut bytes).unwrap();
    bytes
}
