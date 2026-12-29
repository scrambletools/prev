//! The Windows package the Microsoft Store installs prev as.

use std::path::{Path, PathBuf};

pub fn active() -> bool {
    family_name().is_some()
}

pub fn family_name() -> Option<String> {
    platform::family_name()
}

pub fn app_id() -> Option<String> {
    platform::app_id()
}

/// The folder, as every program sees it, of what the package writes to `%LOCALAPPDATA%`.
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
