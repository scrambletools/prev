//! Operations on whole pages, and export.

use std::collections::{HashMap, HashSet};

use crate::appearance::{add_image, put_look};
use crate::content::Operations;
use crate::engine::{Bitmap, CropBox, Error, ExportOptions, Reduce, RemovedPage, Result};
use crate::geometry::{Rect, Size};
use crate::object::{Graft, Object, PageSpace, Pdf, WriteOptions};
use crate::pdf_annotations::{annots, missing_look, subtype};
use crate::pdf_fields;
use crate::typeset::number;

/// What a copy of a page takes along, apart from its annotations.
const PAGE_KEYS: [&str; 10] = [
    "MediaBox",
    "CropBox",
    "BleedBox",
    "TrimBox",
    "ArtBox",
    "Rotate",
    "UserUnit",
    "Group",
    "Resources",
    "Contents",
];

/// What a copy of a form's box says itself that its field said for it.
const FIELD_KEYS: [&str; 8] = ["FT", "Ff", "V", "DA", "Q", "MaxLen", "Opt", "TI"];

/// Annotation flags: not shown at all, printed, and not on the screen.
const HIDDEN: i32 = 1 << 1;
const PRINT: i32 = 1 << 2;
const NO_VIEW: i32 = 1 << 5;

pub(crate) fn rotate_page(pdf: &Pdf, page: usize, quarter_turns: i32) -> Result<()> {
    let page = pdf.page(page)?;
    let rotation = page
        .get_inheritable("Rotate")
        .and_then(|rotation| rotation.int())
        .unwrap_or(0);
    let turned = (rotation + quarter_turns * 90).rem_euclid(360);
    page.put("Rotate", pdf.int(turned));
    Ok(())
}

/// The number of the page's object, if it has one.
pub(crate) fn page_object(pdf: &Pdf, page: usize) -> Option<i32> {
    pdf.pages().get(page)?.number()
}

pub(crate) fn remove_page(pdf: &Pdf, page: usize) -> Result<RemovedPage> {
    let object = pdf
        .page(page)?
        .number()
        .ok_or_else(|| Error::Engine("the page is not an indirect object".into()))?;
    pdf.remove_page(page)?;
    Ok(RemovedPage { object })
}

pub(crate) fn restore_page(pdf: &Pdf, at: usize, removed: &RemovedPage) -> Result<()> {
    if at > pdf.page_count() {
        return Err(Error::PageOutOfRange(at));
    }
    let page = pdf.object(removed.object);
    if page.get("Type").and_then(|kind| kind.name()).as_deref() != Some(b"Page") {
        return Err(Error::Engine("the removed page is no longer there".into()));
    }
    pdf.insert_page(at, &page)
}

pub(crate) fn move_page(pdf: &Pdf, from: usize, to: usize) -> Result<()> {
    let page = pdf.page(from)?;
    pdf.page(to)?;
    // Labels belong to positions, which a move does not change.
    pdf.keeping_labels(|| {
        pdf.remove_page(from)?;
        pdf.insert_page(to, &page)
    })
}

pub(crate) fn insert_blank_page(pdf: &Pdf, at: usize, size: Size) -> Result<()> {
    pdf.new_page(at, size).map(drop)
}

/// A copy of a page in the file of `graft`, which has no annotations and is
/// in no tree yet.
fn copy_page(into: &Pdf, graft: &mut Graft, page: &Object, contents: bool) -> Object {
    let copy = into.parse("<</Type/Page>>");
    for key in PAGE_KEYS {
        if key == "Contents" && !contents {
            continue;
        }
        if let Some(value) = page.get_inheritable(key) {
            copy.put(key, graft.copy(&value));
        }
    }
    if copy.get("MediaBox").is_none() {
        copy.put("MediaBox", into.numbers(&[0.0, 0.0, 612.0, 792.0]));
    }
    into.add(&copy)
}

pub(crate) fn insert_document(pdf: &Pdf, at: usize, source: &Pdf) -> Result<usize> {
    if at > pdf.page_count() {
        return Err(Error::PageOutOfRange(at));
    }
    if source.needs_password() {
        return Err(Error::PasswordProtected);
    }
    let pages: Vec<usize> = (0..source.page_count()).collect();
    copy_pages(pdf, &mut Graft::new(pdf), at, source, &pages)?;
    Ok(pages.len())
}

