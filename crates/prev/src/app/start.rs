//! Starts the interface, and takes what other threads tell it.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use prev::ui::{self, inbox::Inbox};

use super::Prev;

/// Events from background threads, delivered through a subscription.
#[derive(Debug, Clone)]
pub enum External {
    OpenPaths(Vec<PathBuf>),
    /// A menu bar item was chosen.
    #[cfg(target_os = "macos")]
    Menu(prev::menu_macos::Chosen),
    /// Files were added to the recent ones, or all were forgotten.
    #[cfg(target_os = "macos")]
    RecentChanged,
    Drag(prev::dnd::DragEvent),
    /// The person closed the only window, which Android does without asking.
    Closed,
    /// A request on the control channel, for `prev --mcp` and other
    /// clients.
    Control(scramble_control::Call),
}

static EXTERNAL_EVENTS: Inbox<External> = Inbox::new();

static LISTENS: AtomicBool = AtomicBool::new(false);

/// Whether the app runs far enough to hear `post`.
pub fn listens() -> bool {
    LISTENS.load(Ordering::Relaxed)
}

/// Sends `event` to the app from any thread.
pub fn post(event: External) {
    EXTERNAL_EVENTS.send(event);
}

/// Opens `paths`, each as its own document, and returns once the last window closed.
pub fn run(paths: Vec<PathBuf>) -> iced::Result {
    prev::dnd::set_accepted_mimes(prev::drag::accepted_types());
    prev::dnd::set_drag_handler(|event| post(External::Drag(event)));

    iced::daemon(move || Prev::boot(paths.clone()), Prev::update, Prev::view)
        .settings(iced::Settings {
            fonts: ui::font::files()
                .chain([prev::pdf::signature::FONT_FILE, prev::icons::FONT_FILE].map(Into::into))
                .chain(ui::mobile::fonts())
                .collect(),
            default_font: ui::font::TEXT,
            default_text_size: ui::font::DEFAULT_SIZE.into(),
            antialiasing: true,
            ..iced::Settings::default()
        })
        .title(Prev::title)
        .theme(Prev::theme)
        .subscription(Prev::subscription)
        .run()
}

pub(super) fn external_events() -> impl iced::futures::Stream<Item = External> {
    LISTENS.store(true, Ordering::Relaxed);
    EXTERNAL_EVENTS.stream()
}
