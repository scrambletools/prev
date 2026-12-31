// Release builds on Windows open no console window; see attach_console.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use iced::futures::channel::mpsc::{self, UnboundedReceiver, UnboundedSender};
#[cfg(any(unix, windows))]
use prev::instance::{self, Role};
use prev::{omarchy, ui};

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
    OmarchyThemeChanged,
    Drag(prev::dnd::DragEvent),
    /// A request on the control channel, for `prev --mcp` and other
    /// clients.
    Control(prev::control::Call),
    /// What a window's assistant chat or one of its tool calls said.
    Assistant(app::TabId, app::assistant::Heard),
}

static EXTERNAL_EVENTS: Mutex<Option<UnboundedReceiver<External>>> = Mutex::new(None);
static EXTERNAL_SENDER: OnceLock<UnboundedSender<External>> = OnceLock::new();

/// Sends `event` to the app from any thread.
pub(crate) fn post(event: External) {
    if let Some(sender) = EXTERNAL_SENDER.get() {
        send(sender, event);
    }
}

fn main() -> iced::Result {
    #[cfg(not(feature = "app-store"))]
    if let Some(code) = ui::update::run_helper(&prev::update::APP) {
        std::process::exit(code);
    }
    #[cfg(windows)]
    attach_console();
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
                    let build = if prev_store::paths::PRODUCTION {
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
    let (sender, receiver) = mpsc::unbounded();
    let _ = EXTERNAL_SENDER.set(sender.clone());

    #[cfg(unix)]
    if let Some(socket) =
        prev_store::paths::runtime_dir().map(|dir| dir.join(instance::SOCKET_NAME))
    {
        match instance::claim_or_forward(&socket, &paths) {
            Ok(Role::Forwarded) => return Ok(()),
            Ok(Role::Primary(listener)) => {
                let files = sender.clone();
                listener.spawn(move |paths| send(&files, External::OpenPaths(paths)));
                serve_control(&sender);
            }
            Err(error) => eprintln!("prev: running without single instance: {error}"),
        }
    }

    #[cfg(windows)]
    match instance::claim_or_forward(&instance::pipe_name(), &paths) {
        Ok(Role::Forwarded) => return Ok(()),
        Ok(Role::Primary(listener)) => {
            let files = sender.clone();
            listener.spawn(move |paths| send(&files, External::OpenPaths(paths)));
            serve_control(&sender);
        }
        Err(error) => eprintln!("prev: running without single instance: {error}"),
    }

    // Files Finder and the Dock hand the app, which macOS sends to the
    // running prev instead of starting another.
    #[cfg(target_os = "macos")]
    {
        let files = sender.clone();
        winit::platform::open_files::set_handler(move |paths| {
            send(&files, External::OpenPaths(paths))
        });
        let menu = sender.clone();
        prev::menu_macos::set_handler(move |chosen| send(&menu, External::Menu(chosen)));
        let recent = sender.clone();
        prev::recents::on_change(move || send(&recent, External::RecentChanged));
    }

    let omarchy_dir = omarchy::current_theme_dir();
    if let Some(dir) = omarchy_dir.clone() {
        let sender = sender.clone();
        omarchy::watch(dir, move || send(&sender, External::OmarchyThemeChanged));
    }
    {
        let sender = sender.clone();
        prev::dnd::set_accepted_mimes(prev::drag::accepted_types());
        prev::dnd::set_drag_handler(move |event| send(&sender, External::Drag(event)));
    }
    *EXTERNAL_EVENTS.lock().unwrap() = Some(receiver);

    iced::daemon(
        move || app::Prev::boot(paths.clone(), omarchy_dir.clone()),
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

/// Writes `--help` and `--version` output to the terminal prev was started
/// from: an app without a console window has nowhere else to print.
#[cfg(windows)]
#[allow(unsafe_code)]
fn attach_console() {
    use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
    // SAFETY: takes no pointers; fails harmlessly when there is no parent
    // console or one is already attached.
    unsafe {
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

fn send(sender: &UnboundedSender<External>, event: External) {
    let _ = sender.unbounded_send(event);
}

/// Opens the control channel, whose calls the app answers. prev runs
/// without it if it cannot be opened.
fn serve_control(sender: &UnboundedSender<External>) {
    let sender = sender.clone();
    let opened = prev::control::address()
        // A call the app can no longer take is dropped, which answers it
        // with an error.
        .and_then(|address| {
            prev::control::serve(address, move |call| send(&sender, External::Control(call)))
        });
    if let Err(error) = opened {
        eprintln!("prev: running without the control channel: {error}");
    }
}

/// Hands the receiver to the subscription once.
fn external_events() -> impl iced::futures::Stream<Item = External> {
    let receiver = EXTERNAL_EVENTS.lock().unwrap().take();
    iced::futures::StreamExt::flatten(iced::futures::stream::iter(receiver))
}
