//! The macOS menu bar, laid out like Preview's: the app menu, then File,
//! Edit, View, Go, Tools and Window. Each item runs the same action as
//! its shortcut, and shows that shortcut.
//!
//! An item's key never reaches the window. Copy, Paste and Select All
//! are therefore the system's own items, which only take their keys when
//! something answers `copy:` and the like; prev's window does not, so the
//! keys reach its text fields, pages and images. Items show the shortcuts
//! in effect, the settings' `[keys]` included.
//!
//! The recent files are prev's own list, under File > Open Recent. The
//! Dock shows them too, from the copy AppKit keeps for it.

#![allow(unsafe_code)]

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use iced::keyboard::{self, Modifiers};
use objc2::MainThreadMarker;
use objc2_app_kit::NSDocumentController;
use objc2_foundation::NSURL;
use scramble_ui::menu_bar::{self, About, Choice, Item, Key, Kind, Menu, System};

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

/// What the menu bar shows that changes while prev runs.
#[derive(Default)]
struct Shown {
    /// Whether Close closes a tab, as the window in front has several.
    closes_tab: bool,
    /// The files under File > Open Recent, newest first.
    recent: Vec<PathBuf>,
}

thread_local! {
    static SHOWN: RefCell<Shown> = const {
        RefCell::new(Shown { closes_tab: false, recent: Vec::new() })
    };
}

