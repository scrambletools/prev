//! prev's file dialogs, which are the system's own.

use std::path::PathBuf;

use scramble_system::files::{Choice, Dialog, File, Photos};

use crate::filetype;

pub mod phone;

/// Whether files are chosen and saved as on a phone.
pub const ON_PHONE: bool = cfg!(any(target_os = "android", target_os = "ios"));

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
    files.into_iter().map(path).collect()
}

/// Asks for a picture to put in a document, starting in `folder`. Cancelling yields `None`.
pub async fn choose_picture(folder: Option<PathBuf>) -> Result<Option<PathBuf>, String> {
    let choice = Choice {
        photos: crate::fl!("dialog-photos"),
        files: crate::fl!("dialog-files"),
        cancel: crate::fl!("common-cancel"),
    };
    let chosen = Dialog::new(crate::fl!("dialog-choose-picture"))
        .photos_or_files(Photos::Pictures, choice)
        .kind(
            crate::fl!("dialog-filter-images"),
            &[IMAGES, SVG].concat(),
            &[filetype::IMAGE_MIME_TYPES, filetype::SVG_MIME_TYPES].concat(),
        )
        .folder(folder)
        .one();
    chosen.await?.map(path).transpose()
}

/// Asks for a folder, starting in `current`. Cancelling yields `None`.
pub async fn choose_folder(
    title: String,
    current: Option<PathBuf>,
) -> Result<Option<PathBuf>, String> {
    Dialog::new(title).folder(current).whole_folder().await
}

/// Asks for a picture on a phone, in the looks of the app. Cancelling yields `None`.
pub async fn choose_photo(title: String, dark: bool) -> Result<Option<File>, String> {
    let choice = Choice {
        photos: crate::fl!("dialog-photos"),
        files: crate::fl!("dialog-files"),
        cancel: crate::fl!("common-cancel"),
    };
    Dialog::new(title)
        .kind(crate::fl!("dialog-filter-images"), &[], &["image/*"])
        .photos_or_files(Photos::Pictures, choice)
        .dark(dark)
        .one()
        .await
}

/// Asks where to save a file, suggesting `name`, starting in `folder`. Cancelling yields `None`.
pub async fn save_file(
    title: String,
    name: String,
    folder: Option<PathBuf>,
) -> Result<Option<PathBuf>, String> {
    if ON_PHONE {
        let folder = phone::fresh("made").map_err(|error| error.to_string())?;
        return Ok(Some(folder.join(name)));
    }
    let saved = Dialog::new(title).folder(folder).save(&name).await?;
    Ok(saved.map(|saved| saved.file.path))
}

/// Gives files just written where [`save_file`] said to the person, which only a phone has to. False if they declined.
pub async fn hand_over(written: Vec<PathBuf>) -> Result<bool, String> {
    if ON_PHONE {
        phone::hand_over(written).await
    } else {
        Ok(true)
    }
}

/// A file just written, once the person has it; an empty path if they declined.
pub async fn handed_over(
    written: impl Future<Output = Result<Result<PathBuf, String>, impl Sized>>,
) -> Result<PathBuf, String> {
    let stopped = |_| Err(crate::fl!("export-stopped"));
    let path = written.await.unwrap_or_else(stopped)?;
    if !ON_PHONE {
        return Ok(path);
    }
    let name = path.file_name().map(PathBuf::from).unwrap_or_default();
    let kept = hand_over(vec![path]).await?;
    Ok(if kept { name } else { PathBuf::new() })
}

/// Gives a picture just written to another app in place of keeping it, with `share`.
pub async fn given(
    share: bool,
    written: impl Future<Output = Result<Result<PathBuf, String>, impl Sized>>,
) -> Result<PathBuf, String> {
    if !share {
        return handed_over(written).await;
    }
    let stopped = |_| Err(crate::fl!("export-stopped"));
    crate::device::share(&written.await.unwrap_or_else(stopped)?)?;
    Ok(PathBuf::new())
}

fn path(file: File) -> Result<PathBuf, String> {
    if ON_PHONE {
        crate::original::take(&file).map_err(|error| error.to_string())
    } else {
        Ok(file.path)
    }
}
