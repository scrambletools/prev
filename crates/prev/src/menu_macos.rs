//! The macOS menu bar, laid out like Preview's: the app menu, then File,
//! Edit, View, Go, Tools and Window. Each item runs the same action as
//! its shortcut, and shows that shortcut.
//!
//! A menu item with a key equivalent takes the key before the window
//! sees it. Cut, Copy, Paste and Select All are therefore the system's
//! own items, which only take their keys when something answers
//! `copy:` and the like; prev's window does not, so the keys reach its
//! text fields, pages and images as before. Items show the shortcuts in
//! effect, the settings' `[keys]` included.
//!
//! The recent files are prev's own list, under File > Open Recent. The
//! Dock shows them too, from the copy AppKit keeps for it.

#![allow(unsafe_code)]

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use iced::keyboard::key::Named;
use muda::accelerator::{Accelerator, Code, Modifiers};
use muda::{AboutMetadata, IsMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use objc2::MainThreadMarker;
use objc2_app_kit::NSDocumentController;
use objc2_foundation::NSURL;

use crate::recents::Recent;
use crate::shortcuts::{self, Action};

/// What was chosen in the menu bar.
#[derive(Debug, Clone)]
pub enum Chosen {
    Action(Action),
    /// A file under File > Open Recent.
    Recent(PathBuf),
    ClearRecent,
}

thread_local! {
    /// The menu bar in use; AppKit only borrows it.
    static MENU: RefCell<Option<Menu>> = const { RefCell::new(None) };
    /// The item that closes what is in front: a tab, or a window with one.
    static CLOSE: RefCell<Option<MenuItem>> = const { RefCell::new(None) };
    /// File > Open Recent, and the files it lists, newest first.
    static RECENT: RefCell<Option<Submenu>> = const { RefCell::new(None) };
    static RECENT_FILES: RefCell<Vec<PathBuf>> = const { RefCell::new(Vec::new()) };
}

type Handler = Box<dyn Fn(Chosen) + Send>;
static HANDLER: Mutex<Option<Handler>> = Mutex::new(None);

/// Calls `handler` with what each menu item chosen stands for.
pub fn set_handler(handler: impl Fn(Chosen) + Send + 'static) {
    *HANDLER.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(handler));
    MenuEvent::set_event_handler(Some(|event: MenuEvent| {
        if event.id.as_ref() == PRIVACY {
            crate::portal::open_url(PRIVACY_POLICY);
            return;
        }
        let id = event.id.as_ref();
        let chosen = if let Some(path) = id.strip_prefix(RECENT_FILE) {
            Chosen::Recent(PathBuf::from(path))
        } else if id == CLEAR_RECENT {
            Chosen::ClearRecent
        } else if let Some((_, action)) = ACTIONS.iter().find(|(known, _)| *known == id) {
            Chosen::Action(*action)
        } else {
            return;
        };
        if let Some(handler) = &*HANDLER.lock().unwrap_or_else(|e| e.into_inner()) {
            handler(chosen);
        }
    }));
}

/// The ids of the files under Open Recent are this and their path.
const RECENT_FILE: &str = "recent:";
const CLEAR_RECENT: &str = "clear-recent";

/// The item for the privacy policy, which the Mac App Store asks each app
/// to link to.
const PRIVACY: &str = "privacy";
const PRIVACY_POLICY: &str = "https://prev.run/privacy";

