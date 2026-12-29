//! Crash-safe file replacement: write a sibling temp file, fsync, rename.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

static TEMP_COUNTER: AtomicU32 = AtomicU32::new(0);

/// Replaces `path` with `contents` so readers see either the old or the new
/// file, never a partial one. An existing file keeps its permissions.
pub fn write(path: &Path, contents: &[u8]) -> io::Result<()> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let existing_mode = fs::metadata(path)
        .ok()
        .map(|metadata| metadata.permissions());
    let temp_path = temp_sibling(path);

    let result = (|| {
        write_new(&temp_path, contents, existing_mode.clone())?;
        replace(&temp_path, path)?;
        sync_folder(parent)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp_path);
    }
    #[cfg(target_os = "macos")]
    if let Err(error) = &result
        && error.kind() == io::ErrorKind::PermissionDenied
    {
        return replacement::write(path, contents, existing_mode);
    }
    result
}

/// Writes `contents` to a new file at `path`, through to the disk.
fn write_new(path: &Path, contents: &[u8], permissions: Option<fs::Permissions>) -> io::Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o644);
    let mut file = options.open(path)?;
    file.write_all(contents)?;
    if let Some(permissions) = permissions {
        file.set_permissions(permissions)?;
    }
    file.sync_all()
}

/// Files prev may write in folders it may not, as in the App Sandbox,
/// where the user gives it a file and not what is beside it. macOS has a
/// folder on the same disk for the new file to wait in.
#[cfg(target_os = "macos")]
mod replacement {
    use std::fs;
    use std::io;
    use std::path::Path;

    use objc2_foundation::{
        NSError, NSFileManager, NSFileManagerItemReplacementOptions, NSSearchPathDirectory,
        NSSearchPathDomainMask, NSURL,
    };

    fn failed(error: impl AsRef<NSError>) -> io::Error {
        io::Error::other(error.as_ref().localizedDescription().to_string())
    }

    pub fn write(
        path: &Path,
        contents: &[u8],
        permissions: Option<fs::Permissions>,
    ) -> io::Result<()> {
        let denied = || io::Error::from(io::ErrorKind::PermissionDenied);
        let url = NSURL::from_file_path(path).ok_or_else(denied)?;
        let manager = NSFileManager::defaultManager();
        let folder = manager
            .URLForDirectory_inDomain_appropriateForURL_create_error(
                NSSearchPathDirectory::ItemReplacementDirectory,
                NSSearchPathDomainMask::UserDomainMask,
                Some(&url),
                true,
            )
            .map_err(failed)?;
        let folder = folder.to_file_path().ok_or_else(denied)?;
        let result = (|| {
            let new = folder.join(path.file_name().ok_or_else(denied)?);
            super::write_new(&new, contents, permissions)?;
            if fs::rename(&new, path).is_ok() {
                return Ok(());
            }
            let new = NSURL::from_file_path(&new).ok_or_else(denied)?;
            manager
                .replaceItemAtURL_withItemAtURL_backupItemName_options_resultingItemURL_error(
                    &url,
                    &new,
                    None,
                    NSFileManagerItemReplacementOptions::UsingNewMetadataOnly,
                    None,
                )
                .map_err(failed)
        })();
        let _ = fs::remove_dir_all(&folder);
        result
    }
}

#[cfg(not(windows))]
fn replace(from: &Path, to: &Path) -> io::Result<()> {
    fs::rename(from, to)
}

/// Windows refuses to replace a file another program has open, often
/// only for a moment (a virus scanner, a thumbnailer), so try a few times
/// before saying so.
#[cfg(windows)]
fn replace(from: &Path, to: &Path) -> io::Result<()> {
    let mut tries = 0;
    loop {
        match fs::rename(from, to) {
            Err(error) if error.kind() == io::ErrorKind::PermissionDenied && tries < 10 => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
                return Err(io::Error::new(
                    error.kind(),
                    format!("{} is open in another program", to.display()),
                ));
            }
            result => return result,
        }
    }
}

/// Makes the rename itself durable. Windows cannot open a folder as a
/// file, and its renames are written through by NTFS.
#[cfg(unix)]
fn sync_folder(folder: &Path) -> io::Result<()> {
    match fs::File::open(folder) {
        Ok(folder) => folder.sync_all(),
        // macOS lets an app opened on a file in a protected folder, such
        // as Documents, replace the file but not open the folder. The
        // rename has happened by then, so the save stands.
        Err(error)
            if cfg!(target_os = "macos") && error.kind() == io::ErrorKind::PermissionDenied =>
        {
            Ok(())
        }
        Err(error) => Err(error),
    }
}

#[cfg(not(unix))]
fn sync_folder(_folder: &Path) -> io::Result<()> {
    Ok(())
}

fn temp_sibling(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy())
        .unwrap_or_default();
    let unique = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    path.with_file_name(format!(".{name}.prev-{}-{unique}.tmp", std::process::id()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_and_replaces() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("doc.pdf");
        write(&path, b"first").unwrap();
        write(&path, b"second").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"second");
        let leftovers: Vec<_> = fs::read_dir(dir.path()).unwrap().collect();
        assert_eq!(leftovers.len(), 1, "no temp files left behind");
    }

    #[cfg(unix)]
    #[test]
    fn keeps_existing_permissions() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("private.pdf");
        fs::write(&path, b"old").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        write(&path, b"new").unwrap();
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }

    #[test]
    fn failure_leaves_original_intact() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("missing-dir").join("doc.pdf");
        assert!(write(&path, b"data").is_err());
        let target = dir.path().join("target");
        fs::create_dir(&target).unwrap();
        assert!(
            write(&target, b"data").is_err(),
            "cannot replace a directory"
        );
        assert!(target.is_dir());
        assert_eq!(
            fs::read_dir(dir.path()).unwrap().count(),
            1,
            "temp file cleaned up"
        );
    }
}
