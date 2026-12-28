//! Redaction leaves nothing in the file that was under a mark, wherever a
//! PDF can keep it, and leaves the rest alone.

mod common;

use std::path::Path;
use std::sync::Arc;

use common::{assemble_pdf, stream_object};
use futures::executor::block_on;
use lopdf::{Dictionary, Object};
use prev_pdf::annotation::{Annotation, Kind, new_id};
use prev_pdf::engine::Engine;
use prev_pdf::geometry::Rect;
use prev_pdf::pdfium_engine::PdfiumEngine;
use prev_pdf::worker::{DocumentHandle, Edit, Opened, PageEdit, PageOutcome, flatten};

/// Marks `areas` of the first page, in PDF coordinates, applies the marks
/// and returns the saved file.
fn redact(pdf: &[u8], areas: &[[f32; 4]]) -> Saved {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("fixture.pdf");
    std::fs::write(&path, pdf).unwrap();
    let engine: Arc<dyn Engine> = Arc::new(PdfiumEngine);
    let (handle, opened) = DocumentHandle::open(engine, path.clone());
    assert!(matches!(
        flatten(block_on(opened)).unwrap(),
        Opened::Ready(_)
    ));
    for [x0, y0, x1, y1] in areas {
        let rect = Rect::new(*x0, 792.0 - y1, *x1, 792.0 - y0);
        let mark = Annotation::new(new_id(), Kind::Redact, rect);
        flatten(block_on(handle.edit(0, Edit::Add(mark, None)))).unwrap();
    }
    let applied = flatten(block_on(handle.pages(PageEdit::ApplyRedactions))).unwrap();
    assert_eq!(applied.outcome, PageOutcome::Redacted(areas.len()));
    let target = path.clone();
    flatten(block_on(handle.save(Box::new(move |bytes| {
        std::fs::write(&target, bytes).map_err(|error| error.to_string())
    }))))
    .unwrap();
    Saved::read(&path)
}

struct Saved {
    document: lopdf::Document,
    /// Everything in the file that can be read: the bytes, each object's
    /// strings, and each stream with the text it shows joined.
    readable: Vec<Vec<u8>>,
    /// The text of each page.
    text: Vec<String>,
}

fn strings(object: &Object, found: &mut Vec<Vec<u8>>) {
    match object {
        Object::String(bytes, _) => {
            found.push(bytes.iter().copied().filter(|byte| *byte != 0).collect());
            found.push(bytes.clone());
        }
        Object::Array(items) => items.iter().for_each(|item| strings(item, found)),
        Object::Dictionary(dict) => dict.iter().for_each(|(_, value)| strings(value, found)),
        Object::Stream(stream) => stream
            .dict
            .iter()
            .for_each(|(_, value)| strings(value, found)),
        _ => {}
    }
}

impl Saved {
    fn read(path: &Path) -> Self {
        let mut readable = vec![std::fs::read(path).unwrap()];
        let document = lopdf::Document::load(path).unwrap();
        for object in document.objects.values() {
            strings(object, &mut readable);
            if let Object::Stream(stream) = object {
                let data = stream.get_plain_content().unwrap();
                // Letters shown in pieces, "[(SEC) -20 (RET)] TJ".
                let mut joined = Vec::new();
                let mut inside = false;
                for byte in &data {
                    match byte {
                        b'(' => inside = true,
                        b')' => inside = false,
                        byte if inside => joined.push(*byte),
                        _ => {}
                    }
                }
                readable.extend([data, joined]);
            }
        }
        let opened = PdfiumEngine.open(path).unwrap();
        let text = (0..opened.page_count().unwrap())
            .map(|page| {
                let text = opened.display(page).unwrap().text().unwrap();
                let chars = text.lines.iter().flat_map(|line| &line.chars);
                chars.map(|char| char.character).collect()
            })
            .collect();
        Self {
            document,
            readable,
            text,
        }
    }

    fn holds(&self, words: &str) -> bool {
        self.readable.iter().any(|bytes| {
            bytes
                .windows(words.len())
                .any(|window| window == words.as_bytes())
        })
    }

    #[track_caller]
    fn assert_gone(&self, words: &[&str]) {
        let left: Vec<_> = words.iter().filter(|words| self.holds(words)).collect();
        assert!(left.is_empty(), "still in the file: {left:?}");
        assert!(!self.holds("PrevRedact"), "a tag was left behind");
    }

    #[track_caller]
    fn assert_kept(&self, words: &[&str]) {
        let lost: Vec<_> = words.iter().filter(|words| !self.holds(words)).collect();
        assert!(lost.is_empty(), "lost: {lost:?}");
        assert!(!self.holds("PrevRedact"), "a tag was left behind");
    }