/// Menu item id and action. Each item shows the action's shortcut in
/// effect, from the settings' `[keys]` or the defaults.
const ACTIONS: &[(&str, Action)] = &[
    ("settings", Action::Settings),
    ("quit", Action::Quit),
    ("open", Action::Open),
    ("close", Action::CloseWindow),
    ("export", Action::Export),
    ("print", Action::Print),
    ("undo", Action::Undo),
    ("redo", Action::Redo),
    ("copy", Action::Copy),
    ("paste", Action::Paste),
    ("select-all", Action::SelectAll),
    ("find", Action::Find),
    ("find-next", Action::FindNext),
    ("find-previous", Action::FindPrevious),
    ("hide-sidebar", Action::HideSidebar),
    ("thumbnails", Action::Thumbnails),
    ("contents", Action::Contents),
    ("notes", Action::NotesSidebar),
    ("bookmarks", Action::BookmarksSidebar),
    ("search-results", Action::SearchResults),
    ("zoom-in", Action::ZoomIn),
    ("zoom-out", Action::ZoomOut),
    ("actual-size", Action::ActualSize),
    ("zoom-to-fit", Action::ZoomToFit),
    ("inspector", Action::Inspector),
    ("slideshow", Action::Slideshow),
    ("next-page", Action::NextPage),
    ("previous-page", Action::PreviousPage),
    ("go-to-page", Action::GoToPage),
    ("back", Action::Back),
    ("forward", Action::Forward),
    ("new-tab", Action::NewTab),
    ("next-tab", Action::NextTab),
    ("previous-tab", Action::PreviousTab),
    ("move-tab", Action::MoveTab),
    ("merge-windows", Action::MergeWindows),
    ("split-view", Action::SplitView),
    ("other-side", Action::OtherSide),
    ("link-scrolling", Action::LinkScrolling),
    ("bookmark", Action::ToggleBookmark),
    ("markup", Action::ShowMarkup),
    ("rotate-left", Action::RotateLeft),
    ("rotate-right", Action::RotateRight),
    ("crop", Action::Crop),
    ("adjust-color", Action::AdjustColor),
];

/// The key equivalent for `action`'s shortcut, when it has one a menu can
/// show.
fn accelerator(action: Action) -> Option<Accelerator> {
    let binding = shortcuts::binding(action)?;
    let mut modifiers = Modifiers::empty();
    if binding.command() {
        modifiers |= Modifiers::META;
    }
    if binding.shift() {
        modifiers |= Modifiers::SHIFT;
    }
    if binding.alt() {
        modifiers |= Modifiers::ALT;
    }
    let code = match (binding.character(), binding.named()) {
        (Some(character), _) => character_code(character)?,
        (None, Some(named)) => named_code(named)?,
        (None, None) => return None,
    };
    Some(Accelerator::new(modifiers, code))
}

fn character_code(character: &str) -> Option<Code> {
    let mut chars = character.chars();
    let (Some(character), None) = (chars.next(), chars.next()) else {
        return None;
    };
    const LETTERS: [Code; 26] = [
        Code::KeyA,
        Code::KeyB,
        Code::KeyC,
        Code::KeyD,
        Code::KeyE,
        Code::KeyF,
        Code::KeyG,
        Code::KeyH,
        Code::KeyI,
        Code::KeyJ,
        Code::KeyK,
        Code::KeyL,
        Code::KeyM,
        Code::KeyN,
        Code::KeyO,
        Code::KeyP,
        Code::KeyQ,
        Code::KeyR,
        Code::KeyS,
        Code::KeyT,
        Code::KeyU,
        Code::KeyV,
        Code::KeyW,
        Code::KeyX,
        Code::KeyY,
        Code::KeyZ,
    ];
    const DIGITS: [Code; 10] = [
        Code::Digit0,
        Code::Digit1,
        Code::Digit2,
        Code::Digit3,
        Code::Digit4,
        Code::Digit5,
        Code::Digit6,
        Code::Digit7,
        Code::Digit8,
        Code::Digit9,
    ];
    Some(match character {
        'a'..='z' => LETTERS[(character as u8 - b'a') as usize],
        '0'..='9' => DIGITS[(character as u8 - b'0') as usize],
        ',' => Code::Comma,
        '.' => Code::Period,
        '-' => Code::Minus,
        '=' => Code::Equal,
        '/' => Code::Slash,
        ';' => Code::Semicolon,
        '\'' => Code::Quote,
        '[' => Code::BracketLeft,
        ']' => Code::BracketRight,
        '\\' => Code::Backslash,
        '`' => Code::Backquote,
        ' ' => Code::Space,
        _ => return None,
    })
}

