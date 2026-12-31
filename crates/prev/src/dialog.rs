//! prev's file dialogs, which are the system's own.

use std::path::PathBuf;

use scramble_system::files::{Dialog, File};

use crate::filetype;

const PDF: &[&str] = &["pdf"];
const IMAGES: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "webp", "avif", "heic", "heif", "bmp", "ico", "tif", "tiff",
    "tga", "pnm", "pbm", "pgm", "ppm", "qoi", "hdr", "exr", "jp2", "dng", "cr2", "cr3", "crw",
    "raf", "nef", "nrw", "orf", "rw2", "pef", "arw", "sr2", "srf", "srw", "x3f",
];
const SVG: &[&str] = &["svg", "svgz"];

/// Asks the user for files to open. Cancelling yields an empty list.
pub async fn open_files() -> Result<Vec<PathBuf>, String> {
    let extensions = [
        PDF,
        IMAGES,
        SVG,
        filetype::MARKDOWN_EXTENSIONS,
        filetype::TEXT_EXTENSIONS,
    ];
    let types = [
        filetype::PDF_MIME_TYPES,
        filetype::IMAGE_MIME_TYPES,
        filetype::SVG_MIME_TYPES,
        filetype::MARKDOWN_MIME_TYPES,
        filetype::TEXT_MIME_TYPES,
    ];
    let names = [
        crate::fl!("dialog-filter-pdf"),
        crate::fl!("dialog-filter-images"),
        crate::fl!("dialog-filter-svg"),
        crate::fl!("dialog-filter-markdown"),
        crate::fl!("dialog-filter-text"),
    ];
    let all = Dialog::new(crate::fl!("dialog-open")).kind(
        crate::fl!("dialog-filter-all"),
        &extensions.concat(),
        &types.concat(),
    );
    let dialog = names
        .into_iter()
        .zip(extensions)
        .zip(types)
        .fold(all, |dialog, ((name, extensions), types)| {
            dialog.kind(name, extensions, types)
        });
    let files = dialog.several().await?;
    Ok(files.into_iter().map(|file| file.path).collect())
}

/// Asks for a picture to put in a document, starting in `folder`. Cancelling yields `None`.
pub async fn choose_picture(folder: Option<PathBuf>) -> Result<Option<PathBuf>, String> {
    let chosen = Dialog::new(crate::fl!("dialog-choose-picture"))
        .kind(
            crate::fl!("dialog-filter-images"),
            &[IMAGES, SVG].concat(),
            &[filetype::IMAGE_MIME_TYPES, filetype::SVG_MIME_TYPES].concat(),
        )
        .folder(folder)
        .one();
    Ok(chosen.await?.map(path))
}

/// Asks for a folder, starting in `current`. Cancelling yields `None`.
pub async fn choose_folder(
    title: String,
    current: Option<PathBuf>,
) -> Result<Option<PathBuf>, String> {
    Dialog::new(title).folder(current).whole_folder().await
}

/// Asks where to save a file, suggesting `name`, starting in `folder`. Cancelling yields `None`.
pub async fn save_file(
    title: String,
    name: String,
    folder: Option<PathBuf>,
) -> Result<Option<PathBuf>, String> {
    let saved = Dialog::new(title).folder(folder).save(&name).await?;
    Ok(saved.map(|saved| path(saved.file)))
}

fn path(file: File) -> PathBuf {
    file.path
}