    fn page(&self, index: usize) -> &Dictionary {
        let page = self.document.page_iter().nth(index).unwrap();
        self.document.get_dictionary(page).unwrap()
    }

    /// What `dict` has under `key`, wherever it is.
    fn entry<'a>(&'a self, dict: &'a Dictionary, key: &str) -> &'a Object {
        dict.get_deref(key.as_bytes(), &self.document).unwrap()
    }

    fn dict<'a>(&'a self, dict: &'a Dictionary, key: &str) -> &'a Dictionary {
        self.entry(dict, key).as_dict().unwrap()
    }

    /// How many items the array under `key` has.
    fn count(&self, dict: &Dictionary, key: &str) -> usize {
        self.entry(dict, key).as_array().unwrap().len()
    }
}

fn object(source: &str) -> Vec<u8> {
    source.as_bytes().to_vec()
}

const FONT: &str = "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>";

/// Two pages of which only the first shows anything of note. `page` is
/// added to the first page's dictionary and `catalog` to the catalog, and
/// both pages name `resources` through one shared object. The objects in
/// `more` are numbered from 10.
fn fixture(
    content: &str,
    resources: &str,
    page: &str,
    catalog: &str,
    second: &str,
    more: Vec<Vec<u8>>,
) -> Vec<u8> {
    let mut objects = vec![
        object(&format!("<< /Type /Catalog /Pages 2 0 R {catalog} >>")),
        object("<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>"),
        object(&format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 5 0 R \
/Resources 7 0 R {page} >>"
        )),
        object(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 6 0 R \
/Resources 7 0 R >>",
        ),
        stream_object("", content.as_bytes()),
        stream_object("", second.as_bytes()),
        object(&format!("<< /Font << /F 8 0 R >> {resources} >>")),
        object(FONT),
        object("null"),
    ];
    objects.extend(more);
    assemble_pdf(&objects)
}

const MARK: [f32; 4] = [50.0, 300.0, 560.0, 720.0];
const FORM: &str = "/Type /XObject /Subtype /Form /BBox [0 0 612 792] \
/Resources << /Font << /F 8 0 R >> >>";
const STAYS: &str = "BT /F 14 Tf 72 100 Td (This stays) Tj ET";
const NOTHING: &str = "BT /F 14 Tf 72 100 Td (Second page) Tj ET";

#[test]
fn drawings_and_images_another_page_only_names_are_erased() {
    // Half the image is under the mark, the half with the words.
    let mut pixels = b"QPIXELS".repeat(60);
    pixels.truncate(216);
    pixels.resize(432, 200);
    let image = "/Type /XObject /Subtype /Image /Width 12 /Height 12 \
/ColorSpace /DeviceRGB /BitsPerComponent 8";
    let tile = "/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 80 20] \
/XStep 80 /YStep 20 /Resources << /Font << /F 8 0 R >> >>";
    let pdf = fixture(
        &format!(
            "/Fm Do q 100 0 0 100 300 250 cm /Im Do Q \
q /Pattern cs /T scn 300 500 100 100 re f Q {STAYS}"
        ),
        "/XObject << /Fm 10 0 R /Im 12 0 R >> /Pattern << /T 13 0 R >>",
        "/Thumb 14 0 R /PieceInfo << /App << /Private (QPRIVATE) >> >>",
        "",
        NOTHING,
        vec![
            stream_object(
                "/Type /XObject /Subtype /Form /BBox [0 0 612 792] /Resources << \
/Font << /F 8 0 R >> /XObject << /N 11 0 R >> >>",
                b"BT /F 14 Tf 72 600 Td (QFORM) Tj ET /N Do",
            ),
            stream_object(FORM, b"BT /F 14 Tf 72 580 Td (QNESTED) Tj ET"),
            stream_object(image, &pixels),
            stream_object(tile, b"BT /F 12 Tf 2 5 Td (QTILE) Tj ET"),
            stream_object("/Width 7 /Height 1 /BitsPerComponent 8", b"QTHUMB7"),
        ],
    );
    let saved = redact(&pdf, &[MARK]);
    saved.assert_gone(&[
        "QFORM", "QNESTED", "QPIXELS", "QTILE", "QPRIVATE", "QTHUMB7",
    ]);
    saved.assert_kept(&["This stays", "Second page"]);
}