fn named_code(named: Named) -> Option<Code> {
    Some(match named {
        Named::ArrowUp => Code::ArrowUp,
        Named::ArrowDown => Code::ArrowDown,
        Named::ArrowLeft => Code::ArrowLeft,
        Named::ArrowRight => Code::ArrowRight,
        Named::Home => Code::Home,
        Named::End => Code::End,
        Named::PageUp => Code::PageUp,
        Named::PageDown => Code::PageDown,
        Named::Enter => Code::Enter,
        Named::Tab => Code::Tab,
        Named::Space => Code::Space,
        Named::Escape => Code::Escape,
        Named::Backspace => Code::Backspace,
        Named::Delete => Code::Delete,
        Named::Insert => Code::Insert,
        Named::F1 => Code::F1,
        Named::F2 => Code::F2,
        Named::F3 => Code::F3,
        Named::F4 => Code::F4,
        Named::F5 => Code::F5,
        Named::F6 => Code::F6,
        Named::F7 => Code::F7,
        Named::F8 => Code::F8,
        Named::F9 => Code::F9,
        Named::F10 => Code::F10,
        Named::F11 => Code::F11,
        Named::F12 => Code::F12,
        _ => return None,
    })
}

/// The item for action `id`, with its label and shortcut.
fn item(id: &str, label: String) -> MenuItem {
    let key = ACTIONS
        .iter()
        .find(|(candidate, _)| *candidate == id)
        .and_then(|(_, action)| accelerator(*action));
    MenuItem::with_id(id, label, true, key)
}

/// Copy, Paste and Select All: the system's own items while they keep
/// their standard shortcuts, so text fields still get those keys; prev's,
/// with the shortcut the settings give, when that changed.
fn standard(
    id: &str,
    label: String,
    system: fn(Option<&str>) -> PredefinedMenuItem,
    standard: Code,
) -> Box<dyn IsMenuItem> {
    let action = ACTIONS
        .iter()
        .find(|(candidate, _)| *candidate == id)
        .map(|(_, action)| *action);
    let unchanged = action
        .and_then(accelerator)
        .is_some_and(|key| key == Accelerator::new(Modifiers::META, standard));
    if unchanged {
        Box::new(system(Some(&label)))
    } else {
        Box::new(item(id, label))
    }
}

/// Builds the menu bar in the interface's language and puts it up.
/// Called at start and when the language changes; on the main thread.
pub fn install() {
    match build() {
        Ok(menu) => {
            menu.init_for_nsapp();
            MENU.with(|slot| *slot.borrow_mut() = Some(menu));
        }
        Err(error) => eprintln!("prev: no menu bar: {error}"),
    }
}

/// Names what Close closes: a tab while the window in front has several.
pub fn name_close(tab: bool) {
    let label = if tab {
        crate::fl!("tab-close")
    } else {
        crate::fl!("menu-close")
    };
    CLOSE.with(|slot| {
        if let Some(close) = &*slot.borrow()
            && close.text() != label
        {
            close.set_text(label);
        }
    });
}

/// How many files the system has apps list, as set in System Settings.
pub fn recent_count() -> usize {
    MainThreadMarker::new().map_or(0, |mtm| {
        NSDocumentController::sharedDocumentController(mtm).maximumRecentDocumentCount()
    })
}

/// Lists `files`, newest first, under File > Open Recent and in the menu
/// of the Dock icon. Called on the main thread.
pub fn show_recent(files: Vec<Recent>) {
    let files: Vec<PathBuf> = files.into_iter().map(|file| file.path).collect();
    show_in_dock(&files);
    RECENT_FILES.with(|slot| *slot.borrow_mut() = files);
    RECENT.with(|slot| {
        if let Some(menu) = &*slot.borrow() {
            while menu.remove_at(0).is_some() {}
            if let Err(error) = fill_recent(menu) {
                eprintln!("prev: could not list the recent files: {error}");
            }
        }
    });
}

