//! The PDFium engine through the engine-neutral interface.

mod common;

use std::path::PathBuf;

use prev_pdf::annotation::{Annotation, Kind, new_id};
use prev_pdf::engine::{Document, Engine, Error, Kept, LinkTarget};
use prev_pdf::geometry::{PixelRect, Point, Quad, Rect, Size};
use prev_pdf::pdfium_engine::PdfiumEngine;

fn write_fixture(dir: &tempfile::TempDir, name: &str, bytes: &[u8]) -> PathBuf {
    let path = dir.path().join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

fn open_navigation() -> (tempfile::TempDir, Box<dyn Document>) {
    let dir = tempfile::tempdir().unwrap();
    let path = write_fixture(&dir, "navigation.pdf", &common::navigation_fixture());
    let document = PdfiumEngine.open(&path).unwrap();
    (dir, document)
}

fn close(actual: f32, expected: f32) -> bool {
    (actual - expected).abs() < 0.5
}

#[test]
fn page_geometry_labels_and_title() {
    let (_dir, document) = open_navigation();
    assert!(!document.needs_password());
    assert_eq!(document.page_count().unwrap(), 3);
    assert_eq!(document.page_size(0).unwrap(), Size::new(612.0, 792.0));
    assert_eq!(document.page_size(1).unwrap(), Size::new(842.0, 595.0));
    assert_eq!(
        document.page_size(2).unwrap(),
        Size::new(792.0, 612.0),
        "rotation applied"
    );
    let labels: Vec<_> = (0..3).map(|index| document.page_label(index)).collect();
    assert_eq!(
        labels,
        [Some("i".into()), Some("ii".into()), Some("1".into())]
    );
    assert_eq!(document.title().as_deref(), Some("Engine Fixture"));
    assert_eq!(document.page_size(3), Err(Error::PageOutOfRange(3)));
    let metadata = document.metadata();
    assert_eq!(metadata.title, "Engine Fixture");
    assert!(metadata.format.starts_with("PDF"), "{metadata:?}");
    assert!(metadata.author.is_empty());
}

#[test]
fn outline_with_targets() {
    let (_dir, document) = open_navigation();
    let outline = document.outline().unwrap();
    let titles: Vec<_> = outline.iter().map(|item| item.title.as_str()).collect();
    assert_eq!(titles, ["Chapter One", "Chapter Two"]);
    assert_eq!(outline[0].children[0].title, "Section 1.1");
    match &outline[0].target {
        Some(LinkTarget::Page {
            index: 0,
            point: Some(point),
        }) => assert!(close(point.y, 0.0), "{point:?}"),
        other => panic!("unexpected target {other:?}"),
    }
    assert!(matches!(
        outline[1].target,
        Some(LinkTarget::Page {
            index: 1,
            point: None
        })
    ));
    assert!(matches!(
        outline[0].children[0].target,
        Some(LinkTarget::Page { index: 2, .. })
    ));
}

#[test]
fn links_in_top_left_page_space() {
    let (_dir, document) = open_navigation();
    let links = document.links(0).unwrap();
    assert_eq!(links.len(), 2);
    let internal = links
        .iter()
        .find(|link| matches!(link.target, LinkTarget::Page { .. }))
        .unwrap();
    assert!(
        close(internal.bounds.y0, 72.0) && close(internal.bounds.y1, 102.0),
        "{:?}",
        internal.bounds
    );
    match internal.target {
        // XYZ top 400 on a 595 point tall page is 195 points from its top.
        LinkTarget::Page {
            index: 1,
            point: Some(Point { y, .. }),
        } => assert!(close(y, 195.0), "y = {y}"),
        ref other => panic!("unexpected target {other:?}"),
    }
    assert!(
        links
            .iter()
            .any(|link| link.target == LinkTarget::Uri("https://example.org/".into()))
    );
    assert!(document.links(1).unwrap().is_empty());
}

#[test]
fn tiles_match_the_full_page_render() {
    let (_dir, document) = open_navigation();
    let page = document.display(0).unwrap();
    let scale = 2.0;
    let full = page
        .render(
            scale,
            PixelRect {
                x: 0,
                y: 0,
                width: 1224,
                height: 1584,
            },
        )
        .unwrap();
    assert_eq!((full.width, full.height), (1224, 1584));
    assert_eq!(&full.pixels[..4], &[255, 255, 255, 255], "white background");
    let dark = full
        .pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| pixel[0] < 100)
        .count();
    assert!(dark > 1000, "text is drawn ({dark} dark pixels)");

    let tile_area = PixelRect {
        x: 128,
        y: 160,
        width: 256,
        height: 128,
    };
    let tile = page.render(scale, tile_area).unwrap();
    for row in 0..tile.height as usize {
        let tile_row = &tile.pixels[row * 256 * 4..(row + 1) * 256 * 4];
        let full_start = ((tile_area.y as usize + row) * 1224 + tile_area.x as usize) * 4;
        assert_eq!(
            tile_row,
            &full.pixels[full_start..full_start + 256 * 4],
            "row {row}"
        );
    }
}

