//! `Engine` implementation: PDFium draws the pages and finds their text,
//! and prev's own code reads and changes everything else.

use std::cell::{OnceCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, OnceLock};

use crate::annotation::{Annotation, Field, InkState, Removed, StampContent};
use crate::arabic;
use crate::content::Operations;
use crate::engine::{
    Bitmap, CropBox, Document, Engine, Error, ExportOptions, Lifted, Link, Metadata, OutlineItem,
    PageDisplay, RemovedPage, Result, page_pixels,
};
use crate::geometry::{PixelRect, Quad, Rect, Size};
use crate::ink::Eraser;
use crate::lines::{self, Lines};
use crate::object::{Bytes, Object, PageSpace, Pdf, WriteOptions};
use crate::page_colors::PageColors;
use crate::pdf_annotations::{self, annots, find};
use crate::pdfium::{File, Ground, Kept, Page};
use crate::recognize::{Recognized, Scan};
use crate::text::TextLayout;
use crate::{pdf_fields, pdf_pages, redact};

pub struct PdfiumEngine;

impl Engine for PdfiumEngine {
    fn load(&self, bytes: Arc<Vec<u8>>) -> Result<Box<dyn Document>> {
        Ok(Box::new(PdfiumDocument {
            pdf: Pdf::open(Arc::clone(&bytes))?,
            bytes,
            password: None,
            file: OnceCell::new(),
            rewrite: false,
            draft: None,
            recognized: RefCell::default(),
        }))
    }
}

struct PdfiumDocument {
    pdf: Pdf,
    /// The file as it was opened, and the password it took.
    bytes: Bytes,
    password: Option<String>,
    /// The file in PDFium, if PDFium can read it and sees the same pages.
    file: OnceCell<Option<Arc<File>>>,
    /// Set by redaction: the next save must rewrite the whole file, so the
    /// removed content does not survive in an earlier revision.
    rewrite: bool,
    /// The page and id of the annotation being dragged, and a copy of the
    /// page with it alone, which each step of the drag changes.
    draft: Option<(usize, String, Pdf)>,
    /// Text recognized in scanned pages, by the page's object number, which
    /// stays the same as pages move.
    recognized: RefCell<HashMap<i32, Recognized>>,
}

impl PdfiumDocument {
    /// Where text recognized in the page goes.
    fn recognized_in(&self, index: usize) -> Recognized {
        match pdf_pages::page_object(&self.pdf, index) {
            Some(object) => self
                .recognized
                .borrow_mut()
                .entry(object)
                .or_default()
                .clone(),
            None => Recognized::default(),
        }
    }

    /// Forgets text recognized in a page that no longer looks the same.
    fn forget_recognized(&mut self, index: usize) {
        if let Some(object) = pdf_pages::page_object(&self.pdf, index) {
            self.recognized.get_mut().remove(&object);
        }
    }

    /// The file and the place in it to draw a page from, when the page is
    /// still as the file has it.
    fn original(&self, page: &Object) -> Option<(Arc<File>, usize)> {
        let file = self.file.get_or_init(|| {
            let before = Pdf::open(Arc::clone(&self.bytes)).ok()?;
            let file = File::open(Arc::clone(&self.bytes), self.password.as_deref()).ok()?;
            let unlocked = !before.needs_password()
                || self
                    .password
                    .as_deref()
                    .is_some_and(|password| before.authenticate(password));
            (unlocked && file.pages() == before.page_count()).then_some(file)
        });
        let file = file.as_ref()?;
        if is_changed(page)
            || annots(page).iter().any(pdf_pages::is_left_out)
            || pdf_pages::has_crowded_patterns(page)
        {
            return None;
        }
        let index = match self.pdf.has_changes() {
            // Pages may have moved.
            true => {
                let before = Pdf::open(Arc::clone(&self.bytes)).ok()?;
                if let Some(password) = &self.password {
                    before.authenticate(password);
                }
                let number = page.number()?;
                before
                    .pages()
                    .iter()
                    .position(|page| page.number() == Some(number))?
            }
            false => self
                .pdf
                .pages()
                .iter()
                .position(|other| other.is_same(page))?,
        };
        Some((Arc::clone(file), index))
    }

    fn page_display(&self, index: usize, annotations: bool) -> Result<PdfiumPage> {
        let page = self.pdf.page(index)?;
        let recognized = self.recognized_in(index);
        if let Some((file, index)) = self.original(&page) {
            return Ok(PdfiumPage {
                index,
                space: PageSpace::of(&page),
                transparent: false,
                annotations,
                file,
                page: OnceLock::new(),
                lines: OnceLock::new(),
                kept: OnceLock::new(),
                recognized,
            });
        }
        let copy = pdf_pages::page_copy(&page, &|_| annotations, true)?;
        let mut display = copy_display(&copy, false)?;
        display.recognized = recognized;
        Ok(display)
    }
}