/// Copies pages of another file to `at`, with their annotations.
fn copy_pages(
    pdf: &Pdf,
    graft: &mut Graft,
    at: usize,
    source: &Pdf,
    pages: &[usize],
) -> Result<()> {
    let mut fields = Fields::default();
    for (offset, index) in pages.iter().enumerate() {
        let page = source.page(*index)?;
        let copy = copy_page(pdf, graft, &page, true);
        pdf.insert_page(at + offset, &copy)?;
        fields.copy_annotations(pdf, graft, &page, &copy)?;
    }
    fields.finish(pdf, graft, source);
    Ok(())
}

/// Whether a link goes to a place in its own document, which a copy of
/// the page elsewhere cannot keep.
fn is_internal_link(annot: &Object) -> bool {
    annot.get("Dest").is_some()
        || annot
            .get("A")
            .and_then(|action| action.get("S")?.name())
            .is_none_or(|kind| kind != b"URI")
}

/// Copies the entries of `source` into a new dictionary, leaving out
/// `skip`.
fn copy_dict(into: &Pdf, graft: &mut Graft, source: &Object, skip: &[&str]) -> Object {
    let dict = into.dict();
    for (key, value) in source.entries() {
        if !skip.iter().any(|skip| skip.as_bytes() == key) {
            dict.put(&key, graft.copy(&value));
        }
    }
    dict
}

/// The form fields that come along with pages.
#[derive(Default)]
struct Fields {
    /// Those under no other.
    roots: Vec<Object>,
    /// The copy of every field by its number in the source.
    copies: HashMap<i32, Object>,
}

impl Fields {
    /// Copies the annotations of a page onto its copy. Form fields come
    /// along with the fields above them; links into the source document and
    /// popups are left behind.
    fn copy_annotations(
        &mut self,
        pdf: &Pdf,
        graft: &mut Graft,
        page: &Object,
        copy: &Object,
    ) -> Result<()> {
        let list = pdf.array();
        for annot in annots(page) {
            let subtype = subtype(&annot);
            if subtype == "Popup" || subtype == "Link" && is_internal_link(&annot) {
                continue;
            }
            let dict = copy_dict(pdf, graft, &annot, &["P", "Parent", "Popup", "IRT"]);
            dict.put("P", copy.clone());
            let reference = pdf.add(&dict);
            if subtype == "Widget" {
                self.attach(pdf, graft, &annot, &reference)?;
            }
            list.push(reference);
        }
        if list.len() > 0 {
            copy.put("Annots", list);
        }
        Ok(())
    }

    /// Copies a form field and the fields above it, once each, linking the
    /// copies as parent and kid.
    fn copy_field(&mut self, pdf: &Pdf, graft: &mut Graft, field: &Object) -> Result<Object> {
        let number = field
            .number()
            .ok_or_else(|| Error::Engine("a form field has no number".into()))?;
        if let Some(copy) = self.copies.get(&number) {
            return Ok(copy.clone());
        }
        let dict = copy_dict(pdf, graft, field, &["Parent", "Kids", "P"]);
        dict.put("Kids", pdf.array());
        let reference = pdf.add(&dict);
        self.copies.insert(number, reference.clone());
        self.attach(pdf, graft, field, &reference)?;
        Ok(reference)
    }

    /// Makes the copy of `field` a kid of its parent's copy, or a top-level
    /// field when it has no parent.
    fn attach(
        &mut self,
        pdf: &Pdf,
        graft: &mut Graft,
        field: &Object,
        copy: &Object,
    ) -> Result<()> {
        let parent = field
            .get("Parent")
            .filter(|parent| parent.number().is_some() && self.copies.len() < 10_000);
        let Some(parent) = parent else {
            self.roots.push(copy.clone());
            return Ok(());
        };
        let parent = self.copy_field(pdf, graft, &parent)?;
        copy.put("Parent", parent.clone());
        if let Some(kids) = parent.get("Kids") {
            kids.push(copy.clone());
        }
        Ok(())
    }