#[test]
fn text_layout_selection_and_search() {
    let (_dir, document) = open_navigation();
    let page = document.display(0).unwrap();
    let text = page.text().unwrap();
    assert_eq!(text.lines.len(), 2);
    let all = text.select_all().unwrap();
    assert_eq!(text.text(all), "Hello world\nSecond line here");

    let first_line = text.lines[0].bounds;
    let second_line = text.lines[1].bounds;
    let selection = text
        .select(
            Point::new(first_line.x1 - 10.0, first_line.center().y),
            Point::new(second_line.x0 + 1.0, second_line.center().y),
        )
        .unwrap();
    assert_eq!(text.text(selection), "d\n");

    let hits = page.search("WORLD").unwrap();
    assert_eq!(hits.len(), 1);
    let hit = hits[0].bounds();
    assert!(
        first_line.contains(hit.center()),
        "hit {hit:?} inside {first_line:?}"
    );
    assert!(page.search("missing").unwrap().is_empty());
    assert!(page.search("  ").unwrap().is_empty());
}

#[test]
fn arabic_words_are_found_whole() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("arabic.pdf");
    let lines = ["موسم الزراعة في منتصف شباط", "من العام نحو الحديقة"];
    std::fs::write(&path, common::arabic_fixture(&lines)).unwrap();
    let document = PdfiumEngine.open(&path).unwrap();
    let page = document.display(0).unwrap();

    // Each word is found where it is on the page.
    for (row, line) in lines.iter().enumerate() {
        let mut right = 500.0;
        for word in line.split(' ') {
            let left = right - word.chars().count() as f32 * 10.0;
            let hits = page.search(word).unwrap();
            let hit = hits.last().map(Quad::bounds).expect(word);
            assert!(
                (hit.x0 - left).abs() < 0.5 && (hit.x1 - right).abs() < 0.5,
                "{word}: {hit:?}, not {left} to {right}"
            );
            let baseline = 92.0 + row as f32 * 40.0;
            assert!(hit.y0 < baseline && hit.y1 > baseline, "{word}: {hit:?}");
            assert_eq!(page.text().unwrap().snippet(&hit.into()).found, word);
            right = left - 5.0;
        }
        assert_eq!(page.search(line).unwrap().len(), 1, "{line}");
    }
    assert_eq!(page.search("الزِّراعة").unwrap().len(), 1, "vowel marks");
    // "العام نحو" has these two letters together, but in two words.
    assert_eq!(page.search("من").unwrap().len(), 2, "in منتصف and من");
    assert!(page.search("سمال").unwrap().is_empty());
}

