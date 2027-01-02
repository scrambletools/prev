//! What is different on a computer that runs Android: one window in each process, and a system that hands over files and closes windows its own way.

use std::path::PathBuf;

use iced::{Task, window};
use prev::device::laptop;
use prev::original;
use prev::recents;
use prev::ui::mobile::{self, Event, Screen};
use prev_store::settings::Settings;
use scramble_system::files::File;

use super::{Message, Prev};

/// The assistant's tools that need a path on the computer.
pub(super) const LEFT_OUT: [&str; 6] = [
    "open_file",
    "export",
    "print",
    "list_printers",
    "place_image",
    "replace_image",
];

fn take(files: Vec<File>) -> Result<Vec<PathBuf>, String> {
    let taken = files.iter().map(original::take);
    let (taken, failed): (Vec<_>, Vec<_>) = taken.partition(Result::is_ok);
    match failed.into_iter().find_map(Result::err) {
        Some(error) if taken.is_empty() => Err(error.to_string()),
        _ => Ok(taken.into_iter().flatten().collect()),
    }
}

impl Prev {
    fn window(&self) -> Option<window::Id> {
        self.windows.keys().next().copied()
    }

    pub(super) fn told_by_system(&mut self, event: Event) -> Task<Message> {
        match event {
            Event::Opened(files) => {
                Task::perform(prev::image::editor::spawn(move || take(files)), |taken| {
                    Message::Taken(taken.unwrap_or_else(|_| Err(prev::fl!("export-stopped"))))
                })
            }
            Event::Insets(insets) => {
                self.insets = insets;
                prev::ui::dropdown::set_clear(insets.top, insets.bottom);
                if let Some(window) = self.windows.values_mut().next() {
                    window.title_bar = insets.top;
                }
                Task::none()
            }
            Event::Leaving => {
                self.keep_places();
                self.settle_all(|_| true).0
            }
            Event::Turned(_) => Task::none(),
        }
    }

    pub(super) fn taken(&mut self, taken: Result<Vec<PathBuf>, String>) -> Task<Message> {
        match taken {
            Ok(paths) if paths.is_empty() => Task::none(),
            Ok(paths) => self.open_paths(paths),
            Err(error) => {
                let front = self.focused_tab();
                if let Some(tab) = front.and_then(|tab| self.tabs.get_mut(&tab)) {
                    tab.notice = Some(prev::fl!("app-cannot-read", error = error));
                }
                Task::none()
            }
        }
    }

    pub(super) fn keep_places(&self) {
        for id in self.tabs.keys() {
            if let Some((path, place)) = self.place_to_keep(*id) {
                recents::left_at(&path, place);
            }
        }
    }

    /// The window is gone from the screen already, and comes back if it has to ask.
    pub(super) fn closed_by_system(&mut self) -> Task<Message> {
        let Some(id) = self.window() else {
            return super::quit();
        };
        let task = self.close_window(id);
        if !self.windows.get(&id).is_some_and(|window| window.closing) {
            return self.quit_now();
        }
        laptop::open_again();
        task
    }

    /// Gives the system the looks and the name of the window.
    pub(super) fn dress(&mut self) {
        let Some(id) = self.window() else {
            return;
        };
        mobile::dress(Screen {
            full: self.windows[&id].fullscreen,
            dark: prev::ui::Scheme::of(&self.theme).dark,
            ..Screen::default()
        });
        let name = self.title(id);
        if name != self.named {
            laptop::name(&name);
            self.named = name;
        }
    }

    /// Takes in what another window changed in the settings.
    pub(super) fn reread_settings(&mut self) {
        let Some(path) = self.settings_path.as_deref() else {
            return;
        };
        let changed = changed_at(path);
        if changed == self.settings_changed {
            return;
        }
        self.settings_changed = changed;
        if let Ok((settings, _)) = Settings::load_or_create(path, None) {
            self.settings = settings;
            self.follow_settings();
            self.refresh_theme();
            self.apply_editing();
        }
    }
}

pub(super) fn changed_at(path: &std::path::Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(path).ok()?.modified().ok()
}