    /// Lists the fields in the document's form.
    fn finish(self, pdf: &Pdf, graft: &mut Graft, source: &Pdf) {
        if self.roots.is_empty() {
            return;
        }
        let form = pdf.catalog().get("AcroForm").unwrap_or_else(|| {
            let form = pdf.dict();
            if let Some(source) = source.catalog().get("AcroForm") {
                for key in ["DA", "DR", "NeedAppearances"] {
                    if let Some(value) = source.get(key) {
                        form.put(key, graft.copy(&value));
                    }
                }
            }
            let form = pdf.add(&form);
            pdf.catalog().put("AcroForm", form.clone());
            form
        });
        match form.get("Fields").filter(Object::is_array) {
            Some(list) => {
                for field in self.roots {
                    list.push(field);
                }
            }
            None => {
                let list = pdf.array();
                for field in self.roots {
                    list.push(field);
                }
                form.put("Fields", list);
            }
        }
    }
}

fn open(bytes: &[u8]) -> Result<Pdf> {
    Pdf::open(bytes.to_vec().into())
}

/// The PDF `bytes` with only `pages`, from 0, in this order, a page as
/// often as it is named: the pages and copies of a printout.
pub fn select_pages(bytes: &[u8], pages: &[usize]) -> Result<Vec<u8>> {
    extract_pages(&open(bytes)?, pages)
}

/// The PDF `bytes` with what prints of its annotations and form fields
/// drawn into its pages, for print systems that put them in the wrong
/// place; nothing if no page has any. It must open without a password.
pub fn draw_annotations_to_print(bytes: &[u8]) -> Result<Option<Vec<u8>>> {
    let pdf = open(bytes)?;
    if pdf.needs_password() {
        return Err(Error::PasswordProtected);
    }
    let mut any = false;
    for index in 0..pdf.page_count() {
        any |= annots(&pdf.page(index)?)
            .iter()
            .any(|annot| subtype(annot) != "Link");
    }
    if !any {
        return Ok(None);
    }
    flatten(&pdf, Shown::Printed)?;
    Ok(Some(pdf.write(&anew())))
}

/// How many pages the PDF `bytes` has, which must open without a password.
pub fn count_pages(bytes: &[u8]) -> Result<usize> {
    let pdf = open(bytes)?;
    if pdf.needs_password() {
        return Err(Error::PasswordProtected);
    }
    Ok(pdf.page_count())
}

/// Options for writing a file that starts afresh.
fn anew() -> WriteOptions {
    WriteOptions {
        drop_unused: true,
        renumber: true,
        ..WriteOptions::default()
    }
}

pub(crate) fn extract_pages(pdf: &Pdf, pages: &[usize]) -> Result<Vec<u8>> {
    Ok(extracted(pdf, pages)?.write(&anew()))
}

fn extracted(pdf: &Pdf, pages: &[usize]) -> Result<Pdf> {
    if pages.is_empty() {
        return Err(Error::NoPages);
    }
    let copy = Pdf::new();
    let mut graft = Graft::new(&copy);
    copy_pages(&copy, &mut graft, 0, pdf, pages)?;
    if let Some(intents) = pdf.catalog().get("OutputIntents") {
        copy.catalog().put("OutputIntents", graft.copy(&intents));
    }
    // Which layers are hidden, or they would all show.
    if let Some(layers) = pdf.catalog().get("OCProperties") {
        copy.catalog().put("OCProperties", graft.copy(&layers));
    }
    Ok(copy)
}

/// Whether PDFium leaves out an annotation that has something to show: form
/// fields, and what the file has no drawing for but prev can draw.
pub(crate) fn is_left_out(annot: &Object) -> bool {
    subtype(annot) == "Widget" || lacks_look(annot)
}

/// Whether the file has no drawing for an annotation that prev can draw.
pub(crate) fn lacks_look(annot: &Object) -> bool {
    match subtype(annot).as_str() {
        "Widget" => pdf_fields::lacks_look(annot),
        "" | "Link" | "Popup" => false,
        _ => annot.get("AP").and_then(|looks| looks.get("N")).is_none(),
    }
}

