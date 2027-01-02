//! A desktop opens files by their paths. This is for trying the phone's interface on one.

use std::path::{Path, PathBuf};

pub fn share(path: &Path, media_type: &str) -> Result<(), String> {
    println!("prev: shares {} as {media_type}", path.display());
    Ok(())
}

pub fn print(path: &Path, title: &str) -> Result<(), String> {
    println!("prev: prints {} as {title}", path.display());
    Ok(())
}

pub fn keep_several(_: &[(PathBuf, &str)]) -> Result<bool, String> {
    Ok(false)
}
