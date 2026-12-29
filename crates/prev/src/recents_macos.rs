//! Recent files on macOS: the Dock's list and File > Open Recent.

#![allow(unsafe_code)]

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use objc2::rc::Retained;
use objc2::runtime::{NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSDocumentController, NSMenu, NSMenuDelegate, NSMenuItem, NSWorkspace,
};
use objc2_foundation::{NSInteger, NSSize, NSString, NSURL};

type Handler = Box<dyn Fn(PathBuf) + Send>;
static HANDLER: Mutex<Option<Handler>> = Mutex::new(None);

thread_local! {
    /// The Open Recent menu's delegate; the menu holds it weakly.
    static DELEGATE: RefCell<Option<Retained<RecentMenu>>> = const { RefCell::new(None) };
}

/// Calls `handler` with each file chosen from File > Open Recent.
pub fn set_handler(handler: impl Fn(PathBuf) + Send + 'static) {
    *HANDLER.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(handler));
}

/// Adds `path` to the top of the recent files, unless it is temporary; main thread only.
pub fn note(path: &Path) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    if !crate::recents::remembering() || crate::recents::is_disposable(path) || !path.is_file() {
        return;
    }
    let Some(url) = file_url(path) else {
        return;
    };
    NSDocumentController::sharedDocumentController(mtm).noteNewRecentDocumentURL(&url);
}

/// Empties the system's list; main thread only.
pub fn clear() {
    if let Some(mtm) = MainThreadMarker::new() {
        // SAFETY: no sender is needed.
        unsafe { NSDocumentController::sharedDocumentController(mtm).clearRecentDocuments(None) };
    }
}

/// A file URL for `path` from its bytes, so names that are not UTF-8 work.
fn file_url(path: &Path) -> Option<Retained<NSURL>> {
    use std::os::unix::ffi::OsStrExt;
    let bytes = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
    // SAFETY: a NUL-terminated path that outlives the call.
    let url = unsafe {
        NSURL::fileURLWithFileSystemRepresentation_isDirectory_relativeToURL(
            std::ptr::NonNull::new(bytes.as_ptr().cast_mut())?,
            false,
            None,
        )
    };
    Some(url)
}

/// The path of the file `url` names, from its bytes.
fn url_path(url: &NSURL) -> PathBuf {
    use std::os::unix::ffi::OsStrExt;
    // SAFETY: a file URL's path, NUL-terminated, valid while `url` lives.
    let bytes = unsafe { std::ffi::CStr::from_ptr(url.fileSystemRepresentation().as_ptr()) };
    PathBuf::from(std::ffi::OsStr::from_bytes(bytes.to_bytes()))
}

/// Each file's name, with as many folders as tell it from others of the same name, nearest first.
fn titles(paths: &[PathBuf]) -> Vec<String> {
    let name = |path: &Path, depth: usize| {
        let mut parts = path
            .iter()
            .rev()
            .map(|part| part.to_string_lossy().into_owned());
        let file = parts.next().unwrap_or_default();
        let folders: Vec<String> = parts.take(depth).collect();
        if folders.is_empty() {
            file
        } else {
            format!("{file} — {}", folders.join(" ‹ "))
        }
    };
    paths
        .iter()
        .map(|path| {
            let others: Vec<&PathBuf> = paths
                .iter()
                .filter(|other| *other != path && other.file_name() == path.file_name())
                .collect();
            let depth = (0..path.iter().count())
                .find(|&depth| {
                    others
                        .iter()
                        .all(|other| name(other, depth) != name(path, depth))
                })
                .unwrap_or(0);
            name(path, depth)
        })
        .collect()
}

define_class!(
    /// Fills File > Open Recent as it opens, and answers its items.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "PrevRecentMenu"]
    #[ivars = String]
    struct RecentMenu;

    unsafe impl NSObjectProtocol for RecentMenu {}

    unsafe impl NSMenuDelegate for RecentMenu {
        #[unsafe(method(menuNeedsUpdate:))]
        fn menu_needs_update(&self, menu: &NSMenu) {
            self.fill(menu);
        }
    }

    impl RecentMenu {
        #[unsafe(method(openRecent:))]
        fn open_recent(&self, item: &NSMenuItem) {
            let Some(object) = item.representedObject() else {
                return;
            };
            let Ok(url) = object.downcast::<NSURL>() else {
                return;
            };
            // Access to the file in the App Sandbox, until prev quits.
            // SAFETY: the URL is one macOS keeps for this list.
            unsafe { url.startAccessingSecurityScopedResource() };
            let path = url_path(&url);
            if let Some(handler) = &*HANDLER.lock().unwrap_or_else(|e| e.into_inner()) {
                handler(path);
            }
        }

        #[unsafe(method(clearRecent:))]
        fn clear_recent(&self, _item: &NSMenuItem) {
            crate::recents::clear();
        }
    }
);

