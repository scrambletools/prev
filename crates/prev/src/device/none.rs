//! A desktop opens files by their paths. This is for trying the phone's interface on one.

use std::path::{Path, PathBuf};

use scramble_system::files::File;

pub fn keep_access(file: &File) -> Option<String> {
    Some(file.address().into_owned())
}

pub fn regain(access: &str) -> Option<PathBuf> {
    Some(access.into())
}

pub fn let_go(_: &str) {}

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
