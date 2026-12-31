// Release builds on Windows open no console window.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;

use std::path::PathBuf;

use prev::ui::{self, inbox::Inbox};
use scramble_system::instance::{self, Role};
use scramble_system::process;

/// Events from background threads, delivered through a subscription.
#[derive(Debug, Clone)]
pub(crate) enum External {
    OpenPaths(Vec<PathBuf>),
    /// A menu bar item was chosen.
    #[cfg(target_os = "macos")]
    Menu(prev::menu_macos::Chosen),
    /// Files were added to the recent ones, or all were forgotten.
    #[cfg(target_os = "macos")]
    RecentChanged,
    Drag(prev::dnd::DragEvent),
    /// A request on the control channel, for `prev --mcp` and other
    /// clients.
    Control(prev::control::Call),
    /// What a window's assistant chat or one of its tool calls said.
    Assistant(app::TabId, app::assistant::Heard),
}

static EXTERNAL_EVENTS: Inbox<External> = Inbox::new();

/// Sends `event` to the app from any thread.
pub(crate) fn post(event: External) {
    EXTERNAL_EVENTS.send(event);
}

fn main() -> iced::Result {
    #[cfg(not(feature = "app-store"))]
    if let Some(code) = ui::update::run_helper(&prev::update::APP) {
        std::process::exit(code);
    }
    process::join_terminal();
    // The input language Windows keeps for this thread, where iced runs.
    #[cfg(windows)]
    prev::ui::input::remember_interface_thread();
    let mut paths: Vec<PathBuf> = Vec::new();
    let mut options_done = false;
    for argument in std::env::args_os().skip(1) {
        if !options_done {
            match argument.to_str() {
                Some("-h" | "--help") => {
                    println!("{}", prev::fl!("usage-help"));
                    return Ok(());
                }
                Some("-V" | "--version") => {
                    let build = if prev_store::APP.is_production() {
                        concat!(" (", env!("PREV_COMMIT"), ")")
                    } else {
                        concat!(
                            " (dev build, ",
                            env!("PREV_COMMIT"),
                            ", ",
                            env!("PREV_BUILT"),
                            " UTC)"
                        )
                    };
                    let store = if prev_store::package::active() {
                        " from the Microsoft Store"
                    } else {
                        ""
                    };
                    println!("prev {}{build}{store}", env!("CARGO_PKG_VERSION"));
                    return Ok(());
                }
                Some("--mcp") => {
                    if let Err(error) = prev::mcp::run() {
                        eprintln!("prev: {error}");
                        std::process::exit(1);
                    }
                    return Ok(());
                }
                Some("--") => {
                    options_done = true;
                    continue;
                }
                Some(option) if option.starts_with('-') && option.len() > 1 => {
                    eprintln!(
                        "prev: unknown option {option}\n\n{}\n",
                        prev::fl!("usage-help")
                    );
                    std::process::exit(2);
                }
                _ => {}
            }
        }
        paths.push(PathBuf::from(argument));
    }

    let files: Vec<_> = paths
        .iter()
        .map(|path| std::path::absolute(path).unwrap_or_else(|_| path.clone()))
        .map(PathBuf::into_os_string)
        .collect();
    match instance::claim(&prev_store::APP, &files) {
        Ok(Role::Passed) => return Ok(()),
        Ok(Role::First(listener)) => {
            serve_control();
            let heard = listener.listen(|files| {
                let paths = files.into_iter().map(PathBuf::from).collect();
                post(External::OpenPaths(paths));
            });
            if let Err(error) = heard {
                eprintln!("prev: running without single instance: {error}");
            }
        }
        Err(error) => eprintln!("prev: running without single instance: {error}"),
    }

    // Files Finder and the Dock hand the app, which macOS sends to the
    // running prev instead of starting another.
    #[cfg(target_os = "macos")]
    {
        winit::platform::open_files::set_handler(|paths| post(External::OpenPaths(paths)));
        prev::menu_macos::set_handler(|chosen| post(External::Menu(chosen)));
        prev::recents::on_change(|| post(External::RecentChanged));
    }

    prev::dnd::set_accepted_mimes(prev::drag::accepted_types());
    prev::dnd::set_drag_handler(|event| post(External::Drag(event)));

    iced::daemon(
        move || app::Prev::boot(paths.clone()),
        app::Prev::update,
        app::Prev::view,
    )
    .settings(iced::Settings {
        fonts: ui::font::files()
            .chain([prev::pdf::signature::FONT_FILE, prev::icons::FONT_FILE].map(Into::into))
            .collect(),
        default_font: ui::font::TEXT,
        default_text_size: ui::font::DEFAULT_SIZE.into(),
        antialiasing: true,
        ..iced::Settings::default()
    })
    .title(app::Prev::title)
    .theme(app::Prev::theme)
    .subscription(app::Prev::subscription)
    .run()
}

/// Opens the control channel, whose calls the app answers. prev runs
/// without it if it cannot be opened.
fn serve_control() {
    let opened = prev::control::address()
        // A call the app can no longer take is dropped, which answers it
        // with an error.
        .and_then(|address| prev::control::serve(address, |call| post(External::Control(call))));
    if let Err(error) = opened {
        eprintln!("prev: running without the control channel: {error}");
    }
}

fn external_events() -> impl iced::futures::Stream<Item = External> {
    EXTERNAL_EVENTS.stream()
}