/// The tiling patterns of a page that lay hundreds of copies over each
/// other, each with its size over its step. PDFium draws every one, which
/// can take hours.
fn crowded_patterns(page: &Object) -> Vec<(Object, [f64; 2])> {
    let patterns = page
        .get_inheritable("Resources")
        .and_then(|resources| resources.get("Pattern"));
    let mut crowded = Vec::new();
    for (_, pattern) in patterns.iter().flat_map(Object::entries) {
        let Some([x0, y0, x1, y1]) = pattern.get("BBox").and_then(|bounds| bounds.numbers()) else {
            continue;
        };
        let copies = |key: &str, size: f64| {
            let step = pattern.get(key).and_then(|step| step.real());
            size.abs() / step.unwrap_or(size).abs().max(1e-9)
        };
        let copies = [copies("XStep", x1 - x0), copies("YStep", y1 - y0)];
        if copies[0].max(1.0) * copies[1].max(1.0) > MOST_COPIES {
            crowded.push((pattern, copies));
        }
    }
    crowded
}

/// How many copies of a pattern may cover one spot.
const MOST_COPIES: f64 = 256.0;

pub(crate) fn has_crowded_patterns(page: &Object) -> bool {
    !crowded_patterns(page).is_empty()
}

/// Leaves out most copies of patterns that lie over each other.
fn thin_out(page: &Object) {
    let most = MOST_COPIES.sqrt();
    for (pattern, copies) in crowded_patterns(page) {
        for (key, copies) in ["XStep", "YStep"].into_iter().zip(copies) {
            if copies > most
                && let Some(step) = pattern.get(key).and_then(|step| step.real())
            {
                let step = step.abs().max(1e-9) * (copies / most).ceil();
                pattern.put(key, page.pdf().real(step as f32));
            }
        }
    }
}

/// A file of one page for PDFium to draw: a copy of `page` with the
/// annotations `keep` accepts and drawings for those without, and with the
/// page's own contents or without them.
pub(crate) fn page_copy(
    page: &Object,
    keep: &dyn Fn(&Object) -> bool,
    contents: bool,
) -> Result<Pdf> {
    let source = page.pdf();
    let pdf = Pdf::new();
    let mut graft = Graft::new(&pdf);
    let copy = copy_page(&pdf, &mut graft, page, contents);
    thin_out(&copy);
    pdf.insert_page(0, &copy)?;
    let space = PageSpace::of(&copy);
    let list = pdf.array();
    let mut draws_fields = false;
    for annot in annots(page) {
        let subtype = subtype(&annot);
        if matches!(subtype.as_str(), "Popup" | "Link") || !keep(&annot) {
            continue;
        }
        let dict = copy_dict(&pdf, &mut graft, &annot, &["P", "Parent", "Popup", "IRT"]);
        if dict.get("NM").is_none()
            && let Some(number) = annot.number()
        {
            // The copy has another number, but is still the same one.
            dict.put("NM", pdf.text(&format!("object-{number}")));
        }
        let copied = pdf.add(&dict);
        if subtype == "Widget" {
            if lacks_look(&annot) {
                for key in FIELD_KEYS {
                    if let Some(value) = annot.get_inheritable(key) {
                        copied.put(key, graft.copy(&value));
                    }
                }
                if !draws_fields && let Some(form) = source.catalog().get("AcroForm") {
                    let form = copy_dict(
                        &pdf,
                        &mut graft,
                        &form,
                        &["Fields", "XFA", "CO", "NeedAppearances"],
                    );
                    pdf.catalog().put("AcroForm", form);
                }
                draws_fields = true;
                pdf_fields::draw(&copied);
            }
            // PDFium leaves form fields to its own form filling.
            copied.put("Subtype", pdf.name("Stamp"));
        } else if lacks_look(&annot)
            && let Some(look) = missing_look(&copied, space)
        {
            put_look(&copied, space, look);
        }
        list.push(copied);
    }
    copy.put("Annots", list);
    // Which layers are hidden.
    if let Some(layers) = source.catalog().get("OCProperties") {
        pdf.catalog().put("OCProperties", graft.copy(&layers));
    }
    Ok(pdf)
}

/// A PDF of one page of `size` points filled by `image`, for marking up
/// an image with the PDF tools.
pub fn image_document(image: &Bitmap, size: Size) -> Result<Vec<u8>> {
    image_page(image, size, Rect::new(0.0, 0.0, size.width, size.height))
}