/// Whether anything a page shows is not as it is in the file.
fn is_changed(page: &Object) -> bool {
    let pdf = page.pdf();
    if !pdf.has_changes() {
        return false;
    }
    let mut seen = HashSet::new();
    let mut waiting = vec![page.clone()];
    for key in ["Resources", "MediaBox", "CropBox", "Rotate"] {
        waiting.extend(page.get_inheritable(key));
    }
    let catalog = pdf.catalog();
    waiting.extend(catalog.get("OCProperties"));
    while let Some(object) = waiting.pop() {
        if let Some(number) = object.number() {
            if !seen.insert(number) {
                continue;
            }
            if pdf.is_changed(number) {
                return true;
            }
        }
        waiting.extend(object.items());
        waiting.extend(
            object
                .entries()
                .into_iter()
                .filter(|(key, _)| {
                    // What leads to other pages, or shows nothing.
                    !matches!(
                        &key[..],
                        b"Parent"
                            | b"P"
                            | b"Popup"
                            | b"IRT"
                            | b"Dest"
                            | b"A"
                            | b"AA"
                            | b"D"
                            | b"B"
                            | b"StructParent"
                            | b"StructParents"
                            | b"PieceInfo"
                    )
                })
                .map(|(_, value)| value),
        );
    }
    false
}

/// The one page of `copy`, to render.
fn copy_display(copy: &Pdf, transparent: bool) -> Result<PdfiumPage> {
    let page = copy.page(0)?;
    let bytes: Bytes = Arc::new(copy.write(&WriteOptions::default()));
    Ok(PdfiumPage {
        file: File::open(bytes, None)?,
        index: 0,
        space: PageSpace::of(&page),
        transparent,
        annotations: true,
        page: OnceLock::new(),
        lines: OnceLock::new(),
        kept: OnceLock::new(),
        recognized: Recognized::default(),
    })
}

impl Document for PdfiumDocument {
    fn needs_password(&self) -> bool {
        self.pdf.needs_password()
    }

    fn authenticate(&mut self, password: &str) -> bool {
        let accepted = self.pdf.authenticate(password);
        if accepted {
            self.password = Some(password.to_owned());
        }
        accepted
    }

    fn page_count(&self) -> Result<usize> {
        Ok(self.pdf.page_count())
    }

    fn page_size(&self, index: usize) -> Result<Size> {
        Ok(PageSpace::of(&self.pdf.page(index)?).size())
    }

    fn page_label(&self, index: usize) -> Option<String> {
        self.pdf.page_label(index)
    }

    fn title(&self) -> Option<String> {
        Some(self.metadata().title).filter(|title| !title.is_empty())
    }

    fn metadata(&self) -> Metadata {
        self.pdf.metadata()
    }

    fn outline(&self) -> Result<Vec<OutlineItem>> {
        Ok(self.pdf.outline())
    }

    fn links(&self, index: usize) -> Result<Vec<Link>> {
        Ok(self.pdf.links(&self.pdf.page(index)?))
    }

    fn display(&self, index: usize) -> Result<Arc<dyn PageDisplay>> {
        Ok(Arc::new(self.page_display(index, true)?))
    }

    fn scan(&self, index: usize) -> Result<Option<Scan>> {
        let page = self.pdf.page(index)?;
        let contents = page.get("Contents");
        let parts = match &contents {
            Some(contents) if contents.is_array() => contents.items(),
            Some(contents) => vec![contents.clone()],
            None => Vec::new(),
        };
        let is_empty = parts.iter().all(|part| {
            part.stream()
                .is_ok_and(|data| Operations::new(&data).next().is_none())
        });
        if is_empty {
            return Ok(None);
        }
        let bare = self.page_display(index, false)?;
        let has_text = bare
            .lines()?
            .layout
            .lines
            .iter()
            .flat_map(|line| &line.chars)
            .any(|char| !char.character.is_whitespace());
        Ok((!has_text).then(|| Scan {
            recognized: bare.recognized.clone(),
            page: Arc::new(PdfiumPage {
                recognized: Recognized::default(),
                ..bare
            }),
        }))
    }

    fn recognized(&self) -> Vec<(usize, Recognized)> {
        let recognized = self.recognized.borrow();
        (0..self.pdf.page_count())
            .filter_map(|index| {
                let object = pdf_pages::page_object(&self.pdf, index)?;
                Some((index, recognized.get(&object)?.clone()))
            })
            .take(recognized.len())
            .collect()
    }

    fn keep_recognized(&mut self, pages: Vec<(usize, Recognized)>) {
        for (index, recognized) in pages {
            if let Some(object) = pdf_pages::page_object(&self.pdf, index) {
                self.recognized.get_mut().insert(object, recognized);
            }
        }
    }

