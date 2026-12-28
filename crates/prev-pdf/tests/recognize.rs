//! Text recognition through the document worker, on the scans in
//! `scans/scans.pdf`: a page in English, one in Hebrew and one that has
//! text of its own.
//!
//! Reading needs Tesseract's languages, which are not in the repository:
//! download them with `scripts/fetch-tessdata.sh <dir>`, then set
//! `PREV_TESSDATA=<dir>`. `PREV_TESSDATA_REQUIRED=1` fails when it is
//! missing (CI).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use futures::StreamExt;
use futures::executor::block_on;
use prev_pdf::engine::{Engine, Result};
use prev_pdf::geometry::{Point, Rect};
use prev_pdf::pdfium_engine::PdfiumEngine;
use prev_pdf::recognize::{Languages, Recognizer, language_file};
use prev_pdf::text::TextLayout;
use prev_pdf::worker::{DocumentHandle, Opened, PageEdit, SearchEvent, Ticket, flatten};

const ENGLISH: usize = 0;
const HEBREW: usize = 1;
const TYPED: usize = 2;

fn open(folder: &Path) -> (DocumentHandle, PathBuf) {
    let path = folder.join("scans.pdf");
    std::fs::write(&path, include_bytes!("scans/scans.pdf")).unwrap();
    let engine: Arc<dyn Engine> = Arc::new(PdfiumEngine);
    let (handle, opened) = DocumentHandle::open(engine, path.clone());
    let opened = flatten(block_on(opened)).unwrap();
    assert!(matches!(opened, Opened::Ready(_)));
    (handle, path)
}

/// The downloaded languages in a folder whose name needs Unicode, which
/// Tesseract's own files do not handle on Windows.
fn languages(folder: &Path) -> Option<Languages> {
    let Some(downloaded) = std::env::var_os("PREV_TESSDATA").map(PathBuf::from) else {
        assert!(
            std::env::var_os("PREV_TESSDATA_REQUIRED").is_none(),
            "PREV_TESSDATA is not set"
        );
        eprintln!("skipping text recognition: PREV_TESSDATA is not set");
        return None;
    };
    let folder = folder.join("שפות – 言語");
    std::fs::create_dir(&folder).unwrap();
    let names = ["eng", "heb"].map(str::to_owned).to_vec();
    for name in &names {
        std::fs::copy(
            language_file(&downloaded, name),
            language_file(&folder, name),
        )
        .unwrap();
    }
    Some(Languages { folder, names })
}

fn read(
    recognizer: &Recognizer,
    handle: &DocumentHandle,
    languages: &Languages,
    page: usize,
) -> Result<bool> {
    let scan = flatten(block_on(handle.scan(page)))?.expect("the page is a scan");
    let done = recognizer.read(scan, languages.clone(), 0, Ticket::new());
    flatten(block_on(done))
}

fn layout(handle: &DocumentHandle, page: usize) -> TextLayout {
    let display = flatten(block_on(handle.display(page))).unwrap();
    display.text().unwrap()
}

fn text(handle: &DocumentHandle, page: usize) -> String {
    let layout = layout(handle, page);
    layout
        .select_all()
        .map(|all| layout.text(all))
        .unwrap_or_default()
}

/// Runs everywhere, as it needs no download: Tesseract is in the build,
/// starts, and says no to a file that is not a language.
#[test]
fn a_broken_language_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let (handle, _) = open(dir.path());
    let recognizer = Recognizer::new();
    let mut languages = Languages {
        folder: dir.path().to_owned(),
        names: vec!["eng".into()],
    };
    assert!(read(&recognizer, &handle, &languages, ENGLISH).is_err());
    std::fs::write(language_file(dir.path(), "eng"), "not a language").unwrap();
    assert!(read(&recognizer, &handle, &languages, ENGLISH).is_err());
    languages.names.clear();
    assert!(read(&recognizer, &handle, &languages, ENGLISH).is_err());
    assert_eq!(text(&handle, ENGLISH), "");
}