/// Calls `handler` with what each menu item chosen stands for.
pub fn set_handler(handler: impl Fn(Chosen) + Send + Sync + 'static) {
    menu_bar::on_chosen(move |id| {
        if id == PRIVACY {
            let page = crate::portal::open_uri(PRIVACY_POLICY.to_owned());
            std::thread::spawn(|| iced::futures::executor::block_on(page));
        } else if let Some(path) = id.strip_prefix(RECENT_FILE) {
            handler(Chosen::Recent(PathBuf::from(path)));
        } else if id == CLEAR_RECENT {
            handler(Chosen::ClearRecent);
        } else if let Some(action) = action(id) {
            handler(Chosen::Action(action));
        }
    });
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

fn action(id: &str) -> Option<Action> {
    ACTIONS
        .iter()
        .find(|(known, _)| *known == id)
        .map(|(_, action)| *action)
}

/// The key for `action`'s shortcut, when it has one a menu can show.
fn key(action: Action) -> Option<Key> {
    let binding = shortcuts::binding(action)?;
    let pressed = match (binding.character(), binding.named()) {
        (Some(character), _) => keyboard::Key::Character(character.into()),
        (None, Some(named)) => keyboard::Key::Named(named),
        (None, None) => return None,
    };
    let mut held = Modifiers::empty();
    held.set(Modifiers::LOGO, binding.command());
    held.set(Modifiers::SHIFT, binding.shift());
    held.set(Modifiers::ALT, binding.alt());
    menu_bar::key(&pressed, held)
}

/// The item for action `id`, with its label and shortcut.
fn item(id: &str, label: String) -> Item {
    Choice::new(id, label).key(action(id).and_then(key)).into()
}

/// Copy, Paste and Select All: the system's own items while they keep
/// their standard shortcuts, so text fields still get those keys; prev's,
/// with the shortcut the settings give, when that changed.
fn standard(id: &str, label: String, system: System, usual: char) -> Item {
    if action(id).and_then(key) == Some(Key::command(usual)) {
        Item::System(system, label)
    } else {
        item(id, label)
    }
}

/// Shows the menu bar in the interface's language, on the main thread.
pub fn install() {
    SHOWN.with(|shown| menu_bar::show(&menus(&shown.borrow())));
}

/// Names what Close closes: a tab while the window in front has several.
pub fn name_close(tab: bool) {
    let changed = SHOWN.with(|shown| shown.borrow().closes_tab != tab);
    if changed {
        SHOWN.with(|shown| shown.borrow_mut().closes_tab = tab);
        install();
    }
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
    SHOWN.with(|shown| shown.borrow_mut().recent = files);
    install();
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

fn recent_menu(files: &[PathBuf]) -> Item {
    let mut items: Vec<Item> = files
        .iter()
        .zip(names(files))
        .map(|(path, name)| Choice::new(format!("{RECENT_FILE}{}", path.display()), name).into())
        .collect();
    if !files.is_empty() {
        items.push(Item::Line);
    }
    let clear = Choice::new(CLEAR_RECENT, crate::fl!("menu-clear-recent"));
    items.push(clear.enabled_if(!files.is_empty()).into());
    Menu::new(crate::fl!("menu-open-recent"), items).into()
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

fn menus(shown: &Shown) -> Vec<Menu> {
    use crate::fl;
    let about = About {
        name: Some("prev".into()),
        version: Some(env!("CARGO_PKG_VERSION").into()),
        copyright: Some("© 2026 Scramble Tools LLC".into()),
    };
    let close = if shown.closes_tab {
        fl!("tab-close")
    } else {
        fl!("menu-close")
    };
    let mut app = Menu::new(
        "prev",
        vec![
            Item::About(fl!("menu-about"), about),
            Item::Line,
            item("settings", fl!("menu-settings")),
            Item::Line,
            Menu::new(fl!("menu-services"), Vec::new())
                .kind(Kind::Services)
                .into(),
            Item::Line,
            Item::System(System::Hide, fl!("menu-hide")),
            Item::System(System::HideOthers, fl!("menu-hide-others")),
            Item::System(System::ShowAll, fl!("menu-show-all")),
            Item::Line,
            item("quit", fl!("menu-quit")),
        ],
    );
    if cfg!(feature = "app-store") {
        let privacy = Choice::new(PRIVACY, fl!("menu-privacy"));
        app.items.insert(1, privacy.into());
    }
    let file = Menu::new(
        fl!("menu-file"),
        vec![
            item("new-tab", fl!("tab-new")),
            item("open", fl!("menu-open")),
            recent_menu(&shown.recent),
            item("close", close),
            Item::Line,
            item("export", fl!("menu-export")),
            Item::Line,
            item("print", fl!("menu-print")),
        ],
    );
    let edit = Menu::new(
        fl!("menu-edit"),
        vec![
            item("undo", fl!("menu-undo")),
            item("redo", fl!("menu-redo")),
            Item::Line,
            Item::System(System::Cut, fl!("menu-cut")),
            standard("copy", fl!("menu-copy"), System::Copy, 'c'),
            standard("paste", fl!("menu-paste"), System::Paste, 'v'),
            standard("select-all", fl!("menu-select-all"), System::SelectAll, 'a'),
            Item::Line,
            item("find", fl!("menu-find")),
            item("find-next", fl!("menu-find-next")),
            item("find-previous", fl!("menu-find-previous")),
        ],
    );
    let view = Menu::new(
        fl!("menu-view"),
        vec![
            item("hide-sidebar", fl!("menu-hide-sidebar")),
            item("thumbnails", fl!("menu-thumbnails")),
            item("contents", fl!("menu-contents")),
            item("notes", fl!("menu-notes")),
            item("bookmarks", fl!("menu-bookmarks")),
            item("search-results", fl!("menu-search-results")),
            Item::Line,
            item("zoom-in", fl!("menu-zoom-in")),
            item("zoom-out", fl!("menu-zoom-out")),
            item("actual-size", fl!("menu-actual-size")),
            item("zoom-to-fit", fl!("menu-zoom-to-fit")),
            Item::Line,
            item("inspector", fl!("menu-inspector")),
            item("slideshow", fl!("menu-slideshow")),
            Item::System(System::FullScreen, fl!("menu-full-screen")),
        ],
    );
    let go = Menu::new(
        fl!("menu-go"),
        vec![
            item("next-page", fl!("menu-next-page")),
            item("previous-page", fl!("menu-previous-page")),
            item("go-to-page", fl!("menu-go-to-page")),
            Item::Line,
            item("back", fl!("menu-back")),
            item("forward", fl!("menu-forward")),
            Item::Line,
            item("bookmark", fl!("menu-bookmark")),
        ],
    );
    let tools = Menu::new(
        fl!("menu-tools"),
        vec![
            item("markup", fl!("menu-markup")),
            Item::Line,
            item("rotate-left", fl!("menu-rotate-left")),
            item("rotate-right", fl!("menu-rotate-right")),
            item("crop", fl!("menu-crop")),
            item("adjust-color", fl!("menu-adjust-color")),
        ],
    );
    let window = Menu::new(
        fl!("menu-window"),
        vec![
            Item::System(System::Minimize, fl!("menu-minimize")),
            Item::System(System::Zoom, fl!("menu-zoom")),
            Item::Line,
            item("previous-tab", fl!("tab-previous")),
            item("next-tab", fl!("tab-next")),
            item("move-tab", fl!("tab-to-window")),
            item("merge-windows", fl!("tab-merge-windows")),
            Item::Line,
            item("split-view", fl!("split-view")),
            item("other-side", fl!("split-other-side")),
            item("link-scrolling", fl!("split-link-scrolling")),
            Item::Line,
            Item::System(System::AllToFront, fl!("menu-bring-all-to-front")),
        ],
    );
    vec![app, file, edit, view, go, tools, window.kind(Kind::Window)]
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