/// Gives `files` to the system, which shows them in the Dock icon's menu,
/// also while prev is not running.
fn show_in_dock(files: &[PathBuf]) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let controller = NSDocumentController::sharedDocumentController(mtm);
    let listed: Vec<PathBuf> = controller
        .recentDocumentURLs()
        .iter()
        .filter_map(|url| url.to_file_path())
        .collect();
    if listed == files {
        return;
    }
    // A file the list has moves to the top when it is told again. One it
    // should no longer have can only go with all the others.
    if listed.iter().any(|path| !files.contains(path)) {
        // SAFETY: the sender may be left out.
        unsafe { controller.clearRecentDocuments(None) };
    }
    for path in files.iter().rev() {
        if let Some(url) = NSURL::from_file_path(path) {
            controller.noteNewRecentDocumentURL(&url);
        }
    }
}

fn fill_recent(menu: &Submenu) -> muda::Result<()> {
    RECENT_FILES.with(|slot| {
        let files = slot.borrow();
        for (path, name) in files.iter().zip(names(&files)) {
            let id = format!("{RECENT_FILE}{}", path.display());
            // The menu would take a single & as marking a letter.
            menu.append(&MenuItem::with_id(id, name.replace('&', "&&"), true, None))?;
        }
        if !files.is_empty() {
            menu.append(&PredefinedMenuItem::separator())?;
        }
        let label = crate::fl!("menu-clear-recent");
        menu.append(&MenuItem::with_id(
            CLEAR_RECENT,
            label,
            !files.is_empty(),
            None,
        ))
    })
}

/// The names to list `files` by, with their folder where two have the
/// same.
fn names(files: &[PathBuf]) -> Vec<String> {
    let name = |path: &Path| path.file_name().map(|name| name.display().to_string());
    files
        .iter()
        .map(|path| {
            let own = name(path).unwrap_or_else(|| path.display().to_string());
            let shared = files.iter().filter(|other| name(other) == name(path));
            match path.parent().and_then(name) {
                Some(folder) if shared.count() > 1 => format!("{own} \u{2014} {folder}"),
                _ => own,
            }
        })
        .collect()
}