impl RecentMenu {
    fn fill(&self, menu: &NSMenu) {
        let mtm = self.mtm();
        menu.removeAllItems();
        let urls = NSDocumentController::sharedDocumentController(mtm).recentDocumentURLs();
        let paths: Vec<(Retained<NSURL>, PathBuf)> = urls
            .iter()
            .map(|url| {
                let path = url_path(&url);
                (url, path)
            })
            .collect();
        let titles = titles(
            &paths
                .iter()
                .map(|(_, path)| path.clone())
                .collect::<Vec<_>>(),
        );
        let workspace = NSWorkspace::sharedWorkspace();
        for ((url, _), title) in paths.iter().zip(&titles) {
            let item = menu_item(mtm, title, Some(sel!(openRecent:)));
            unsafe { item.setTarget(Some(self)) };
            unsafe { item.setRepresentedObject(Some(url)) };
            let Some(name) = url.path() else {
                continue;
            };
            let icon = workspace.iconForFile(&name);
            icon.setSize(NSSize::new(16.0, 16.0));
            item.setImage(Some(&icon));
            show_image(&item);
            menu.addItem(&item);
        }
        if !paths.is_empty() {
            menu.addItem(&NSMenuItem::separatorItem(mtm));
        }
        let action = (!paths.is_empty()).then_some(sel!(clearRecent:));
        let clear = menu_item(mtm, self.ivars(), action);
        if action.is_some() {
            unsafe { clear.setTarget(Some(self)) };
        }
        menu.addItem(&clear);
    }
}

/// Shows `item`'s icon on macOS 27 and later, whose menus hide images unless asked.
fn show_image(item: &NSMenuItem) {
    let setter = sel!(setPreferredImageVisibility:);
    if item.respondsToSelector(setter) {
        const VISIBLE: NSInteger = 1;
        // SAFETY: the item answers the selector, which takes an NSInteger.
        let _: () = unsafe { msg_send![item, setPreferredImageVisibility: VISIBLE] };
    }
}

fn menu_item(
    mtm: MainThreadMarker,
    title: &str,
    action: Option<objc2::runtime::Sel>,
) -> Retained<NSMenuItem> {
    unsafe {
        NSMenuItem::initWithTitle_action_keyEquivalent(
            NSMenuItem::alloc(mtm),
            &NSString::from_str(title),
            action,
            &NSString::new(),
        )
    }
}

/// Puts File > Open Recent after the item at `after` in the installed menu bar's File menu.
pub fn install_menu(title: &str, clear: &str, after: isize) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let app = NSApplication::sharedApplication(mtm);
    let Some(file) = app
        .mainMenu()
        .and_then(|bar| bar.itemAtIndex(1))
        .and_then(|item| item.submenu())
    else {
        return;
    };
    let delegate: Retained<RecentMenu> = {
        let this = RecentMenu::alloc(mtm).set_ivars(clear.to_owned());
        unsafe { msg_send![super(this), init] }
    };
    let recent = NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str(title));
    recent.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    // A first fill, so the menu shows as having items before it opens.
    delegate.fill(&recent);
    let item = menu_item(mtm, title, None);
    item.setSubmenu(Some(&recent));
    file.insertItem_atIndex(&item, after + 1);
    DELEGATE.with(|slot| *slot.borrow_mut() = Some(delegate));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn titled(paths: &[&str]) -> Vec<String> {
        titles(&paths.iter().map(PathBuf::from).collect::<Vec<_>>())
    }

    #[test]
    fn names_alone_when_they_differ() {
        assert_eq!(
            titled(&["/a/one.pdf", "/b/two.pdf"]),
            ["one.pdf", "two.pdf"]
        );
    }

    #[test]
    fn same_names_show_their_folders() {
        assert_eq!(
            titled(&["/a/Week 2/report.pdf", "/a/Week 3/report.pdf", "/c/x.png"]),
            ["report.pdf — Week 2", "report.pdf — Week 3", "x.png"]
        );
    }

    #[test]
    fn same_folders_show_more_of_the_path() {
        assert_eq!(
            titled(&["/ClientA/Scans/report.pdf", "/ClientB/Scans/report.pdf"]),
            [
                "report.pdf — Scans ‹ ClientA",
                "report.pdf — Scans ‹ ClientB"
            ]
        );
    }
}
