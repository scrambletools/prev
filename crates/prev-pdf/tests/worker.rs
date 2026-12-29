//! The document thread and render pool.

mod common;

use std::sync::Arc;

use futures::StreamExt;
use futures::executor::block_on;
use prev_pdf::engine::{Bitmap, Document, Engine, Error, LinkTarget, PageDisplay};
use prev_pdf::geometry::{PixelRect, Quad, Size};
use prev_pdf::pdfium_engine::PdfiumEngine;
use prev_pdf::text::TextLayout;
use prev_pdf::worker::{DocumentHandle, Opened, RenderPool, SearchEvent, Ticket, flatten};

fn engine() -> Arc<dyn Engine> {
    Arc::new(PdfiumEngine)
}

fn fixture(dir: &tempfile::TempDir, bytes: &[u8]) -> std::path::PathBuf {
    let path = dir.path().join("fixture.pdf");
    std::fs::write(&path, bytes).unwrap();
    path
}

fn open_ready(dir: &tempfile::TempDir) -> (DocumentHandle, prev_pdf::worker::DocumentInfo) {
    let (handle, opened) =
        DocumentHandle::open(engine(), fixture(dir, &common::navigation_fixture()));
    match flatten(block_on(opened)).unwrap() {
        Opened::Ready(info) => (handle, info),
        Opened::NeedsPassword => panic!("fixture is not encrypted"),
    }
}

#[test]
fn opens_with_layout_info() {
    let dir = tempfile::tempdir().unwrap();
    let (handle, info) = open_ready(&dir);
    assert_eq!(
        info.page_sizes,
        vec![
            Size::new(612.0, 792.0),
            Size::new(842.0, 595.0),
            Size::new(792.0, 612.0)
        ]
    );
    assert_eq!(info.page_labels[1].as_deref(), Some("ii"));
    assert!(info.outline.is_empty(), "loaded separately");
    assert_eq!(flatten(block_on(handle.outline())).unwrap().len(), 2);
    let links = flatten(block_on(handle.links(0))).unwrap();
    assert!(
        links
            .iter()
            .any(|link| matches!(link.target, LinkTarget::Page { index: 1, .. }))
    );
}

#[test]
fn renders_on_the_pool() {
    let dir = tempfile::tempdir().unwrap();
    let (handle, _) = open_ready(&dir);
    let pool = RenderPool::new(2);
    let display = flatten(block_on(handle.display(0))).unwrap();
    let area = PixelRect {
        x: 0,
        y: 0,
        width: 306,
        height: 396,
    };
    let bitmap = flatten(block_on(pool.render(
        Arc::clone(&display),
        0.5,
        area,
        0,
        Ticket::new(),
    )))
    .unwrap();
    assert_eq!((bitmap.width, bitmap.height), (306, 396));
    let text = flatten(block_on(pool.text(display, 0, Ticket::new()))).unwrap();
    assert_eq!(text.lines.len(), 2);
}

#[test]
fn cancelled_jobs_resolve_as_cancelled() {
    let dir = tempfile::tempdir().unwrap();
    let (handle, _) = open_ready(&dir);
    let pool = RenderPool::new(1);
    let display = flatten(block_on(handle.display(0))).unwrap();
    let ticket = Ticket::new();
    ticket.cancel();
    let area = PixelRect {
        x: 0,
        y: 0,
        width: 10,
        height: 10,
    };
    assert!(block_on(pool.render(display, 1.0, area, 0, ticket)).is_err());
}

type Gate = Arc<(std::sync::Mutex<bool>, std::sync::Condvar)>;

/// A page whose render waits until the gate opens, then records its name.
struct GatedPage {
    name: &'static str,
    gate: Gate,
    rendered: Arc<std::sync::Mutex<Vec<&'static str>>>,
}

impl PageDisplay for GatedPage {
    fn size(&self) -> Size {
        Size::new(1.0, 1.0)
    }

    fn render(&self, _: f32, _: PixelRect) -> prev_pdf::engine::Result<Bitmap> {
        let (open, changed) = &*self.gate;
        let mut open = open.lock().unwrap();
        while !*open {
            open = changed.wait(open).unwrap();
        }
        drop(open);
        self.rendered.lock().unwrap().push(self.name);
        Ok(Bitmap {
            width: 1,
            height: 1,
            pixels: vec![255; 4],
        })
    }

    fn text(&self) -> prev_pdf::engine::Result<TextLayout> {
        Ok(TextLayout::default())
    }

