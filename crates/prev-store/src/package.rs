//! The Windows package prev runs from when the Microsoft Store installed
//! it. The Store updates its apps itself, and Windows keeps new files a
//! packaged app writes under `AppData` in the package's own folder, where
//! other programs do not find them.
//!
//! Asked at run time, as the Store's package holds the same prev.exe as
//! the installer. Elsewhere there is never a package.

use std::path::{Path, PathBuf};

/// Whether prev runs from a Windows package.
pub fn active() -> bool {
    family_name().is_some()
}

/// The package's name with its publisher's id, which Windows names the
/// package's folder by.
pub fn family_name() -> Option<String> {
    platform::family_name()
}

/// The id Windows knows the packaged app by, as in its default apps.
pub fn app_id() -> Option<String> {
    platform::app_id()
}

/// Where Windows keeps what the package `family` writes under `local`,
/// the `%LOCALAPPDATA%` folder: files written here are where every
/// program sees them.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn own_local(local: &Path, family: &str) -> PathBuf {
    local
        .join("Packages")
        .join(family)
        .join("LocalCache")
        .join("Local")
}

#[cfg(not(windows))]
mod platform {
    pub fn family_name() -> Option<String> {
        None
    }

    pub fn app_id() -> Option<String> {
        None
    }
}

#[cfg(windows)]
mod platform {
    #![allow(unsafe_code)]

    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::Storage::Packaging::Appx::{
        GetCurrentApplicationUserModelId, GetCurrentPackageFamilyName,
    };

    pub fn family_name() -> Option<String> {
        // SAFETY: `read` passes a buffer and its length.
        read(|length, buffer| unsafe { GetCurrentPackageFamilyName(length, buffer) })
    }

    pub fn app_id() -> Option<String> {
        // SAFETY: as above.
        read(|length, buffer| unsafe { GetCurrentApplicationUserModelId(length, buffer) })
    }

    /// The name `ask` writes to a buffer whose length it is given; both
    /// names are shorter than 256 characters. `None` without a package.
    fn read(ask: impl Fn(*mut u32, *mut u16) -> u32) -> Option<String> {
        let mut buffer = [0u16; 256];
        let mut length = buffer.len() as u32;
        if ask(&mut length, buffer.as_mut_ptr()) != ERROR_SUCCESS {
            return None;
        }
        let end = buffer.iter().position(|&unit| unit == 0)?;
        Some(String::from_utf16_lossy(&buffer[..end]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tests_run_outside_a_package() {
        assert!(!active());
        assert_eq!(app_id(), None);
    }

    #[test]
    fn a_package_has_a_folder_of_its_own() {
        assert_eq!(
            own_local(Path::new("Local"), "Name_abc"),
            Path::new("Local/Packages/Name_abc/LocalCache/Local")
        );
    }
}