    fn annotations(&self, page: usize) -> Result<Vec<Annotation>> {
        Ok(pdf_annotations::read_annotations(&self.pdf.page(page)?))
    }

    fn add_annotation(
        &mut self,
        page: usize,
        annotation: &Annotation,
        content: Option<&StampContent>,
    ) -> Result<()> {
        pdf_annotations::add_annotation(&self.pdf.page(page)?, annotation, content)
    }

    fn update_annotation(
        &mut self,
        page: usize,
        annotation: &Annotation,
        content: Option<&StampContent>,
    ) -> Result<()> {
        pdf_annotations::update_annotation(&self.pdf.page(page)?, annotation, content)
    }

    fn remove_annotation(&mut self, page: usize, id: &str) -> Result<Removed> {
        pdf_annotations::remove_annotation(&self.pdf.page(page)?, id)
    }

    fn restore_annotation(&mut self, page: usize, removed: &Removed) -> Result<()> {
        pdf_annotations::restore_annotation(&self.pdf, &self.pdf.page(page)?, removed);
        Ok(())
    }

    fn erase_ink(&mut self, page: usize, eraser: &Eraser) -> Result<InkState> {
        Ok(pdf_annotations::erase_ink(&self.pdf.page(page)?, eraser))
    }

    fn put_ink(&mut self, page: usize, state: &InkState) -> Result<InkState> {
        Ok(pdf_annotations::put_ink(&self.pdf.page(page)?, state))
    }

    fn fields(&self, page: usize) -> Result<Vec<Field>> {
        Ok(pdf_fields::read_fields(&self.pdf.page(page)?))
    }

    fn set_field(&mut self, page: usize, id: i32, value: &str) -> Result<()> {
        pdf_fields::set_field(&self.pdf.page(page)?, id, value)
    }

    fn has_changes(&self) -> bool {
        self.pdf.has_changes()
    }

    fn is_whole(&self) -> bool {
        self.pdf.is_whole()
    }

    fn save(&mut self) -> Result<Vec<u8>> {
        if !self.rewrite
            && let Some(bytes) = self.pdf.append()
        {
            return Ok(bytes);
        }
        Ok(self.pdf.write(&WriteOptions {
            drop_unused: self.rewrite,
            keep_encryption: true,
            ..WriteOptions::default()
        }))
    }

    fn rotate_page(&mut self, page: usize, quarter_turns: i32) -> Result<()> {
        self.forget_recognized(page);
        pdf_pages::rotate_page(&self.pdf, page, quarter_turns)
    }

    fn remove_page(&mut self, page: usize) -> Result<RemovedPage> {
        pdf_pages::remove_page(&self.pdf, page)
    }

    fn restore_page(&mut self, at: usize, removed: &RemovedPage) -> Result<()> {
        pdf_pages::restore_page(&self.pdf, at, removed)
    }

    fn move_page(&mut self, from: usize, to: usize) -> Result<()> {
        pdf_pages::move_page(&self.pdf, from, to)
    }

    fn insert_blank_page(&mut self, at: usize, size: Size) -> Result<()> {
        pdf_pages::insert_blank_page(&self.pdf, at, size)
    }

    fn insert_document(&mut self, at: usize, bytes: &[u8]) -> Result<usize> {
        pdf_pages::insert_document(&self.pdf, at, &Pdf::open(bytes.to_vec().into())?)
    }

    fn extract_pages(&self, pages: &[usize]) -> Result<Vec<u8>> {
        pdf_pages::extract_pages(&self.pdf, pages)
    }

    fn crop_page(&mut self, page: usize, rect: Rect) -> Result<CropBox> {
        self.forget_recognized(page);
        pdf_pages::crop_page(&self.pdf, page, rect)
    }

    fn set_crop_box(&mut self, page: usize, crop: &CropBox) -> Result<CropBox> {
        self.forget_recognized(page);
        pdf_pages::set_crop_box(&self.pdf, page, crop)
    }

    fn apply_redactions(&mut self) -> Result<usize> {
        // Should it fail partway, what it did remove must not survive either.
        let rewrite = std::mem::replace(&mut self.rewrite, true);
        let applied = redact::apply(&self.pdf)?;
        if applied == 0 {
            self.rewrite = rewrite;
        } else {
            // It may hold words that are now gone.
            self.recognized.get_mut().clear();
        }
        Ok(applied)
    }

    fn export(&mut self, options: &ExportOptions) -> Result<Vec<u8>> {
        pdf_pages::export(&self.pdf, options)
    }

