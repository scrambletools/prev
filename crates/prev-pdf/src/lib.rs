//! PDF engine interface and its PDFium implementation.

pub mod annotation;
mod appearance;
mod arabic;
mod content;
pub mod engine;
mod erase;
mod fonts;
pub mod geometry;
pub mod ink;
mod lines;
mod measure;
mod object;

pub use appearance::{dash, text_size};
pub use fonts::standard as page_fonts;
pub use pdf_pages::{
    PictureDocument, count_pages, draw_annotations_to_print, image_document, image_page_document,
    select_pages,
};
pub mod page_colors;
pub mod pages;
mod pdf_annotations;
mod pdf_fields;
mod pdf_pages;
pub mod pdfium;
pub mod pdfium_engine;
pub mod recognize;
mod redact;
pub mod rich;
mod tesseract;
pub mod text;
mod tidy;
mod typeset;
pub mod worker;
