//! The file a document was opened from. prev edits a copy, as a phone gives an app no room beside the file itself.

use std::fmt;
use std::hash::{DefaultHasher, Hasher};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use scramble_system::files::File;

use crate::fl;

#[derive(Debug, Clone)]
pub enum Failure {
    /// Another app wrote the file after prev read it.
    Changed,
    Refused(String),
}

impl fmt::Display for Failure {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Changed => out.write_str(&fl!("phone-changed-elsewhere")),
            Self::Refused(why) => out.write_str(&fl!("phone-save-refused", reason = why.as_str())),
        }
    }
}

/// Tells contents apart without holding them.
type Print = (u64, u64);

struct Held {
    file: File,
    /// What the file holds, as far as prev knows.
    known: Print,
}

#[derive(Clone)]
pub struct Original(Arc<Mutex<Held>>);

impl Original {
    /// `copy` is the file as it was read.
    pub fn new(file: File, copy: &Path) -> io::Result<Self> {
        let known = print(std::fs::File::open(copy)?)?;
        Ok(Self(Arc::new(Mutex::new(Held { file, known }))))
    }

    /// Writes what `copy` holds now to the file, unless it is there already.
    pub fn save(&self, copy: &Path) -> Result<(), Failure> {
        let refused = |error: io::Error| Failure::Refused(error.to_string());
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let new = std::fs::File::open(copy).and_then(print).map_err(refused)?;
        if new == held.known {
            return Ok(());
        }
        if held.file.open().and_then(print).map_err(refused)? != held.known {
            return Err(Failure::Changed);
        }
        held.known = write(&held.file, copy).map_err(refused)?;
        Ok(())
    }

    /// Writes what `copy` holds to `file`, which is saved to from now on.
    pub fn move_to(&self, file: File, copy: &Path) -> io::Result<()> {
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let known = write(&file, copy)?;
        *held = Held { file, known };
        Ok(())
    }
}

struct Made {
    copy: PathBuf,
    file: File,
    known: PathBuf,
    shown: bool,
}

static MADE: Mutex<Vec<Made>> = Mutex::new(Vec::new());

fn made() -> MutexGuard<'static, Vec<Made>> {
    MADE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Copies the file to where prev edits it, or gives the copy shown already. Waits for the disk.
pub fn take(file: &File) -> io::Result<PathBuf> {
    let shown = made()
        .iter()
        .find(|made| made.shown && made.file.path == file.path)
        .map(|made| made.copy.clone());
    if let Some(copy) = shown {
        return Ok(copy);
    }
    let copy = prev_store::paths::canonical(&crate::dialog::phone::local(file)?);
    let known = if is_from_library(file) {
        once()
    } else {
        file.path.clone()
    };
    made().push(Made {
        copy: copy.clone(),
        file: file.clone(),
        known,
        shown: false,
    });
    Ok(copy)
}

/// The file `copy` was made from.
pub fn file_of(copy: &Path) -> Option<File> {
    let made = made();
    let made = made.iter().find(|made| made.copy == copy)?;
    Some(made.file.clone())
}

/// What prev remembers the document at `path` by.
pub fn known_as(path: &Path) -> PathBuf {
    let made = made();
    let copied = made.iter().find(|made| made.copy == path);
    copied.map_or(path, |made| &made.known).to_owned()
}

/// Tells whether a tab shows `copy`, which is forgotten when one no longer does.
pub fn show(copy: &Path, shown: bool) {
    let mut made = made();
    if shown {
        let copied = made.iter_mut().find(|made| made.copy == copy);
        copied.into_iter().for_each(|made| made.shown = true);
    } else {
        made.retain(|made| made.copy != copy);
    }
}

/// Whether the file can hold what is changed in the copy: not one from the photo library, or one the copy is in another format than.
pub fn takes_edits(file: &File, copy: &Path) -> bool {
    let converted = file.media_type.as_deref().is_some_and(|kind| {
        (kind.starts_with("image/hei") || kind == "image/avif")
            && copy.extension().is_some_and(|extension| extension == "png")
    });
    !is_from_library(file) && !converted
}

pub fn is_from_library(file: &File) -> bool {
    let address = file.path.to_string_lossy();
    file.path.starts_with(scramble_system::files::copies())
        || ["media/picker", "photopicker"]
            .iter()
            .any(|part| address.contains(part))
}

/// A name for a document that can't be opened again, so it takes no other one's versions.
pub fn once() -> PathBuf {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    PathBuf::from(format!("once/{}", now.unwrap_or_default().as_nanos()))
}

fn print(file: std::fs::File) -> io::Result<Print> {
    passed_on(file, &mut io::sink())
}

/// Copies what `file` holds, and says what that was.
fn passed_on(mut file: std::fs::File, to: &mut dyn Write) -> io::Result<Print> {
    let mut hasher = DefaultHasher::new();
    let (mut length, mut buffer) = (0, vec![0; 1 << 16]);
    loop {
        match file.read(&mut buffer)? {
            0 => return Ok((length, hasher.finish())),
            read => {
                to.write_all(&buffer[..read])?;
                // In one piece per byte, as reads come in any size.
                buffer[..read]
                    .iter()
                    .for_each(|byte| hasher.write_u8(*byte));
                length += read as u64;
            }
        }
    }
}

/// The copy may be written again meanwhile, so only what was read of it counts.
fn write(file: &File, copy: &Path) -> io::Result<Print> {
    let from = std::fs::File::open(copy)?;
    let mut to = file.write()?;
    let written = passed_on(from, &mut to)?;
    to.flush()?;
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &Path) -> File {
        File {
            path: path.to_owned(),
            name: None,
            size: None,
            media_type: None,
        }
    }

    #[test]
    fn saves_reach_the_file_until_another_app_changes_it() {
        let folder = std::env::temp_dir().join(format!("prev-original-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let [from, copy, other] = ["from", "copy", "other"].map(|name| folder.join(name));
        std::fs::write(&from, "one").unwrap();
        std::fs::write(&copy, "one").unwrap();
        let original = Original::new(file(&from), &copy).unwrap();
        std::fs::write(&copy, "two").unwrap();
        original.save(&copy).unwrap();
        assert_eq!(std::fs::read(&from).unwrap(), b"two");

        std::fs::write(&from, "theirs").unwrap();
        original.save(&copy).unwrap();
        std::fs::write(&copy, "three").unwrap();
        assert!(matches!(original.save(&copy), Err(Failure::Changed)));
        assert_eq!(std::fs::read(&from).unwrap(), b"theirs");

        original.move_to(file(&other), &copy).unwrap();
        std::fs::write(&copy, "four").unwrap();
        original.save(&copy).unwrap();
        assert_eq!(std::fs::read(&other).unwrap(), b"four");
        assert_eq!(std::fs::read(&from).unwrap(), b"theirs");
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_file_shown_is_not_copied_again() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("notes.md");
        std::fs::write(&path, "one").unwrap();
        let file = File {
            name: Some("notes.md".into()),
            ..file(&path)
        };
        let first = take(&file).unwrap();
        assert_ne!(take(&file).unwrap(), first);
        show(&first, true);
        assert_eq!(take(&file).unwrap(), first);
        assert_eq!(known_as(&first), path);
        assert_eq!(file_of(&first).unwrap().path, path);
        show(&first, false);
        assert!(file_of(&first).is_none());
        assert_eq!(known_as(&first), first);
    }
}