#[test]
fn rotated_page_text_is_in_rotated_space() {
    let (_dir, document) = open_navigation();
    let page = document.display(2).unwrap();
    assert_eq!(page.size(), Size::new(792.0, 612.0));
    let text = page.text().unwrap();
    let bounds = text.lines[0].bounds;
    assert!(
        bounds.x0 >= 0.0 && bounds.x1 <= 792.0 && bounds.y0 >= 0.0 && bounds.y1 <= 612.0,
        "{bounds:?}"
    );
}

#[test]
fn encrypted_documents_need_a_password() {
    let bytes = common::encrypted(&common::navigation_fixture(), "secret", "owner");

    let dir = tempfile::tempdir().unwrap();
    let path = write_fixture(&dir, "locked.pdf", &bytes);
    let mut document = PdfiumEngine.open(&path).unwrap();
    assert!(document.needs_password());
    assert!(!document.authenticate("wrong"));
    assert!(document.authenticate("secret"));
    assert_eq!(document.page_count().unwrap(), 3);
}

#[test]
fn unreadable_files_fail_to_open() {
    let dir = tempfile::tempdir().unwrap();
    assert!(matches!(
        PdfiumEngine.open(&dir.path().join("missing.pdf")),
        Err(Error::Open(_))
    ));
    let garbage = write_fixture(&dir, "garbage.pdf", b"this is not a pdf");
    assert!(PdfiumEngine.open(&garbage).is_err());
}

#[test]
fn fast_page_sizes_match_loaded_pages() {
    let (_dir, document) = open_navigation();
    let slow: Vec<Size> = (0..3)
        .map(|index| document.page_size(index).unwrap())
        .collect();
    assert_eq!(document.page_sizes().unwrap(), slow);

    // With the render corpus present, check every page of every file too.
    let Some(corpus) = std::env::var_os("PREV_CORPUS").map(PathBuf::from) else {
        return;
    };
    for entry in std::fs::read_dir(corpus).unwrap() {
        let path = entry.unwrap().path();
        let document = PdfiumEngine.open(&path).unwrap();
        let fast = document.page_sizes().unwrap();
        for (index, size) in fast.iter().enumerate() {
            let loaded = document.page_size(index).unwrap();
            assert!(
                (size.width - loaded.width).abs() < 0.5
                    && (size.height - loaded.height).abs() < 0.5,
                "{} page {index}: {size:?} vs {loaded:?}",
                path.display()
            );
        }
    }
}

#[test]
fn a_damaged_or_shorter_file_does_not_pass_as_saved() {
    let engine = PdfiumEngine;
    let bytes = common::assemble_pdf(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>".to_vec(),
    ]);
    assert!(engine.opens(&bytes, None, 1));
    assert!(!engine.opens(&bytes, None, 2));
    assert!(!engine.opens(&bytes[..20], None, 1));
    assert!(!engine.opens(b"", None, 1));
}