/// A PDF of one page of `size` points with `image` as large as fits,
/// centered, for adding an image to a document as a page.
pub fn image_page_document(image: &Bitmap, size: Size) -> Result<Vec<u8>> {
    let (width, height) = (image.width.max(1) as f32, image.height.max(1) as f32);
    let scale = (size.width / width).min(size.height / height);
    let (width, height) = (width * scale, height * scale);
    let (left, bottom) = ((size.width - width) / 2.0, (size.height - height) / 2.0);
    image_page(
        image,
        size,
        Rect::new(left, bottom, left + width, bottom + height),
    )
}

fn image_page(image: &Bitmap, size: Size, place: Rect) -> Result<Vec<u8>> {
    let mut document = PictureDocument::new();
    document.add(image, size, place)?;
    document.finish()
}

/// A PDF made a page at a time, each page showing a picture, as a
/// printout of what is not a PDF.
pub struct PictureDocument(Pdf);

impl Default for PictureDocument {
    fn default() -> Self {
        Self::new()
    }
}

impl PictureDocument {
    pub fn new() -> Self {
        Self(Pdf::new())
    }

    /// Adds a page of `size` points with `image` drawn in `place`, in
    /// points from the page's bottom left.
    pub fn add(&mut self, image: &Bitmap, size: Size, place: Rect) -> Result<()> {
        let pdf = &self.0;
        let page = pdf.new_page(pdf.page_count(), size)?;
        let images = pdf.dict();
        images.put("Im", add_image(pdf, image));
        let resources = pdf.dict();
        resources.put("XObject", images);
        page.put("Resources", resources);
        let contents = format!(
            "q {} 0 0 {} {} {} cm /Im Do Q",
            place.width(),
            place.height(),
            place.x0,
            place.y0
        );
        page.put("Contents", pdf.add_stream(contents.into_bytes(), None));
        Ok(())
    }

    /// The pages added, as a PDF file's bytes.
    pub fn finish(self) -> Result<Vec<u8>> {
        Ok(self.0.write(&anew()))
    }
}

fn crop_box(page: &Object) -> CropBox {
    let rect = page.get("CropBox").and_then(|rect| rect.numbers());
    CropBox(rect.map(|rect: [f64; 4]| rect.map(|value| value as f32)))
}

pub(crate) fn crop_page(pdf: &Pdf, page: usize, rect: Rect) -> Result<CropBox> {
    let page = pdf.page(page)?;
    let [mut x0, mut y0, mut x1, mut y1] = PageSpace::of(&page).rect_to_page(rect);
    if let Some([a, b, c, d]) = page
        .get_inheritable("MediaBox")
        .and_then(|media| media.numbers())
    {
        (x0, y0) = (x0.max(a.min(c)), y0.max(b.min(d)));
        (x1, y1) = (x1.min(a.max(c)), y1.min(b.max(d)));
    }
    if x1 - x0 < 1.0 || y1 - y0 < 1.0 {
        return Err(Error::CropOutsidePage);
    }
    let before = crop_box(&page);
    let crop = [x0, y0, x1, y1].map(|value| value as f32);
    page.put("CropBox", pdf.numbers(&crop));
    Ok(before)
}

pub(crate) fn set_crop_box(pdf: &Pdf, page: usize, crop: &CropBox) -> Result<CropBox> {
    let page = pdf.page(page)?;
    let before = crop_box(&page);
    match crop.0 {
        Some(rect) => page.put("CropBox", pdf.numbers(&rect)),
        None => page.delete("CropBox"),
    }
    Ok(before)
}

pub(crate) fn export(pdf: &Pdf, options: &ExportOptions) -> Result<Vec<u8>> {
    let password = options
        .password
        .clone()
        .filter(|password| !password.is_empty());
    let write = WriteOptions { password, ..anew() };
    // Reducing and choosing pages work on a copy, so the open document
    // keeps its images and pages.
    let copy = match &options.pages {
        Some(pages) => extracted(pdf, pages)?,
        None if options.reduce.is_some() || options.flatten => {
            open(&pdf.write(&WriteOptions::default()))?
        }
        None => return Ok(pdf.write(&write)),
    };
    if options.flatten {
        flatten(&copy, Shown::OnScreen)?;
    }
    if let Some(reduce) = options.reduce {
        reduce_images(&copy, reduce)?;
    }
    Ok(copy.write(&write))
}