    fn lift_annotation(&self, page: usize, id: &str) -> Result<Lifted> {
        let page = self.pdf.page(page)?;
        let lifted = find(&page, id)?;
        let without = pdf_pages::page_copy(&page, &|annot| !annot.is_same(&lifted), true)?;
        let alone = pdf_pages::page_copy(&page, &|annot| annot.is_same(&lifted), false)?;
        Ok(Lifted {
            without: Arc::new(copy_display(&without, false)?),
            alone: Arc::new(copy_display(&alone, true)?),
        })
    }

    fn draft_annotation(
        &mut self,
        page: usize,
        annotation: &Annotation,
        fresh: bool,
    ) -> Result<Arc<dyn PageDisplay>> {
        let kept = matches!(&self.draft, Some((on, id, _)) if *on == page && *id == annotation.id);
        if fresh || !kept {
            let source = self.pdf.page(page)?;
            let drafted = find(&source, &annotation.id)?;
            let copy = pdf_pages::page_copy(&source, &|annot| annot.is_same(&drafted), false)?;
            self.draft = Some((page, annotation.id.clone(), copy));
        }
        let Some((_, _, copy)) = self.draft.as_ref() else {
            return Err(Error::Engine("no draft".into()));
        };
        pdf_annotations::update_annotation(&copy.page(0)?, annotation, None)?;
        Ok(Arc::new(copy_display(copy, true)?))
    }

    fn annotation_layer(&self, page: usize) -> Result<Arc<dyn PageDisplay>> {
        let copy = pdf_pages::page_copy(&self.pdf.page(page)?, &|_| true, false)?;
        Ok(Arc::new(copy_display(&copy, true)?))
    }
}

struct PdfiumPage {
    /// The page in `file`.
    index: usize,
    space: PageSpace,
    /// Renders on a transparent background instead of white paper.
    transparent: bool,
    /// Whether annotations and form fields are drawn too.
    annotations: bool,
    file: Arc<File>,
    /// Loaded when first asked for, by a thread that renders.
    page: OnceLock<Result<Page>>,
    lines: OnceLock<Result<Lines>>,
    /// What keeps its colors on a page shown in others, if anything does.
    kept: OnceLock<Option<Kept>>,
    recognized: Recognized,
}

impl PdfiumPage {
    fn page(&self) -> Result<&Page> {
        self.page
            .get_or_init(|| Page::open(&self.file, self.index))
            .as_ref()
            .map_err(Clone::clone)
    }

    fn lines(&self) -> Result<&Lines> {
        self.lines
            .get_or_init(|| Ok(lines::read(&self.page()?.chars()?, &self.space)))
            .as_ref()
            .map_err(Clone::clone)
    }
}

impl PageDisplay for PdfiumPage {
    fn size(&self) -> Size {
        self.space.size()
    }

    fn render(&self, scale: f32, area: PixelRect) -> Result<Bitmap> {
        let size = page_pixels(self.space.size(), scale);
        let ground = if self.transparent {
            Ground::Clear
        } else {
            Ground::White
        };
        self.page()?.draw(size, area, ground, self.annotations)
    }

    fn render_in(&self, colors: PageColors, scale: f32, area: PixelRect) -> Result<Bitmap> {
        let mut bitmap = self.render(scale, area)?;
        if colors == PageColors::Original {
            return Ok(bitmap);
        }
        let kept = self
            .kept
            .get_or_init(|| Kept::find(&self.file, self.index).ok().flatten())
            .as_ref()
            .map(|kept| kept.draw(page_pixels(self.space.size(), scale), area))
            .transpose()?;
        colors.apply(&mut bitmap, kept.as_deref());
        Ok(bitmap)
    }

    fn text(&self) -> Result<TextLayout> {
        let mut layout = self.lines()?.layout.clone();
        if let Some(recognized) = self.recognized.text() {
            layout.lines.extend(recognized.lines.iter().cloned());
        }
        Ok(layout)
    }

    fn search(&self, needle: &str) -> Result<Vec<Quad>> {
        if needle.trim().is_empty() {
            return Ok(Vec::new());
        }
        let lines = self.lines()?;
        let mut matches = lines.layout.search(needle);
        if needle.chars().any(arabic::is_arabic) {
            let letters = &lines.letters;
            let mut found = arabic::search(letters, needle);
            // The plain search also finds what goes on over the end of a
            // line, and text that isn't horizontal.
            for hit in matches.iter().map(Quad::bounds) {
                let center = hit.center();
                if !found.iter().any(|(_, area)| area.contains(center)) {
                    let line = letters
                        .iter()
                        .find(|letter| letter.bounds.contains(center))
                        .map_or(usize::MAX, |letter| letter.line);
                    found.push((line, hit));
                }
            }
            found.sort_by_key(|(line, _)| *line);
            matches = found.into_iter().map(|(_, area)| area.into()).collect();
        }
        if let Some(recognized) = self.recognized.text() {
            matches.extend(recognized.search(needle));
        }
        Ok(matches)
    }
}