#[test]
fn drawings_another_page_shows_stay_there() {
    let pdf = fixture(
        &format!("/Fm Do {STAYS}"),
        "/XObject << /Fm 10 0 R >>",
        "",
        "",
        "/Fm Do",
        vec![stream_object(
            FORM,
            b"BT /F 14 Tf 72 600 Td (LETTERHEAD) Tj ET",
        )],
    );
    let saved = redact(&pdf, &[MARK]);
    assert!(!saved.text[0].contains("LETTERHEAD"));
    assert!(saved.text[1].contains("LETTERHEAD"));
}

/// `SPOKEN` is what screen readers say for `words` in marked content.
#[test]
fn spoken_text_goes_with_the_words_it_stands_for() {
    let line = |y: i32, properties: &str, words: &str| {
        format!("/Span {properties} BDC BT /F 14 Tf 72 {y} Td ({words}) Tj ET EMC\n")
    };
    let content = [
        line(540, "<</ActualText (QINLINE)>>", "words"),
        line(520, "/P1", "words"),
        line(500, "/P2", "words"),
        line(480, "<</MCID 0>>", "words"),
        // One word of the line is under a mark.
        line(200, "<</ActualText (QPARTLY) /MCID 1>>", "some words here"),
        line(180, "<</ActualText (KINLINE) /MCID 2>>", "other words"),
        line(160, "/P3", "other words"),
        // A picture partly under the mark, and a drawing.
        "/Figure <</MCID 3>> BDC q 100 0 0 100 300 250 cm /Im Do Q EMC\n".into(),
        "/Figure <</MCID 4>> BDC 300 20 50 50 re f EMC\n".into(),
        "/Figure <</MCID 5>> BDC 100 250 m 200 350 l S EMC\n".into(),
    ]
    .concat();
    let element = |mcid: &str, words: &str| {
        object(&format!(
            "<< /Type /StructElem /S /P /P 14 0 R /Pg 3 0 R /K {mcid} \
/ActualText ({words}ACTUAL) /Alt ({words}ALT) /E ({words}LONG) /T ({words}TITLE) >>"
        ))
    };
    let pdf = fixture(
        &content,
        "/XObject << /Im 12 0 R >> \
/Properties << /P1 10 0 R /P2 << /ActualText (QDIRECT) >> /P3 11 0 R >>",
        "/StructParents 0",
        "/StructTreeRoot 13 0 R /MarkInfo << /Marked true >>",
        NOTHING,
        vec![
            object("<< /ActualText <FEFF0051004E0041004D00450044> >>"),
            object("<< /ActualText (KNAMED) >>"),
            stream_object(
                "/Type /XObject /Subtype /Image /Width 2 /Height 2 \
/ColorSpace /DeviceGray /BitsPerComponent 8",
                &[0, 80, 160, 240],
            ),
            object("<< /Type /StructTreeRoot /K [14 0 R 20 0 R] >>"),
            object(
                "<< /Type /StructElem /S /Sect /P 13 0 R /Alt (QSECTION) \
/K [15 0 R 16 0 R 17 0 R 18 0 R 19 0 R 21 0 R] >>",
            ),
            element("0", "Q0"),
            element("[1]", "Q1"),
            element("<< /Type /MCR /Pg 3 0 R /MCID 2 >>", "K2"),
            element("3", "Q3"),
            element("4", "K4"),
            // The same number on the other page is not the same content.
            object("<< /Type /StructElem /S /P /P 13 0 R /Pg 4 0 R /K 0 /Alt (KOTHER) >>"),
            element("5", "Q5"),
        ],
    );
    let saved = redact(&pdf, &[MARK, [72.0, 195.0, 104.0, 215.0]]);
    saved.assert_gone(&[
        "QINLINE", "QNAMED", "QDIRECT", "QPARTLY", "QSECTION", "Q0", "Q1", "Q3", "Q5",
    ]);
    saved.assert_kept(&[
        "KINLINE",
        "KNAMED",
        "K2ACTUAL",
        "K2ALT",
        "K2LONG",
        "K2TITLE",
        "K4ALT",
        "KOTHER",
        "words here",
    ]);
}