#[test]
fn pictures_colored_boxes_and_highlights_keep_their_colors() {
    let picture = common::stream_object(
        "/Type /XObject /Subtype /Image /Width 2 /Height 2 /BitsPerComponent 8 /ColorSpace /DeviceRGB",
        &[200, 30, 40, 90, 60, 30, 20, 90, 200, 120, 130, 60],
    );
    // A line across white, as a scan or a signature.
    let mut line = vec![255; 100 * 100];
    line[4900..5000].fill(0);
    let drawing = common::stream_object(
        "/Type /XObject /Subtype /Image /Width 100 /Height 100 /BitsPerComponent 8 /ColorSpace /DeviceGray",
        &line,
    );
    let contents = "BT /F1 12 Tf 20 170 Td (Plain text) Tj ET
q 0 0 1 rg 20 120 60 20 re f Q
q 0 0 1 rg 20 115 60 1 re f Q
q 0.2 g 100 120 60 20 re f Q
q 40 0 0 40 20 60 cm /Picture Do Q
q 100 60 20 40 re W n 80 0 0 40 100 60 cm /Picture Do Q
q 40 0 0 40 140 60 cm /Drawing Do Q
q /Multiply gs 1 0.9 0 rg 20 20 m 80 20 l 85 25 80 30 80 30 c 20 30 l f Q";
    let pdf = common::assemble_pdf(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R /Resources << \
/Font << /F1 << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> >> \
/ExtGState << /Multiply << /BM /Multiply >> >> \
/XObject << /Picture 5 0 R /Drawing 6 0 R >> >> >>"
            .to_vec(),
        common::stream_object("", contents.as_bytes()),
        picture,
        drawing,
    ]);
    let dir = tempfile::tempdir().unwrap();
    let document = PdfiumEngine
        .open(&write_fixture(&dir, "colors.pdf", &pdf))
        .unwrap();
    let display = document.display(0).unwrap();
    let kept: Vec<_> = display
        .kept_areas()
        .iter()
        .map(|kept| {
            let rect = kept.rect;
            let corners = [rect.x0, rect.y0, rect.x1, rect.y1];
            (kept.kind, corners.map(|side| side.round() as i32))
        })
        .collect();
    assert_eq!(
        kept,
        [
            (Kept::Fill, [20, 60, 80, 80]),
            (Kept::Picture, [20, 100, 60, 140]),
            (Kept::Picture, [100, 100, 120, 140]),
            (Kept::Highlight, [20, 170, 85, 180]),
        ]
    );
}

/// Objects added to a damaged file that numbers one as high as it can go
/// do not take the place of the file's own.
#[test]
fn a_file_with_the_highest_object_number_keeps_its_pages() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("numbers.pdf");
    std::fs::write(
        &path,
        "%PDF-1.7\n1 0 obj <</Type /Catalog /Pages 2 0 R>>\nendobj\n\
         2 0 obj <</Type /Pages /Kids [3 0 R] /Count 1>>\nendobj\n\
         3 0 obj <</Type /Page /Parent 2 0 R /MediaBox [0 0 100 100]>>\nendobj\n\
         2147483647 0 obj <</Root 1 0 R>>\nendobj\n",
    )
    .unwrap();
    let mut document = PdfiumEngine.open(&path).unwrap();
    let square = Annotation::new(new_id(), Kind::Square, Rect::new(10.0, 10.0, 50.0, 50.0));
    document.add_annotation(0, &square, None).unwrap();
    std::fs::write(&path, document.save().unwrap()).unwrap();
    let document = PdfiumEngine.open(&path).unwrap();
    assert_eq!(document.page_count().unwrap(), 1);
    assert_eq!(document.annotations(0).unwrap().len(), 1);
}

/// A pattern repeated every thousandth of a point is drawn without PDFium
/// drawing each of its copies.
#[test]
fn a_crowded_pattern_draws_in_time() {
    let dir = tempfile::tempdir().unwrap();
    let path = write_fixture(
        &dir,
        "crowded.pdf",
        b"%PDF-1.7\n1 0 obj <</Type /Catalog /Pages 2 0 R>>\nendobj\n\
          2 0 obj <</Type /Pages /Kids [3 0 R] /Count 1>>\nendobj\n\
          3 0 obj <</Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
          /Resources <</Pattern <</P1 4 0 R>>>> /Contents 5 0 R>>\nendobj\n\
          4 0 obj <</PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 10 10] \
          /XStep 0.001 /YStep 0.001 /Resources <<>> /Length 14>>\n\
          stream\n0 0 10 10 re f\nendstream\nendobj\n\
          5 0 obj <</Length 38>>\n\
          stream\n/Pattern cs /P1 scn 0 0 100 100 re f   \nendstream\nendobj\n",
    );
    let document = PdfiumEngine.open(&path).unwrap();
    let page = document.display(0).unwrap();
    let area = PixelRect {
        x: 0,
        y: 0,
        width: 100,
        height: 100,
    };
    let bitmap = page.render(1.0, area).unwrap();
    let middle = (50 * 100 + 50) * 4;
    assert_eq!(bitmap.pixels[middle..middle + 3], [0, 0, 0]);
}
