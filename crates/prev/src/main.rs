// Release builds on Windows open no console window.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::path::PathBuf;

use prev::app::{self, External, post};
use prev::ui;
use scramble_control::channel;
use scramble_system::instance::{self, Role};
use scramble_system::process;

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
                    if let Err(error) = scramble_control::mcp::run(
                        &prev_store::APP,
                        env!("CARGO_PKG_VERSION"),
                        app::agents::INSTRUCTIONS,
                    ) {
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

    app::run(paths)
}

/// Opens the control channel, whose calls the app answers. prev runs
/// without it if it cannot be opened.
fn serve_control() {
    let opened = channel::Address::of(&prev_store::APP)
        .and_then(|address| channel::serve(address, |call| post(External::Control(call))));
    if let Err(error) = opened {
        eprintln!("prev: running without the control channel: {error}");
    }
}
