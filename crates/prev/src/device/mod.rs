//! What a phone's or tablet's system does with files: opening one again later, sharing and printing.

#[cfg_attr(target_os = "android", path = "android.rs")]
#[cfg_attr(target_os = "ios", path = "ios.rs")]
#[cfg_attr(not(any(target_os = "android", target_os = "ios")), path = "none.rs")]
#[allow(unsafe_code)]
mod platform;

/// What a computer that runs Android has beyond a phone: windows, and files dragged between them.
#[cfg_attr(target_os = "android", path = "laptop.rs")]
#[cfg_attr(not(target_os = "android"), path = "no_laptop.rs")]
#[allow(unsafe_code)]
pub mod laptop;

use std::path::{Path, PathBuf};

use scramble_system::files::File;
use scramble_system::sandbox;

use crate::dialog::phone;

/// What lets prev open the file again after it starts anew; `None` where the system gives it only for now.
pub fn keep_access(file: &File) -> Option<String> {
    let address = file.address();
    if cfg!(target_os = "ios") {
        prev_store::sandbox::bookmark(Path::new(&*address))
    } else if cfg!(target_os = "android") {
        let lent = address.starts_with("content://");
        let access = lent.then(|| sandbox::bookmark(Path::new(&*address)))??;
        String::from_utf8(access).ok()
    } else {
        Some(address.into_owned())
    }
}

/// Takes up access to a file again, which may have moved since.
pub fn regain(access: &str) -> Option<PathBuf> {
    if cfg!(target_os = "ios") {
        prev_store::sandbox::regain(access)
    } else if cfg!(target_os = "android") {
        sandbox::regain(access.as_bytes())
    } else {
        Some(access.into())
    }
}

/// Lets go of what [`keep_access`] kept.
pub fn let_go(access: &str) {
    sandbox::let_go(access.as_bytes());
}

/// Hands a copy of the file to another app the person chooses.
pub fn share(path: &Path) -> Result<(), String> {
    let copy = copied(path, "shared").map_err(|error| error.to_string())?;
    platform::share(&copy, phone::media_type(path))
}

/// Where on Android several files go at once.
pub const SEVERAL: &str = "Download/prev";

/// Puts files where the person finds them; false where the system has no such place without asking.
pub fn keep_several(files: &[PathBuf]) -> Result<bool, String> {
    let files: Vec<_> = files
        .iter()
        .map(|path| (path.clone(), phone::media_type(path)))
        .collect();
    platform::keep_several(&files)
}

/// Shows the system's print dialog for the PDF at `path`, which may go once this returns.
pub fn print(path: &Path, title: &str) -> Result<(), String> {
    let failed = |error: String| crate::fl!("print-failed", error = error);
    let copy = copied(path, "printed").map_err(|error| failed(error.to_string()))?;
    platform::print(&copy, title).map_err(failed)
}

fn copied(path: &Path, kind: &str) -> std::io::Result<PathBuf> {
    let copy = phone::fresh(kind)?.join(path.file_name().unwrap_or_default());
    std::fs::copy(path, &copy)?;
    Ok(copy)
}