/// The stream that shows an annotation as it is now.
pub(crate) fn current_look(annot: &Object) -> Option<Object> {
    let look = annot.get("AP")?.get("N")?;
    if look.is_stream() {
        return Some(look);
    }
    let state = annot
        .get("AS")
        .and_then(|state| state.name())
        .unwrap_or_else(|| b"Off".to_vec());
    look.get(&state).filter(Object::is_stream)
}

/// How a form's own coordinates go to the page when an annotation shows it
/// in its rect.
pub(crate) fn look_matrix(annot: &Object, form: &Object) -> Option<[f64; 6]> {
    let [x0, y0, x1, y1] = annot.get("Rect")?.numbers()?;
    let (left, right) = (x0.min(x1), x0.max(x1));
    let (low, high) = (y0.min(y1), y0.max(y1));
    let [bx0, by0, bx1, by1] = form.get("BBox")?.numbers()?;
    let [a, b, c, d, e, f] = form
        .get("Matrix")
        .and_then(|matrix| matrix.numbers())
        .unwrap_or([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    let corners = [(bx0, by0), (bx1, by0), (bx0, by1), (bx1, by1)]
        .map(|(x, y)| (a * x + c * y + e, b * x + d * y + f));
    let least = |values: [f64; 4]| values.into_iter().fold(f64::INFINITY, f64::min);
    let most = |values: [f64; 4]| values.into_iter().fold(f64::NEG_INFINITY, f64::max);
    let (xs, ys) = (corners.map(|(x, _)| x), corners.map(|(_, y)| y));
    let (width, height) = (most(xs) - least(xs), most(ys) - least(ys));
    let scale_x = if width > 0.0 {
        (right - left) / width
    } else {
        1.0
    };
    let scale_y = if height > 0.0 {
        (high - low) / height
    } else {
        1.0
    };
    Some([
        scale_x,
        0.0,
        0.0,
        scale_y,
        left - least(xs) * scale_x,
        low - least(ys) * scale_y,
    ])
}

/// Which annotations flattening draws.
#[derive(Clone, Copy, PartialEq)]
enum Shown {
    /// Those on the screen, but no redaction marks not yet applied.
    OnScreen,
    /// Those that print, redaction marks too.
    Printed,
}

impl Shown {
    fn draws(self, subtype: &str, flags: i32) -> bool {
        match self {
            _ if subtype == "Popup" || flags & HIDDEN != 0 => false,
            Self::OnScreen => subtype != "Redact" && flags & NO_VIEW == 0,
            Self::Printed => flags & PRINT != 0,
        }
    }
}

/// Draws every annotation and form field that is `shown` into its page's
/// content, and removes them all but links.
fn flatten(pdf: &Pdf, shown: Shown) -> Result<()> {
    for index in 0..pdf.page_count() {
        let page = pdf.page(index)?;
        if page.get("Annots").is_none() {
            continue;
        }
        let space = PageSpace::of(&page);
        let list = pdf.array();
        let forms = pdf.dict();
        let mut drawn = String::new();
        for annot in annots(&page) {
            let subtype = subtype(&annot);
            if subtype == "Link" {
                list.push(annot.clone());
                continue;
            }
            let flags = annot.get("F").and_then(|flags| flags.int()).unwrap_or(0);
            if !shown.draws(&subtype, flags) {
                continue;
            }
            if lacks_look(&annot) {
                if subtype == "Widget" {
                    pdf_fields::draw(&annot);
                } else if let Some(look) = missing_look(&annot, space) {
                    put_look(&annot, space, look);
                }
            }
            let Some(form) = current_look(&annot).filter(|form| form.number().is_some()) else {
                continue;
            };
            let Some(matrix) = look_matrix(&annot, &form) else {
                continue;
            };
            if form.get("Subtype").is_none() {
                form.put("Subtype", pdf.name("Form"));
            }
            let name = format!("PrevLook{}", forms.entries().len());
            let matrix = matrix.map(|value| number(value as f32)).join(" ");
            drawn += &format!("q {matrix} cm /{name} Do Q\n");
            forms.put(&name, form);
        }
        match list.len() {
            0 => page.delete("Annots"),
            _ => page.put("Annots", list),
        }
        if !drawn.is_empty() {
            draw_over(&page, &forms, &drawn);
        }
    }
    // The fields are drawn now; the form would only list empty entries.
    pdf.catalog().delete("AcroForm");
    Ok(())
}

/// Adds `content`, which uses `forms`, after the page's own.
pub(crate) fn draw_over(page: &Object, forms: &Object, content: &str) {
    let pdf = page.pdf();
    let resources = page
        .get_inheritable("Resources")
        .map_or_else(|| pdf.dict(), |resources| resources.copy());
    let known = resources
        .get("XObject")
        .map_or_else(|| pdf.dict(), |known| known.copy());
    for (name, form) in forms.entries() {
        known.put(name, form);
    }
    resources.put("XObject", known);
    page.put("Resources", resources);
    let own = match page.get("Contents") {
        Some(contents) if contents.is_array() => contents.items(),
        Some(contents) => vec![contents],
        None => Vec::new(),
    };
    // What the page's own content leaves changed is put back.
    let mut text = Vec::new();
    for part in &own {
        text.extend(part.stream().unwrap_or_default());
        text.push(b'\n');
    }
    let (mut depth, mut missing) = (0_usize, 0_usize);
    for operation in Operations::new(&text) {
        match &operation.operator[..] {
            b"q" => depth += 1,
            b"Q" if depth > 0 => depth -= 1,
            b"Q" => missing += 1,
            _ => {}
        }
    }
    let contents = pdf.array();
    let before = "q\n".repeat(missing + 1);
    contents.push(pdf.add_stream(before.into_bytes(), None));
    for part in own {
        contents.push(part);
    }
    let after = format!("\n{}{content}", "Q\n".repeat(depth + 1));
    contents.push(pdf.add_stream(after.into_bytes(), None));
    page.put("Contents", contents);
}

fn name(object: &Object, key: &str) -> Option<Vec<u8>> {
    let value = object.get(key)?;
    match value.is_array() {
        // A filter array with one entry.
        true if value.len() == 1 => value.at(0)?.name(),
        true => None,
        false => value.name(),
    }
}

/// Color components of an image's color space, for the ones prev can
/// write as JPEG: gray and RGB, device or ICC based.
fn components(image: &Object) -> Option<u8> {
    let space = image.get("ColorSpace")?;
    if let Some(name) = space.name() {
        return match &name[..] {
            b"DeviceGray" | b"G" => Some(1),
            b"DeviceRGB" | b"RGB" => Some(3),
            _ => None,
        };
    }
    if space.len() == 2 && space.at(0)?.name()? == b"ICCBased" {
        return match space.at(1)?.get("N")?.int()? {
            1 => Some(1),
            3 => Some(3),
            _ => None,
        };
    }
    None
}

/// The image's pixels, 8 bits per component, when prev can recompress it.
fn image_pixels(image: &Object, width: u32, height: u32, components: u8) -> Option<Vec<u8>> {
    if image.get("BitsPerComponent")?.int()? != 8 {
        return None;
    }
    let length = width as usize * height as usize * components as usize;
    match name(image, "Filter").as_deref() {
        Some(b"DCTDecode") => {
            let raw = image.raw_stream().ok()?;
            let decoded =
                image::load_from_memory_with_format(&raw, image::ImageFormat::Jpeg).ok()?;
            let pixels = match components {
                1 => decoded.into_luma8().into_raw(),
                _ => decoded.into_rgb8().into_raw(),
            };
            (pixels.len() == length).then_some(pixels)
        }
        Some(b"FlateDecode") | None => {
            let pixels = image.stream().ok()?;
            (pixels.len() >= length).then(|| pixels[..length].to_vec())
        }
        _ => None,
    }
}

/// Makes one image smaller, in place, so every page using it gains.
/// Returns whether it changed.
fn reduce_image(image: &Object, max_side: f32, quality: u8) -> Result<bool> {
    let int = |key: &str| image.get(key).and_then(|value| value.int());
    let (Some(width), Some(height)) = (int("Width"), int("Height")) else {
        return Ok(false);
    };
    let (width, height) = (width.max(0) as u32, height.max(0) as u32);
    // Stencil masks, color key masks and decode arrays do not survive
    // JPEG; small images gain nothing.
    let unsuitable = image
        .get("ImageMask")
        .is_some_and(|mask| mask.bool() == Some(true))
        || image.get("Mask").is_some_and(|mask| mask.is_array())
        || image.get("Decode").is_some()
        || u64::from(width) * u64::from(height) < 64 * 64;
    let Some(components) = components(image).filter(|_| !unsuitable) else {
        return Ok(false);
    };
    let is_jpeg = name(image, "Filter").as_deref() == Some(b"DCTDecode");
    let scale = (max_side / width.max(height) as f32).min(1.0);
    if is_jpeg && scale > 0.9 {
        return Ok(false);
    }
    let Some(pixels) = image_pixels(image, width, height, components) else {
        return Ok(false);
    };
    let new_width = ((width as f32 * scale).round() as u32).max(1);
    let new_height = ((height as f32 * scale).round() as u32).max(1);
    let filter = image::imageops::FilterType::Triangle;
    let (pixels, color) = if components == 1 {
        let gray = image::GrayImage::from_raw(width, height, pixels)
            .ok_or_else(|| Error::Engine("image size mismatch".into()))?;
        let gray = if scale < 1.0 {
            image::imageops::resize(&gray, new_width, new_height, filter)
        } else {
            gray
        };
        (gray.into_raw(), image::ExtendedColorType::L8)
    } else {
        let rgb = image::RgbImage::from_raw(width, height, pixels)
            .ok_or_else(|| Error::Engine("image size mismatch".into()))?;
        let rgb = if scale < 1.0 {
            image::imageops::resize(&rgb, new_width, new_height, filter)
        } else {
            rgb
        };
        (rgb.into_raw(), image::ExtendedColorType::Rgb8)
    };
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, quality.clamp(1, 100))
        .encode(&pixels, new_width, new_height, color)
        .map_err(|error| Error::Engine(error.to_string()))?;
    let before = image.raw_stream().map_or(usize::MAX, |raw| raw.len());
    if jpeg.len() as f32 > before as f32 * 0.9 {
        return Ok(false);
    }
    let pdf = image.pdf();
    image.set_stream(jpeg);
    image.put("Filter", pdf.name("DCTDecode"));
    image.put("Width", pdf.int(new_width as i32));
    image.put("Height", pdf.int(new_height as i32));
    image.put("BitsPerComponent", pdf.int(8));
    Ok(true)
}

/// Finds the images in `resources`, those in forms and patterns too.
fn collect_images(resources: &Object, seen: &mut HashSet<i32>, images: &mut Vec<Object>) {
    for kind in ["XObject", "Pattern"] {
        let Some(entries) = resources.get(kind) else {
            continue;
        };
        for (_, object) in entries.entries() {
            if !object.number().is_some_and(|number| seen.insert(number)) {
                continue;
            }
            if name(&object, "Subtype").as_deref() == Some(b"Image") {
                images.push(object);
            } else if let Some(resources) = object.get("Resources")
                && seen.len() < 100_000
            {
                collect_images(&resources, seen, images);
            }
        }
    }
}

/// Downsamples and recompresses the images on every page. An image's
/// size limit comes from the first page using it: its longer side may
/// have `dpi` pixels per inch of the page's longer side.
pub(crate) fn reduce_images(pdf: &Pdf, reduce: Reduce) -> Result<usize> {
    let mut seen = HashSet::new();
    let mut reduced = 0;
    for index in 0..pdf.page_count() {
        let page = pdf.page(index)?;
        let size = PageSpace::of(&page).size();
        let max_side = size.width.max(size.height) / 72.0 * reduce.dpi;
        let mut images = Vec::new();
        if let Some(resources) = page.get_inheritable("Resources") {
            collect_images(&resources, &mut seen, &mut images);
        }
        for image in images {
            if reduce_image(&image, max_side, reduce.quality)? {
                reduced += 1;
            }
        }
    }
    Ok(reduced)
}