#[test]
fn only_pages_without_text_are_scans() {
    let dir = tempfile::tempdir().unwrap();
    let (handle, _) = open(dir.path());
    let is_scan = |page| flatten(block_on(handle.scan(page))).unwrap().is_some();
    assert!(is_scan(ENGLISH));
    assert!(is_scan(HEBREW));
    assert!(!is_scan(TYPED));
}

#[test]
fn a_cancelled_page_is_not_read() {
    let dir = tempfile::tempdir().unwrap();
    let Some(languages) = languages(dir.path()) else {
        return;
    };
    let (handle, _) = open(dir.path());
    let scan = flatten(block_on(handle.scan(ENGLISH))).unwrap().unwrap();
    let ticket = Ticket::new();
    ticket.cancel();
    let done = Recognizer::new().read(scan, languages, 0, ticket);
    assert!(flatten(block_on(done)).is_err());
    assert_eq!(text(&handle, ENGLISH), "");
}

#[test]
fn scans_can_be_searched_selected_and_saved() {
    let dir = tempfile::tempdir().unwrap();
    let Some(languages) = languages(dir.path()) else {
        return;
    };
    let (handle, path) = open(dir.path());
    let recognizer = Recognizer::new();
    assert!(read(&recognizer, &handle, &languages, ENGLISH).unwrap());
    assert!(read(&recognizer, &handle, &languages, HEBREW).unwrap());
    let english = "The harbor was quiet\nall morning, and the\nboats stayed home.";
    let hebrew = "הספר נמצא על השולחן\nליד החלון הגדול";
    assert_eq!(text(&handle, ENGLISH), english);
    assert_eq!(text(&handle, HEBREW), hebrew);
    assert_eq!(text(&handle, TYPED), "Typed, not scanned");

    // The word is on the page where it was found: "harbor" starts about
    // 73 points from the left, and its line is about 36 from the top.
    let search = |needle: &str| -> Vec<(usize, Rect)> {
        let found = handle.search(needle.into(), Ticket::new());
        let events: Vec<SearchEvent> = block_on(found.collect());
        events
            .into_iter()
            .flat_map(|event| match event {
                SearchEvent::Matches { page, matches } => matches
                    .into_iter()
                    .map(|(quad, _)| (page, quad.bounds()))
                    .collect(),
                _ => Vec::new(),
            })
            .collect()
    };
    let [(ENGLISH, harbor)] = search("HARBOR")[..] else {
        panic!("one match");
    };
    assert!((65.0..80.0).contains(&harbor.x0), "{harbor:?}");
    assert!(harbor.contains(Point::new(90.0, 38.0)), "{harbor:?}");
    assert_eq!(search("quiet all").len(), 2);
    assert_eq!(search("scanned").len(), 1);

    // The first Hebrew word is on the right.
    let [(HEBREW, book)] = search("הספר")[..] else {
        panic!("one match");
    };
    assert!(book.x1 > 310.0 && book.x0 > 250.0, "{book:?}");
    let layout = layout(&handle, HEBREW);
    let y = book.center().y;
    let word = layout.select(Point::new(book.x1, y), Point::new(book.x0, y));
    assert_eq!(layout.text(word.unwrap()), "הספר");

    // The text follows its page, and stays out of the file.
    let edit = PageEdit::Reorder(vec![HEBREW, ENGLISH, TYPED]);
    flatten(block_on(handle.pages(edit))).unwrap();
    assert_eq!(text(&handle, 0), hebrew);
    let target = path.clone();
    flatten(block_on(handle.save(Box::new(move |bytes| {
        std::fs::write(&target, bytes).map_err(|error| error.to_string())
    }))))
    .unwrap();
    assert_eq!(text(&handle, 0), hebrew);
    assert_eq!(text(&handle, 1), english);
    let engine: Arc<dyn Engine> = Arc::new(PdfiumEngine);
    let (saved, opened) = DocumentHandle::open(engine, path);
    flatten(block_on(opened)).unwrap();
    assert_eq!(text(&saved, 0), "");
}
