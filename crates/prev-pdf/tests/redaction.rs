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
    fixture_in(FONT, content, resources, page, catalog, second, more)
}

/// The same with a font of its own.
fn fixture_in(
    font: &str,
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
        object(font),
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

// What the file still says about the letters that were removed. The tests
// redact two files that differ only in the words under the mark, and must
// not be able to tell which was which.

/// How wide text of size 14 is in Helvetica.
fn width(words: &str) -> f64 {
    let each = |letter: char| match letter {
        'i' | 'l' | 'j' => 222.0,
        ' ' | 't' | 'f' | ':' => 278.0,
        'r' => 333.0,
        'c' | 'k' | 's' | 'v' | 'x' | 'y' | 'z' => 500.0,
        'w' | 'N' => 722.0,
        'm' => 833.0,
        'K' => 667.0,
        _ => 556.0,
    };
    words.chars().map(each).sum::<f64>() * 0.014
}

/// Everything in the file, in a form to compare.
fn everything(saved: &Saved) -> String {
    let mut all = String::new();
    for (id, object) in &saved.document.objects {
        all += &format!("{id:?}: ");
        match object {
            Object::Stream(stream) => {
                let mut dict = stream.dict.clone();
                dict.remove(b"Length");
                let data = stream.get_plain_content().unwrap();
                all += &format!("{dict:?}\n{}\n", String::from_utf8_lossy(&data));
            }
            other => all += &format!("{other:?}\n"),
        }
    }
    all
}

/// The ways programs lay out a line of text, each word or letter by itself.
const LAYOUTS: [&str; 12] = [
    "whole",
    "kerned",
    "placed",
    "moved",
    "lines",
    "nested",
    "forms",
    "clipped",
    "spaced",
    "stretched",
    "tagged",
    "words",
];

/// `line` from (72, 600) in Helvetica of size 14, and the forms it needs.
fn laid_out(line: &str, layout: &str) -> (String, Vec<Vec<u8>>) {
    let mut out = String::new();
    let mut forms = Vec::new();
    let mut x = 72.0;
    let pieces: Vec<String> = match layout {
        "words" | "forms" | "clipped" | "stretched" => {
            line.split_inclusive(' ').map(str::to_owned).collect()
        }
        _ => line.chars().map(String::from).collect(),
    };
    match layout {
        "whole" => return (format!("BT /F 14 Tf 72 600 Td ({line}) Tj ET"), forms),
        "kerned" => {
            let letters: String = pieces.iter().map(|piece| format!("({piece}) 9 ")).collect();
            return (format!("BT /F 14 Tf 72 600 Td [{letters}] TJ ET"), forms);
        }
        "placed" | "moved" | "lines" | "spaced" | "tagged" => out += "BT /F 14 Tf 72 600 Td\n",
        _ => {}
    }
    let mut before = 0.0;
    for piece in &pieces {
        let wide = width(piece);
        out += &match layout {
            "placed" => format!("1 0 0 1 {x} 600 Tm ({piece}) Tj\n"),
            "moved" => format!("{before} 0 Td ({piece}) Tj\n"),
            // Each on a line of its own that is no lower.
            "lines" => format!("{before} 0 TD 0 TL ({piece}) '\n"),
            "spaced" => format!("{} Tc ({piece}) Tj\n", wide / 100.0),
            "tagged" => format!("/Span <</W {wide}>> BDC {wide} w ({piece}) Tj EMC\n"),
            "nested" => format!("q 1 0 0 1 {x} 600 cm BT /F 14 Tf 0 0 Td ({piece}) Tj ET Q\n"),
            "clipped" => format!(
                "q {x} 595 {wide} 20 re W n BT /F 14 Tf 1 0 0 1 {x} 600 Tm ({piece}) Tj ET Q\n"
            ),
            // As over a scan, where each word is made to fit the picture.
            "stretched" => format!(
                "BT 3 Tr /F 14 Tf {} Tz 1 0 0 1 {x} 600 Tm ({piece}) Tj ET\n",
                100.0 + wide / 100.0
            ),
            "words" => format!("BT /F 14 Tf 1 0 0 1 {x} 600 Tm ({piece}) Tj ET\n"),
            "forms" => {
                let number = 10 + forms.len();
                forms.push(stream_object(
                    &format!(
                        "/Type /XObject /Subtype /Form /BBox [0 -5 {wide} 15] \
/Resources << /Font << /F 8 0 R >> >>"
                    ),
                    format!("BT /F 14 Tf ({piece}) Tj ET").as_bytes(),
                ));
                format!("q 1 0 0 1 {x} 600 cm /W{number} Do Q\n")
            }
            other => panic!("no layout {other}"),
        };
        x += wide;
        before = wide;
    }
    if out.starts_with("BT /F 14 Tf 72 600 Td\n") {
        out += "ET";
    }
    (out, forms)
}

/// Redacts `secret` between `before` and `after`, marked as wide as it is.
fn redact_line(before: &str, secret: &str, after: &str, layout: &str) -> Saved {
    let (line, forms) = laid_out(&format!("{before}{secret}{after}"), layout);
    let names: String = (10..10 + forms.len())
        .map(|number| format!("/W{number} {number} 0 R "))
        .collect();
    let pdf = fixture(
        &format!("q {line} Q\n{STAYS}"),
        &format!("/XObject << {names} >>"),
        "",
        "",
        NOTHING,
        forms,
    );
    let from = 72.0 + width(before);
    let to = from + width(secret);
    redact(&pdf, &[[from as f32, 596.0, to as f32, 612.0]])
}

#[test]
fn a_gap_does_not_tell_the_letters_that_were_in_it() {
    for layout in LAYOUTS {
        // The same letters in another order, so only the whole is as wide.
        let one = redact_line("Kept text ", "secret willow", " and more", layout);
        let other = redact_line("Kept text ", "willow secret", " and more", layout);
        assert!(!one.text[0].contains("willow"), "{layout}");
        for words in ["Kept text", "and more", "This stays"] {
            assert!(one.text[0].contains(words), "{layout}: {:?}", one.text[0]);
        }
        assert_eq!(everything(&one), everything(&other), "{layout}");
        // None of its letters' widths, in order or not, are in the content.
        let content = everything(&one);
        for letter in ["s", "e", "c", "r", "w", "secret", "willow", "secret "] {
            let end = 72.0 + width("Kept text ") + width(letter);
            let end = format!("{end:.2}");
            assert!(!content.contains(&end), "{layout}: {letter} ends at {end}");
        }
    }
}

#[test]
fn the_end_of_a_line_does_not_tell_how_long_it_was() {
    for layout in LAYOUTS {
        // Not as wide as each other, with a space left after each.
        let one = redact_line("Name: ", "anna milner", " ", layout);
        let other = redact_line("Name: ", "greta moss", " ", layout);
        assert!((width("anna milner") - width("greta moss")).abs() > 1.0);
        assert!(one.text[0].contains("Name:"), "{layout}");
        assert_eq!(everything(&one), everything(&other), "{layout}");
    }
}

#[test]
fn text_beside_a_mark_stays_where_it_was() {
    let place = |saved: &[u8]| {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("fixture.pdf");
        std::fs::write(&path, saved).unwrap();
        let opened = PdfiumEngine.open(&path).unwrap();
        let text = opened.display(0).unwrap().text().unwrap();
        let chars = text.lines.iter().flat_map(|line| &line.chars);
        let places: Vec<(char, f32, f32)> = chars
            .filter(|char| char.character == 'd' || char.character == 'm' || char.character == 'x')
            .map(|char| (char.character, char.quad.bounds().x0, char.quad.bounds().y1))
            .collect();
        places
    };
    for layout in LAYOUTS {
        let (line, forms) = laid_out("Kept text secret willow and more", layout);
        let names: String = (10..10 + forms.len())
            .map(|number| format!("/W{number} {number} 0 R "))
            .collect();
        let resources = format!("/XObject << {names} >>");
        let pdf = fixture(&line, &resources, "", "", NOTHING, forms);
        let saved = redact_line("Kept text ", "secret willow", " and more", layout);
        let (before, after) = (place(&pdf), place(&saved.readable[0]));
        assert_eq!(before.len(), 3, "{layout}");
        assert_eq!(after.len(), 3, "{layout}");
        for (before, after) in before.iter().zip(&after) {
            assert_eq!(before.0, after.0, "{layout}");
            let (x, y) = (before.1 - after.1, before.2 - after.2);
            assert!(
                x.abs() < 0.01 && y.abs() < 0.01,
                "{layout}: {before:?} {after:?}"
            );
        }
    }
}

/// Where the black boxes of the first page begin and end.
fn black(saved: &Saved) -> Vec<(f64, f64)> {
    let contents = saved.entry(saved.page(0), "Contents").as_array().unwrap();
    let last = contents.last().unwrap().as_reference().unwrap();
    let last = saved.document.get_object(last).unwrap();
    let data = last.as_stream().unwrap().get_plain_content().unwrap();
    let boxes = String::from_utf8(data).unwrap();
    let boxes = boxes.lines().filter_map(|line| line.strip_suffix(" re f"));
    boxes
        .map(|line| {
            let values: Vec<f64> = line
                .split(' ')
                .map(|value| value.parse().unwrap())
                .collect();
            (values[0], values[0] + values[2])
        })
        .collect()
}

#[test]
fn black_boxes_grow_only_where_they_would_tell_something() {
    let text = |lines: &[(f64, f64, &str)]| -> String {
        let line =
            |(x, y, words): &(f64, f64, &str)| format!("BT /F 14 Tf {x} {y} Td ({words}) Tj ET\n");
        lines.iter().map(line).collect()
    };
    let redact = |content: &str, x0: f64, x1: f64| {
        let pdf = fixture(content, "", "", "", NOTHING, Vec::new());
        black(&redact(&pdf, &[[x0 as f32, 596.0, x1 as f32, 612.0]]))[0]
    };
    let end = 101.0 + width("secret");
    let near = |one: (f64, f64), other: (f64, f64)| {
        (one.0 - other.0).abs() < 0.01 && (one.1 - other.1).abs() < 0.01
    };
    // Alone, both sides go to the next step of half its height.
    let alone = text(&[(101.0, 600.0, "secret")]);
    let found = redact(&alone, 101.0, end);
    assert!(near(found, (96.0, 144.0)), "{found:?}");
    // Drawn by hand, with room around the word.
    let found = redact(&alone, 90.0, 170.0);
    assert!(near(found, (90.0, 170.0)), "{found:?}");
    // Below another line, it begins where that does.
    let below = text(&[(101.0, 600.0, "secret"), (101.0, 620.0, "a line")]);
    let found = redact(&below, 101.0, end);
    assert!(near(found, (101.0, 144.0)), "{found:?}");
    // Between other words.
    let between = text(&[(101.0 - width("a "), 600.0, "a secret word")]);
    let found = redact(&between, 101.0, end);
    assert!(near(found, (101.0, end)), "{found:?}");
}

/// Digits are all as wide as each other in it.
const ROBOTO: &[u8] = include_bytes!("../../../site/RobotoFlex.ttf");

/// A page that shows `before`, `secret` and `after`, each on a line, in an
/// embedded font, and the first of them on the second page too. It is a font
/// of up to 256 letters or, when `is_large`, one of many.
fn embedded(before: &str, secret: &str, after: &str, is_large: bool) -> Vec<u8> {
    use skrifa::MetadataProvider;
    let font = skrifa::FontRef::new(ROBOTO).unwrap();
    let glyph = |letter: char| font.charmap().map(letter).unwrap();
    let metrics = font.glyph_metrics(
        skrifa::instance::Size::new(1000.0),
        skrifa::instance::LocationRef::default(),
    );
    let wide = |letter: char| metrics.advance_width(glyph(letter)).unwrap().round();
    let shown = |words: &str| -> String {
        match is_large {
            true => {
                let codes = words
                    .chars()
                    .map(|letter| format!("{:04x}", glyph(letter).to_u32()));
                format!("<{}>", codes.collect::<String>())
            }
            false => format!("({words})"),
        }
    };
    let line = |y: i32, words: &str| format!("BT /F 14 Tf 72 {y} Td {} Tj ET\n", shown(words));
    let content = line(650, before) + &line(600, secret) + &line(200, after);
    let mut letters: Vec<char> = [before, secret, after].concat().chars().collect();
    letters.sort_unstable();
    letters.dedup();
    let length = if is_large { 4 } else { 2 };
    let code = |letter: char| match is_large {
        true => glyph(letter).to_u32(),
        false => letter as u32,
    };
    let map: String = letters
        .iter()
        .map(|letter| format!("<{:0length$X}> <{:04X}>\n", code(*letter), *letter as u32))
        .collect();
    let map = format!(
        "begincmap 1 begincodespacerange <{}> <{}> endcodespacerange\n\
{} beginbfchar\n{map}endbfchar\nendcmap",
        "0".repeat(length),
        "F".repeat(length),
        letters.len()
    );
    let widths: String = match is_large {
        true => {
            let one = |letter: &char| format!("{} [{}] ", code(*letter), wide(*letter));
            letters.iter().map(one).collect()
        }
        false => ('!'..='z')
            .map(|letter| format!("{} ", wide(letter)))
            .collect(),
    };
    let font = match is_large {
        true => "<< /Type /Font /Subtype /Type0 /BaseFont /ABCDEF+Roboto /Encoding /Identity-H \
/DescendantFonts [14 0 R] /ToUnicode 13 0 R >>"
            .to_owned(),
        false => format!(
            "<< /Type /Font /Subtype /TrueType /BaseFont /ABCDEF+Roboto /FirstChar 33 \
/LastChar 122 /Widths [{widths}] /Encoding /WinAnsiEncoding /FontDescriptor 11 0 R \
/ToUnicode 13 0 R >>"
        ),
    };
    fixture_in(
        &font,
        &content,
        "",
        "",
        "",
        &line(600, before),
        vec![
            object("null"),
            object(
                "<< /Type /FontDescriptor /FontName /ABCDEF+Roboto /Flags 32 /Ascent 900 \
/Descent -200 /CapHeight 700 /ItalicAngle 0 /StemV 80 /FontBBox [0 -200 1000 900] \
/FontFile2 12 0 R /CIDSet 15 0 R >>",
            ),
            stream_object(&format!("/Length1 {}", ROBOTO.len()), ROBOTO),
            stream_object("", map.as_bytes()),
            object(&format!(
                "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /ABCDEF+Roboto /CIDSystemInfo \
<< /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor 11 0 R \
/CIDToGIDMap /Identity /W [{widths}] >>"
            )),
            stream_object("", b"QSET"),
        ],
    )
}

#[test]
fn an_embedded_font_does_not_tell_which_letters_are_gone() {
    use skrifa::MetadataProvider;
    for is_large in [false, true] {
        let redact = |secret: &str| {
            let pdf = embedded("Account 80", secret, "Total 8", is_large);
            redact(&pdf, &[[60.0, 590.0, 400.0, 620.0]])
        };
        let one = redact("135-792");
        assert!(one.text[0].contains("Account 80") && one.text[0].contains("Total 8"));
        assert!(one.text[1].contains("Account 80"));
        assert!(!one.text[0].contains('9'));
        // The same length in other digits leaves the same file.
        assert_eq!(
            everything(&one),
            everything(&redact("641-357")),
            "{is_large}"
        );
        one.assert_gone(&["QSET"]);

        // No other letter is left in the font.
        let programs = one.document.objects.values().filter_map(|object| {
            let stream = object.as_stream().ok()?;
            let data = stream.get_plain_content().ok()?;
            data.starts_with(&[0, 1, 0, 0]).then_some(data)
        });
        let programs: Vec<Vec<u8>> = programs.collect();
        assert_eq!(programs.len(), 1);
        let font = skrifa::FontRef::new(&programs[0]).unwrap();
        let before = skrifa::FontRef::new(ROBOTO).unwrap();
        let drawn = |letter: char| {
            let glyph = before.charmap().map(letter).unwrap();
            let outline = font.outline_glyphs().get(glyph).unwrap();
            let mut pen = skrifa::outline::pen::SvgPen::new();
            outline
                .draw(skrifa::instance::Size::unscaled(), &mut pen)
                .unwrap();
            !pen.to_string().is_empty()
        };
        assert!("Acount80Tal".chars().all(drawn));
        assert!(!"1234567-9QZ".chars().any(drawn));
        assert!(font.charmap().map('8').is_some());
        assert!(
            "1234567-9"
                .chars()
                .all(|digit| font.charmap().map(digit).is_none())
        );
    }
}

#[test]
fn shapes_of_a_larger_drawing_go_one_by_one() {
    // Two letters drawn as one path, and an underline whose clip leaves
    // gaps for what hangs below the line.
    let content = "101 600 m 109 600 l 105 610 l h 105 602 2 2 re 301 600 m 309 600 l 305 610 l h f \
q 0 0 612 792 re 113 597 4 3 re 313 597 4 3 re W* n 100 598 300 1 re f Q";
    let pdf = fixture(content, "", "", "", NOTHING, Vec::new());
    let saved = redact(&pdf, &[[90.0, 590.0, 200.0, 620.0]]);
    saved.assert_gone(&["101 600", "105 610", "105 602", "113 597"]);
    saved.assert_kept(&[
        "301 600 m",
        "305 610 l",
        "313 597 4 3 re",
        "100 598 300 1 re",
    ]);
}