    fn search(&self, _: &str) -> prev_pdf::engine::Result<Vec<Quad>> {
        Ok(Vec::new())
    }
}

#[test]
fn higher_priority_jobs_run_first() {
    let pool = RenderPool::new(1);
    let gate: Gate = Arc::new((std::sync::Mutex::new(false), std::sync::Condvar::new()));
    let rendered = Arc::new(std::sync::Mutex::new(Vec::new()));
    let page = |name| {
        Arc::new(GatedPage {
            name,
            gate: Arc::clone(&gate),
            rendered: Arc::clone(&rendered),
        })
    };
    let area = PixelRect {
        x: 0,
        y: 0,
        width: 1,
        height: 1,
    };

    let blocker = pool.render(page("blocker"), 1.0, area, 0, Ticket::new());
    // Wait until the only worker is inside the blocker, so the next two queue.
    while !pool.is_idle_queue() {
        std::thread::yield_now();
    }
    let low = pool.render(page("low"), 1.0, area, 9, Ticket::new());
    let high = pool.render(page("high"), 1.0, area, 1, Ticket::new());
    *gate.0.lock().unwrap() = true;
    gate.1.notify_all();
    for receiver in [blocker, low, high] {
        block_on(receiver).unwrap().unwrap();
    }
    assert_eq!(*rendered.lock().unwrap(), vec!["blocker", "high", "low"]);
}

#[test]
fn search_streams_matches_per_page() {
    let dir = tempfile::tempdir().unwrap();
    let (handle, _) = open_ready(&dir);
    let events: Vec<SearchEvent> = block_on(handle.search("page".into(), Ticket::new()).collect());
    let pages: Vec<usize> = events
        .iter()
        .filter_map(|event| match event {
            SearchEvent::Matches { page, .. } => Some(*page),
            _ => None,
        })
        .collect();
    assert_eq!(pages, vec![1, 2]);
    assert_eq!(events.last(), Some(&SearchEvent::Finished));
    assert!(events.contains(&SearchEvent::Progress {
        searched: 3,
        total: 3
    }));
}

#[test]
fn a_new_search_replaces_the_old_one() {
    let dir = tempfile::tempdir().unwrap();
    let (handle, _) = open_ready(&dir);
    let first = handle.search("page".into(), Ticket::new());
    let second = handle.search("hello".into(), Ticket::new());
    let second_events: Vec<SearchEvent> = block_on(second.collect());
    assert!(matches!(
        second_events.first(),
        Some(SearchEvent::Matches { page: 0, .. })
    ));
    let first_events: Vec<SearchEvent> = block_on(first.collect());
    assert!(
        !first_events.contains(&SearchEvent::Finished),
        "replaced search never finishes"
    );
}