#[test]
fn spoken_text_of_a_drawing_goes_only_where_it_is_covered() {
    // The drawing appears twice, under the mark and below it.
    let pdf = fixture(
        &format!("q 1 0 0 1 0 500 cm /Fm Do Q /Fm Do {STAYS}"),
        "/XObject << /Fm 10 0 R >>",
        "",
        "/StructTreeRoot 11 0 R",
        NOTHING,
        vec![
            stream_object(
                &format!("{FORM} /StructParents 1 /PieceInfo << /A (QPRIVATE) >>"),
                b"/P <</MCID 0>> BDC BT /F 14 Tf 72 50 Td (first) Tj ET EMC \
/P <</MCID 1 /ActualText (SAID)>> BDC BT /F 14 Tf 72 250 Td (second) Tj ET EMC",
            ),
            object("<< /Type /StructTreeRoot /K [12 0 R 13 0 R] >>"),
            object(
                "<< /Type /StructElem /S /P /P 11 0 R /Pg 3 0 R /Alt (QFIRST) \
/K << /Type /MCR /Stm 10 0 R /MCID 0 >> >>",
            ),
            object(
                "<< /Type /StructElem /S /P /P 11 0 R /Pg 3 0 R /Alt (KSECOND) \
/K << /Type /MCR /Stm 10 0 R /MCID 1 >> >>",
            ),
        ],
    );
    let saved = redact(&pdf, &[[50.0, 540.0, 560.0, 570.0]]);
    saved.assert_gone(&["QFIRST", "QPRIVATE"]);
    saved.assert_kept(&["KSECOND", "SAID", "first", "second"]);
    // The elements point at a drawing that is on the page.
    let root = saved.dict(saved.document.catalog().unwrap(), "StructTreeRoot");
    let elements = saved.entry(root, "K").as_array().unwrap();
    let second = elements[1].as_reference().unwrap();
    let second = saved.document.get_dictionary(second).unwrap();
    let drawing = saved.entry(saved.dict(second, "K"), "Stm");
    assert!(drawing.as_stream().is_ok());
}

fn annotation(subtype: &str, rect: &str, rest: &str) -> Vec<u8> {
    object(&format!(
        "<< /Type /Annot /Subtype /{subtype} /Rect [{rect}] {rest} >>"
    ))
}

#[test]
fn notes_and_links_under_a_mark_are_erased() {
    let pdf = fixture(
        STAYS,
        "",
        "/Annots [10 0 R 11 0 R 12 0 R 13 0 R 14 0 R 15 0 R 16 0 R 17 0 R]",
        "/StructTreeRoot 18 0 R",
        NOTHING,
        vec![
            // Highlighted text, with a pop-up window and a reply.
            annotation(
                "Highlight",
                "72 430 200 450",
                "/QuadPoints [72 450 200 450 72 430 200 430] /Contents (QHIGHLIGHT) /Popup 11 0 R",
            ),
            annotation(
                "Popup",
                "300 100 400 200",
                "/Parent 10 0 R /Contents (QPOPUP)",
            ),
            annotation("Text", "20 100 40 120", "/IRT 10 0 R /Contents (QREPLY)"),
            annotation("Text", "72 400 92 420", "/Contents (QNOTE)"),
            annotation(
                "Link",
                "72 380 200 395",
                "/A << /S /URI /URI (https://example.com/QLINK) >>",
            ),
            // A frame around half the page can still be seen, its note not.
            annotation(
                "Square",
                "40 200 580 740",
                "/Contents (QFRAME) /Subj (Rectangle)",
            ),
            annotation("Text", "72 150 92 170", "/Contents (KNOTE)"),
            // Only its edge is at the mark's.
            annotation("Text", "72 280.5 92 300.5", "/Contents (KNEXT)"),
            object("<< /Type /StructTreeRoot /K [19 0 R] >>"),
            object(
                "<< /Type /StructElem /S /Link /P 18 0 R /Pg 3 0 R /Alt (QSPOKEN) \
/K << /Type /OBJR /Obj 14 0 R >> >>",
            ),
        ],
    );
    let saved = redact(&pdf, &[MARK]);
    saved.assert_gone(&[
        "QHIGHLIGHT",
        "QPOPUP",
        "QREPLY",
        "QNOTE",
        "QLINK",
        "QFRAME",
        "QSPOKEN",
    ]);
    saved.assert_kept(&["KNOTE", "KNEXT", "Rectangle", "This stays"]);
    assert_eq!(saved.count(saved.page(0), "Annots"), 3);
}

