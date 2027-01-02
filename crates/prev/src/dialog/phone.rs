//! Files on a phone. One chosen may have no path, so prev works with a copy, and one prev makes is handed over once written.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use scramble_system::files::{Dialog, File};

/// A new folder that is gone after the app starts again.
pub fn fresh(kind: &str) -> io::Result<PathBuf> {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let count = COUNT.fetch_add(1, Ordering::Relaxed);
    let folder = copies().join(format!("{kind}-{count}"));
    fs::create_dir_all(&folder)?;
    Ok(folder)
}

pub fn copies() -> PathBuf {
    copies_of(crate::device::laptop::number())
}

/// Android may empty its folder for caches at any time, also while a file in it is edited.
pub fn kept() -> PathBuf {
    let home = prev_store::paths::home().filter(|_| cfg!(target_os = "android"));
    home.unwrap_or_else(std::env::temp_dir)
}

pub fn copies_of(window: u32) -> PathBuf {
    let name = match window {
        0 => "opened".to_owned(),
        _ => format!("opened-{window}"),
    };
    kept().join(name)
}

/// Copies the file to where prev can read it. Android has the decoders for HEIC and AVIF that prev does not carry.
pub fn local(file: &File) -> io::Result<PathBuf> {
    let folder = fresh("file")?;
    let decoded = file
        .media_type
        .as_deref()
        .is_some_and(|kind| kind.starts_with("image/hei") || kind == "image/avif");
    if decoded {
        file.save_png(&folder)
    } else {
        file.copy_to(&folder)
    }
}

/// Asks where one file goes. Several go to a folder in Android's Downloads, and all of them to prev's folder on an iPhone. False if that was cancelled.
pub async fn hand_over(written: Vec<PathBuf>) -> Result<bool, String> {
    let several = written.len() > 1;
    let written = match written.first() {
        _ if several && crate::device::keep_several(&written)? => return Ok(true),
        // Android asks for each file.
        Some(first) if several && cfg!(target_os = "android") => {
            let archive = first.with_extension("zip");
            fs::write(&archive, zip(&written).map_err(|error| error.to_string())?)
                .map_err(|error| error.to_string())?;
            vec![archive]
        }
        _ => written,
    };
    for path in written {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let dialog = Dialog::new(crate::fl!("common-save")).kind("", &[], &[media_type(&path)]);
        let Some(saved) = dialog.save(&name).await? else {
            return Ok(false);
        };
        copy(&path, &saved.file).map_err(|error| error.to_string())?;
    }
    Ok(true)
}

fn copy(from: &Path, to: &File) -> io::Result<()> {
    io::copy(&mut fs::File::open(from)?, &mut to.write()?)?;
    Ok(())
}

pub fn media_type(path: &Path) -> &'static str {
    let extension = path
        .extension()
        .map(|extension| extension.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    match extension.as_str() {
        "pdf" => "application/pdf",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "tif" | "tiff" => "image/tiff",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        "svg" => "image/svg+xml",
        "zip" => "application/zip",
        "html" => "text/html",
        "md" | "markdown" => "text/markdown",
        "txt" => "text/plain",
        _ => "application/octet-stream",
    }
}

/// The files in one archive, not made smaller, as pictures are already.
fn zip(files: &[PathBuf]) -> io::Result<Vec<u8>> {
    let mut archive = Vec::new();
    let mut listing = Vec::new();
    let too_large = || io::Error::other("the files are too large for one archive");
    let size = |length: usize| u32::try_from(length).map_err(|_| too_large());
    for path in files {
        let bytes = fs::read(path)?;
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let start = size(archive.len())?.to_le_bytes();
        // Version 2.0, names in UTF-8, stored, and 1 January 1980.
        let mut about = vec![20, 0, 0, 8, 0, 0, 0, 0, 33, 0];
        about.extend(checksum(&bytes).to_le_bytes());
        about.extend(size(bytes.len())?.to_le_bytes());
        about.extend(size(bytes.len())?.to_le_bytes());
        about.extend(
            u16::try_from(name.len())
                .map_err(|_| too_large())?
                .to_le_bytes(),
        );
        about.extend([0, 0]);
        archive.extend(b"PK\x03\x04");
        archive.extend(&about);
        archive.extend(name.as_bytes());
        archive.extend(&bytes);
        listing.extend(b"PK\x01\x02\x14\x00");
        listing.extend(&about);
        listing.extend([0; 10]);
        listing.extend(start);
        listing.extend(name.as_bytes());
    }
    let start = size(archive.len())?;
    let count = u16::try_from(files.len()).map_err(|_| too_large())?;
    archive.extend(&listing);
    archive.extend(b"PK\x05\x06\0\0\0\0");
    archive.extend(count.to_le_bytes());
    archive.extend(count.to_le_bytes());
    archive.extend(size(listing.len())?.to_le_bytes());
    archive.extend(start.to_le_bytes());
    archive.extend([0, 0]);
    Ok(archive)
}

fn checksum(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(u32::MAX, |sum, byte| {
        (0..8).fold(sum ^ u32::from(*byte), |sum, _| {
            (sum >> 1) ^ (0xedb8_8320 & (sum & 1).wrapping_neg())
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_archive_holds_the_files() {
        assert_eq!(checksum(b"123456789"), 0xcbf4_3926);
        let folder = tempfile::tempdir().unwrap();
        let files = ["page-1.png", "Seite-ä.png"].map(|name| folder.path().join(name));
        for (file, text) in files.iter().zip(["one", "second"]) {
            fs::write(file, text).unwrap();
        }
        let archive = zip(&files).unwrap();
        let end = &archive[archive.len() - 22..];
        let listing = u32::from_le_bytes(end[16..20].try_into().unwrap()) as usize;
        assert_eq!(&archive[listing..listing + 4], b"PK\x01\x02");
        let path = folder.path().join("all.zip");
        fs::write(&path, &archive).unwrap();
        let script = "import sys,zipfile; z=zipfile.ZipFile(sys.argv[1]); assert z.testzip() is None; print([z.read(n) for n in z.namelist()], z.namelist()[1])";
        let read = std::process::Command::new("python3")
            .args(["-X", "utf8", "-c", script])
            .arg(&path)
            .output();
        if let Ok(read) = read {
            let said = String::from_utf8_lossy(&read.stdout).into_owned();
            assert!(said.contains("[b'one', b'second'] Seite-ä.png"), "{said}");
        }
    }
}