#[test]
fn password_flow() {
    let bytes = common::encrypted(&common::navigation_fixture(), "secret", "owner");

    let dir = tempfile::tempdir().unwrap();
    let (handle, opened) = DocumentHandle::open(engine(), fixture(&dir, &bytes));
    assert_eq!(flatten(block_on(opened)).unwrap(), Opened::NeedsPassword);
    assert_eq!(
        flatten(block_on(handle.authenticate("nope".into()))).unwrap(),
        None
    );
    let info = flatten(block_on(handle.authenticate("secret".into())))
        .unwrap()
        .unwrap();
    assert_eq!(info.page_sizes.len(), 3);

    // An earlier version opens with the same password; one that needs
    // another is refused before the file is touched.
    let path = dir.path().join("fixture.pdf");
    let revert = |version: std::path::PathBuf| {
        let (from, to) = (version.clone(), path.clone());
        flatten(block_on(handle.revert(
            version,
            Box::new(|_| panic!("nothing to save")),
            Box::new(move || {
                std::fs::copy(from, to)
                    .map(|_| ())
                    .map_err(|error| error.to_string())
            }),
        )))
    };
    let version = dir.path().join("version.pdf");
    std::fs::write(&version, &bytes).unwrap();
    assert_eq!(revert(version.clone()).unwrap().page_sizes.len(), 3);
    let other = common::encrypted(&common::navigation_fixture(), "other", "other owner");
    std::fs::write(&version, other).unwrap();
    assert!(revert(version).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
}

#[test]
fn open_errors_are_reported() {
    let dir = tempfile::tempdir().unwrap();
    let (_handle, opened) = DocumentHandle::open(engine(), dir.path().join("missing.pdf"));
    assert!(flatten(block_on(opened)).is_err());
}

/// Every `startxref` and `/Prev` offset points at a cross-reference table
/// or stream, so readers need no repair.
fn assert_xref_chain_intact(bytes: &[u8]) {
    let text = String::from_utf8_lossy(bytes);
    let mut offsets: Vec<usize> = Vec::new();
    for (index, _) in text.match_indices("startxref") {
        let rest = text[index + "startxref".len()..].trim_start();
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        offsets.push(digits.parse().unwrap());
    }
    // Only trailers: outline items have /Prev entries too.
    for (index, _) in text.match_indices("trailer") {
        let trailer = &text[index..];
        let trailer = &trailer[..trailer.find("startxref").unwrap_or(trailer.len())];
        if let Some(position) = trailer.find("/Prev") {
            let rest = trailer[position + "/Prev".len()..].trim_start();
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            offsets.push(digits.parse().unwrap());
        }
    }
    assert!(!offsets.is_empty());
    for offset in offsets {
        let at = &bytes[offset..(offset + 20).min(bytes.len())];
        let at = String::from_utf8_lossy(at);
        assert!(
            at.starts_with("xref") || at.split_whitespace().nth(2) == Some("obj"),
            "offset {offset} points at {at:?}"
        );
    }
}

#[test]
fn repeated_saves_stay_valid_and_keep_every_edit() {
    use prev_pdf::annotation::{Annotation, Kind, new_id};
    use prev_pdf::geometry::Rect;
    use prev_pdf::worker::Edit;
    let dir = tempfile::tempdir().unwrap();
    let (handle, _) = open_ready(&dir);
    let path = dir.path().join("fixture.pdf");
    let mut ids = Vec::new();
    for round in 0..3 {
        let annotation = Annotation::new(
            new_id(),
            Kind::Square,
            Rect::new(
                10.0 + round as f32 * 60.0,
                10.0,
                50.0 + round as f32 * 60.0,
                50.0,
            ),
        );
        ids.push(annotation.id.clone());
        flatten(block_on(handle.edit(0, Edit::Add(annotation, None)))).unwrap();
        let target = path.clone();
        flatten(block_on(handle.save(Box::new(move |bytes| {
            std::fs::write(&target, bytes).map_err(|error| error.to_string())
        }))))
        .unwrap();
        assert_xref_chain_intact(&std::fs::read(&path).unwrap());
    }
    let reopened = PdfiumEngine.open(&path).unwrap();
    let found: Vec<String> = reopened
        .annotations(0)
        .unwrap()
        .into_iter()
        .map(|annotation| annotation.id)
        .collect();
    for id in &ids {
        assert!(found.contains(id), "{id} lost, found {found:?}");
    }
    // Edits after a save still land in the document.
    let markup = flatten(block_on(handle.markup(0))).unwrap();
    assert_eq!(
        markup
            .annotations
            .iter()
            .filter(|annotation| annotation.kind == Kind::Square)
            .count(),
        3
    );
}

#[test]
fn removals_undo_after_a_save() {
    use prev_pdf::annotation::{Annotation, Kind, new_id};
    use prev_pdf::geometry::Rect;
    use prev_pdf::worker::Edit;
    let dir = tempfile::tempdir().unwrap();
    let (handle, _) = open_ready(&dir);
    let path = dir.path().join("fixture.pdf");
    let save = |handle: &DocumentHandle| {
        let target = path.clone();
        flatten(block_on(handle.save(Box::new(move |bytes| {
            std::fs::write(&target, bytes).map_err(|error| error.to_string())
        }))))
        .unwrap();
    };
    let mut note = Annotation::new(new_id(), Kind::Note, Rect::new(20.0, 20.0, 40.0, 40.0));
    note.contents = "keep".into();
    flatten(block_on(handle.edit(0, Edit::Add(note.clone(), None)))).unwrap();
    save(&handle);
    let removed = flatten(block_on(handle.edit(0, Edit::Remove(note.id.clone()))))
        .unwrap()
        .removed
        .unwrap();
    save(&handle);
    let restored = flatten(block_on(handle.edit(0, Edit::Restore(removed)))).unwrap();
    assert!(
        restored
            .annotations
            .iter()
            .any(|annotation| annotation.id == note.id && annotation.contents == "keep")
    );
    save(&handle);
    assert_xref_chain_intact(&std::fs::read(&path).unwrap());
}

type Harm = fn(Vec<u8>) -> Vec<u8>;

/// PDFium's engine, but what is read back from memory comes out harmed,
/// as if saving had written it so.
struct Harming(Harm);

impl Engine for Harming {
    fn open(&self, path: &std::path::Path) -> prev_pdf::engine::Result<Box<dyn Document>> {
        PdfiumEngine.open(path)
    }

    fn load(&self, bytes: Arc<Vec<u8>>) -> prev_pdf::engine::Result<Box<dyn Document>> {
        PdfiumEngine.load(Arc::new((self.0)(bytes.to_vec())))
    }
}

/// Opens `bytes`, adds a square and saves. Returns the document, the
/// square's id, what saving said and the file as it is afterwards.
fn edit_and_save(
    engine: Arc<dyn Engine>,
    bytes: &[u8],
    password: Option<&str>,
) -> (
    DocumentHandle,
    String,
    prev_pdf::engine::Result<()>,
    Vec<u8>,
) {
    use prev_pdf::annotation::{Annotation, Kind, new_id};
    use prev_pdf::geometry::Rect;
    use prev_pdf::worker::Edit;
    let dir = tempfile::tempdir().unwrap();
    let path = fixture(&dir, bytes);
    let (handle, opened) = DocumentHandle::open(engine, path.clone());
    flatten(block_on(opened)).unwrap();
    if let Some(password) = password {
        let info = flatten(block_on(handle.authenticate(password.into()))).unwrap();
        assert!(info.is_some(), "the password opens it");
    }
    let square = Annotation::new(new_id(), Kind::Square, Rect::new(10.0, 10.0, 50.0, 50.0));
    let id = square.id.clone();
    flatten(block_on(handle.edit(0, Edit::Add(square, None)))).unwrap();
    let target = path.clone();
    let saved = flatten(block_on(handle.save(Box::new(move |bytes| {
        std::fs::write(&target, bytes).map_err(|error| error.to_string())
    }))));
    let after = std::fs::read(&path).unwrap();
    (handle, id, saved, after)
}

#[test]
fn a_saved_file_that_does_not_open_replaces_nothing() {
    let plain = common::navigation_fixture();
    let locked = common::encrypted(&plain, "secret", "owner");
    let harms: [(&str, Harm); 6] = [
        ("empty", |_| Vec::new()),
        ("not a PDF", |_| b"something else".to_vec()),
        ("without its last line", |mut bytes| {
            bytes.truncate(bytes.len() - 5);
            bytes
        }),
        // What is left still holds the whole file from before the change.
        ("cut in what was appended", |mut bytes| {
            bytes.truncate(bytes.len() - 200);
            bytes
        }),
        ("cut in half", |mut bytes| {
            bytes.truncate(bytes.len() / 2);
            bytes
        }),
        ("a page short", |bytes| {
            let dir = tempfile::tempdir().unwrap();
            let mut document = PdfiumEngine.open(&fixture(&dir, &bytes)).unwrap();
            if document.needs_password() {
                assert!(document.authenticate("secret"));
            }
            document.remove_page(1).unwrap();
            document.save().unwrap()
        }),
    ];
    for (file, password) in [(&plain, None), (&locked, Some("secret"))] {
        for (name, harm) in harms {
            let (handle, id, saved, after) = edit_and_save(Arc::new(Harming(harm)), file, password);
            assert_eq!(saved, Err(Error::SavedUnreadable), "{name}");
            assert!(after == *file, "{name}: the file changed");
            // The change is still there, to save again.
            let markup = flatten(block_on(handle.markup(0))).unwrap();
            assert!(markup.annotations.iter().any(|found| found.id == id));
            let dir = tempfile::tempdir().unwrap();
            let export = dir.path().join("export.pdf");
            let target = export.clone();
            let exported = flatten(block_on(handle.export(
                Default::default(),
                Box::new(move |bytes| {
                    std::fs::write(target, bytes).map_err(|error| error.to_string())
                }),
            )));
            assert_eq!(exported.is_err(), !export.exists());
            let again = flatten(block_on(
                handle.save(Box::new(|_| panic!("nothing may be written"))),
            ));
            assert_eq!(again, Err(Error::SavedUnreadable), "{name}");
        }
    }
}

#[test]
fn a_locked_file_saves_locked() {
    let bytes = common::encrypted(&common::navigation_fixture(), "secret", "owner");
    let (_, id, saved, after) = edit_and_save(engine(), &bytes, Some("secret"));
    assert_eq!(saved, Ok(()));
    let mut document = PdfiumEngine.load(Arc::new(after)).unwrap();
    assert!(document.needs_password());
    assert!(document.authenticate("secret"));
    assert_eq!(document.page_count(), Ok(3));
    let annotations = document.annotations(0).unwrap();
    assert!(annotations.iter().any(|found| found.id == id));
}