fn build() -> muda::Result<Menu> {
    use crate::fl;
    let separator = PredefinedMenuItem::separator;
    let about = AboutMetadata {
        name: Some("prev".into()),
        version: Some(env!("CARGO_PKG_VERSION").into()),
        copyright: Some("© 2026 Scramble Tools LLC".into()),
        license: Some("GPL-3.0-or-later".into()),
        website: Some("https://prev.run".into()),
        ..AboutMetadata::default()
    };
    let privacy = MenuItem::with_id(PRIVACY, fl!("menu-privacy"), true, None);
    let app = Submenu::with_items(
        "prev",
        true,
        &[
            &PredefinedMenuItem::about(Some(&fl!("menu-about")), Some(about)),
            &separator(),
            &item("settings", fl!("menu-settings")),
            &separator(),
            &PredefinedMenuItem::services(Some(&fl!("menu-services"))),
            &separator(),
            &PredefinedMenuItem::hide(Some(&fl!("menu-hide"))),
            &PredefinedMenuItem::hide_others(Some(&fl!("menu-hide-others"))),
            &PredefinedMenuItem::show_all(Some(&fl!("menu-show-all"))),
            &separator(),
            &item("quit", fl!("menu-quit")),
        ],
    )?;
    if cfg!(feature = "app-store") {
        app.insert(&privacy, 1)?;
    }
    let close = item("close", fl!("menu-close"));
    CLOSE.with(|slot| *slot.borrow_mut() = Some(close.clone()));
    let recent = Submenu::new(fl!("menu-open-recent"), true);
    fill_recent(&recent)?;
    RECENT.with(|slot| *slot.borrow_mut() = Some(recent.clone()));
    let file = Submenu::with_items(
        fl!("menu-file"),
        true,
        &[
            &item("new-tab", fl!("tab-new")),
            &item("open", fl!("menu-open")),
            &recent,
            &close,
            &separator(),
            &item("export", fl!("menu-export")),
            &separator(),
            &item("print", fl!("menu-print")),
        ],
    )?;
    let copy = standard(
        "copy",
        fl!("menu-copy"),
        PredefinedMenuItem::copy,
        Code::KeyC,
    );
    let paste = standard(
        "paste",
        fl!("menu-paste"),
        PredefinedMenuItem::paste,
        Code::KeyV,
    );
    let select_all = standard(
        "select-all",
        fl!("menu-select-all"),
        PredefinedMenuItem::select_all,
        Code::KeyA,
    );
    let edit = Submenu::with_items(
        fl!("menu-edit"),
        true,
        &[
            &item("undo", fl!("menu-undo")),
            &item("redo", fl!("menu-redo")),
            &separator(),
            &PredefinedMenuItem::cut(Some(&fl!("menu-cut"))),
            copy.as_ref(),
            paste.as_ref(),
            select_all.as_ref(),
            &separator(),
            &item("find", fl!("menu-find")),
            &item("find-next", fl!("menu-find-next")),
            &item("find-previous", fl!("menu-find-previous")),
        ],
    )?;
    let view = Submenu::with_items(
        fl!("menu-view"),
        true,
        &[
            &item("hide-sidebar", fl!("menu-hide-sidebar")),
            &item("thumbnails", fl!("menu-thumbnails")),
            &item("contents", fl!("menu-contents")),
            &item("notes", fl!("menu-notes")),
            &item("bookmarks", fl!("menu-bookmarks")),
            &item("search-results", fl!("menu-search-results")),
            &separator(),
            &item("zoom-in", fl!("menu-zoom-in")),
            &item("zoom-out", fl!("menu-zoom-out")),
            &item("actual-size", fl!("menu-actual-size")),
            &item("zoom-to-fit", fl!("menu-zoom-to-fit")),
            &separator(),
            &item("inspector", fl!("menu-inspector")),
            &item("slideshow", fl!("menu-slideshow")),
            &PredefinedMenuItem::fullscreen(Some(&fl!("menu-full-screen"))),
        ],
    )?;
    let go = Submenu::with_items(
        fl!("menu-go"),
        true,
        &[
            &item("next-page", fl!("menu-next-page")),
            &item("previous-page", fl!("menu-previous-page")),
            &item("go-to-page", fl!("menu-go-to-page")),
            &separator(),
            &item("back", fl!("menu-back")),
            &item("forward", fl!("menu-forward")),
            &separator(),
            &item("bookmark", fl!("menu-bookmark")),
        ],
    )?;
    let tools = Submenu::with_items(
        fl!("menu-tools"),
        true,
        &[
            &item("markup", fl!("menu-markup")),
            &separator(),
            &item("rotate-left", fl!("menu-rotate-left")),
            &item("rotate-right", fl!("menu-rotate-right")),
            &item("crop", fl!("menu-crop")),
            &item("adjust-color", fl!("menu-adjust-color")),
        ],
    )?;
    let window = Submenu::with_items(
        fl!("menu-window"),
        true,
        &[
            &PredefinedMenuItem::minimize(Some(&fl!("menu-minimize"))),
            &PredefinedMenuItem::maximize(Some(&fl!("menu-zoom"))),
            &separator(),
            &item("previous-tab", fl!("tab-previous")),
            &item("next-tab", fl!("tab-next")),
            &item("move-tab", fl!("tab-to-window")),
            &item("merge-windows", fl!("tab-merge-windows")),
            &separator(),
            &item("split-view", fl!("split-view")),
            &item("other-side", fl!("split-other-side")),
            &item("link-scrolling", fl!("split-link-scrolling")),
            &separator(),
            &PredefinedMenuItem::bring_all_to_front(Some(&fl!("menu-bring-all-to-front"))),
        ],
    )?;
    let menu = Menu::new();
    for submenu in [&app, &file, &edit, &view, &go, &tools, &window] {
        menu.append(submenu)?;
    }
    window.set_as_windows_menu_for_nsapp();
    Ok(menu)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_with_the_same_name_show_their_folder() {
        let files = ["/a/one.pdf", "/b/two.pdf", "/c/one.pdf"].map(PathBuf::from);
        assert_eq!(
            names(&files),
            ["one.pdf \u{2014} a", "two.pdf", "one.pdf \u{2014} c"]
        );
    }
}
