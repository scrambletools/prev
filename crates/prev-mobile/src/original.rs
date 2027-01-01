//! The file a document was opened from. prev edits a copy, as a phone gives an app no room beside the file itself.

use std::fmt;
use std::hash::{DefaultHasher, Hasher};
use std::io::{self, Read, Write};
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use prev::fl;
use scramble_ui::mobile::File;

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
        write(&held.file, copy).map_err(refused)?;
        held.known = new;
        Ok(())
    }

    /// Writes what `copy` holds to `file`, which is saved to from now on.
    pub fn move_to(&self, file: File, copy: &Path) -> io::Result<()> {
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let known = print(std::fs::File::open(copy)?)?;
        write(&file, copy)?;
        *held = Held { file, known };
        Ok(())
    }
}

fn print(mut file: std::fs::File) -> io::Result<Print> {
    let mut hasher = DefaultHasher::new();
    let (mut length, mut buffer) = (0, vec![0; 1 << 16]);
    loop {
        match file.read(&mut buffer)? {
            0 => return Ok((length, hasher.finish())),
            read => {
                // In one piece per byte, as reads come in any size.
                buffer[..read]
                    .iter()
                    .for_each(|byte| hasher.write_u8(*byte));
                length += read as u64;
            }
        }
    }
}

fn write(file: &File, copy: &Path) -> io::Result<()> {
    let mut to = file.write()?;
    io::copy(&mut std::fs::File::open(copy)?, &mut to)?;
    to.flush()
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
}