#[test]
fn form_values_under_a_mark_are_erased() {
    let look = |words: &str| {
        stream_object(
            FORM,
            format!("/Tx BMC BT /F 12 Tf 2 5 Td ({words}) Tj ET EMC").as_bytes(),
        )
    };
    let pdf = fixture(
        STAYS,
        "",
        "/Annots [10 0 R 12 0 R 14 0 R 16 0 R 18 0 R]",
        "/AcroForm << /Fields [10 0 R 12 0 R 13 0 R 15 0 R] /CO [10 0 R] /DR 7 0 R \
/DA (/F 12 Tf 0 g) /XFA 19 0 R >>",
        NOTHING,
        vec![
            annotation(
                "Widget",
                "72 360 272 380",
                "/FT /Tx /T (QNAME) /TU (QTIP) /V (QVALUE) /DV (QDEFAULT) /AP << /N 11 0 R >>",
            ),
            look("QVALUE"),
            annotation("Widget", "72 160 272 180", "/FT /Tx /T (KNAME) /V (KVALUE)"),
            // Its other box is below the mark and shows the value.
            object("<< /FT /Tx /T (KBOTH) /V (KTWICE) /Kids [14 0 R 18 0 R] >>"),
            annotation("Widget", "72 330 272 350", "/Parent 13 0 R"),
            // Its other box is hidden.
            object("<< /FT /Tx /T (QBOTH) /V (QTWICE) /Kids [16 0 R 17 0 R] >>"),
            annotation("Widget", "72 310 272 325", "/Parent 15 0 R"),
            annotation("Widget", "72 130 272 150", "/Parent 15 0 R /F 2"),
            annotation("Widget", "72 200 272 220", "/Parent 13 0 R"),
            stream_object("", b"<data><name>QXFA</name></data>"),
        ],
    );
    let saved = redact(&pdf, &[MARK]);
    saved.assert_gone(&[
        "QNAME", "QTIP", "QVALUE", "QDEFAULT", "QBOTH", "QTWICE", "QXFA",
    ]);
    saved.assert_kept(&["KNAME", "KVALUE", "KBOTH", "KTWICE"]);
    let form = saved.dict(saved.document.catalog().unwrap(), "AcroForm");
    assert_eq!(saved.count(form, "Fields"), 2);
    assert_eq!(saved.count(form, "CO"), 0);
    assert_eq!(saved.count(saved.page(0), "Annots"), 2);
}

fn pattern(bounds: &str, step: (i32, i32), content: &str) -> Vec<u8> {
    stream_object(
        &format!(
            "/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 /BBox [{bounds}] \
/XStep {} /YStep {} /Matrix [2 0 0 2 100 200] /Resources << /Font << /F 8 0 R >> >>",
            step.0, step.1
        ),
        content.as_bytes(),
    )
}

/// The content of the page's pattern `name`.
fn tile(saved: &Saved, name: &str) -> String {
    let patterns = saved.dict(saved.dict(saved.page(0), "Resources"), "Pattern");
    let pattern = saved.entry(patterns, name).as_stream().unwrap();
    String::from_utf8(pattern.get_plain_content().unwrap()).unwrap()
}

#[test]
fn patterns_lose_what_is_under_a_mark() {
    let pdf = fixture(
        // Each is painted into a box that is only partly under the mark.
        "/Pattern cs /Once scn 100 200 400 400 re f \
/Hatch scn 100 200 400 400 re f \
/Below scn 100 200 400 80 re f",
        "/Pattern << /Once 10 0 R /Hatch 11 0 R /Below 12 0 R >>",
        "",
        "",
        NOTHING,
        vec![
            // One tile fills the box. (x, y) is (100 + 2x, 200 + 2y) on the
            // page, so the mark's lower edge is at 50.
            pattern(
                "0 0 200 200",
                (200, 200),
                "BT /F 12 Tf 10 100 Td (QTILE) Tj ET BT /F 12 Tf 10 10 Td (KTILE) Tj ET \
10 120 20 20 re f",
            ),
            pattern("0 0 10 10", (10, 10), "0 0 m 10 10 l S"),
            pattern(
                "0 0 200 200",
                (200, 200),
                "BT /F 12 Tf 10 100 Td (KAWAY) Tj ET",
            ),
        ],
    );
    let saved = redact(&pdf, &[[50.0, 300.0, 560.0, 720.0]]);
    saved.assert_gone(&["QTILE"]);
    saved.assert_kept(&["KTILE", "KAWAY"]);
    assert!(!tile(&saved, "Once").contains("10 120 20 20 re"));
    assert!(tile(&saved, "Hatch").contains("10 10 l"));
}

#[test]
fn soft_masks_lose_what_is_under_a_mark() {
    let pdf = fixture(
        "q 1 0 0 1 0 100 cm /Masked gs 0 g 0 0 612 600 re f Q",
        "/ExtGState << /Masked << /SMask << /S /Luminosity /G 10 0 R >> >> >>",
        "",
        "",
        NOTHING,
        vec![stream_object(
            &format!("{FORM} /Group << /S /Transparency /CS /DeviceGray >>"),
            b"1 g BT /F 14 Tf 72 300 Td (QMASK) Tj ET BT /F 14 Tf 72 50 Td (KMASK) Tj ET",
        )],
    );
    let saved = redact(&pdf, &[MARK]);
    saved.assert_gone(&["QMASK"]);
    saved.assert_kept(&["KMASK"]);
}
