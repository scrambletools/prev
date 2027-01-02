//! A trial of prev on iPhone, iPad and Android: prev's own viewers under a small touch interface.

#[cfg(target_os = "android")]
#[allow(unsafe_code)]
mod android;
mod assistant;
mod original;
mod settings;
mod start;

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use iced::futures::channel::oneshot;
use iced::keyboard::{self, Key, Modifiers, key::Named};
use iced::widget::{column, container, row};
use iced::{Element, Event, Fill, Padding, Size, Subscription, Task, Theme, mouse, touch, window};
use prev::device;
use prev::dialog::{self, phone as files_here};
use prev::filetype::{self, FileKind};
use prev::fl;
use prev::image::window::{self as image_window, ImageWindow, Source};
use prev::look;
use prev::markdown::{self, Editing, MarkdownWindow};
use prev::pdf::colors;
use prev::pdf::window::{self as pdf_window, PdfWindow};
use prev::recents::{self, PhoneRecent};
use prev::shortcuts::{self, Action};
use prev::tools::{self, Running, TabId};
use prev::ui::assistant::{Panel, PanelMessage};
use prev::ui::button::Kind;
use prev::ui::following;
use prev::ui::font::Type;
use prev::ui::phone;
use prev::ui::{self, Scheme, dropdown, style};
use prev_store::versions::{self, VersionStore};
use scramble_control::Answer;
use scramble_ui::desktop;
use scramble_ui::mobile::{self, File, Screen};
use scramble_ui::system::files::{Dialog, Saved};

use original::{Failure, Original};

const SAMPLE: &[u8] = include_bytes!("../../../packaging/app-store/documents/Annual report.pdf");
const VERSIONS_KEPT: Duration = Duration::from_secs(90 * 24 * 3600);
const VERSIONS_SIZE: u64 = 500 * 1024 * 1024;
const LINKS: [&str; 4] = ["http", "https", "mailto", "tel"];
/// Markdown often comes as `application/octet-stream`.
const MEDIA_TYPES: [&str; 9] = [
    "application/pdf",
    "image/*",
    "text/*",
    "application/json",
    "application/xml",
    "application/yaml",
    "application/x-yaml",
    "application/toml",
    "application/octet-stream",
];

#[derive(Debug, Clone)]
enum Message {
    Window(window::Id, window::Event),
    Scale(f32),
    System(mobile::Event),
    Look(following::Change),
    Settings(settings::Message),
    Nothing,
    Pick,
    PickImage,
    Picked(Result<Option<File>, String>),
    Copied(u32, File, Result<PathBuf, String>),
    Followed(Result<(), String>),
    Sample,
    Open(PathBuf),
    OpenRecent(usize),
    /// Where the system has a recent file now, if it still does.
    Regained(PhoneRecent, Option<File>),
    ClearRecent,
    Pdf(u32, pdf_window::Message),
    /// The finger that held pages left.
    Released,
    Image(u32, image_window::Message),
    Text(u32, markdown::Message),
    /// A save reached the original, or didn't.
    Kept(u32, Result<(), Failure>),
    SaveCopy,
    CopySaved(u32, Result<Option<Saved>, String>),
    Assistant(TabId, PanelMessage),
    Tool(tools::Later),
    Discard,
    Key(Key, Modifiers),
    Back,
    Close,
}

enum Shown {
    Start(Option<String>),
    Pdf(Box<PdfWindow>),
    Image(Box<ImageWindow>),
    Text(Box<MarkdownWindow>),
}

/// The copy of a file that is shown and edited.
struct Copy {
    path: PathBuf,
    /// What the list of recent files knows it by.
    known: PathBuf,
    /// None if the file it came from is not known.
    original: Option<Original>,
    /// Why the last edits are only in the copy.
    failed: Option<String>,
    /// How often the document was written when it was last saved to the original.
    writes: u64,
    /// Why an image's edits are not even in the copy.
    unwritten: Option<String>,
}

struct Mobile {
    shown: Shown,
    copy: Option<Copy>,
    next: Option<File>,
    /// Tells the answers about this document from those about an earlier one.
    turn: u32,
    id: TabId,
    /// The chat about the document shown.
    panel: Panel,
    exports: Vec<(TabId, Answer)>,
    room: Size,
    scale: f32,
    insets: Padding,
    settings: settings::State,
    system: following::System,
    theme: Theme,
    recent: Vec<PhoneRecent>,
}

pub fn run() -> iced::Result {
    #[cfg(target_os = "ios")]
    mobile::start();
    let _ = std::fs::remove_dir_all(files_here::copies());
    std::thread::spawn(prune);
    #[cfg(target_os = "ios")]
    read_fixed_width();
    iced::application(Mobile::new, Mobile::update, Mobile::view)
        .settings(iced::Settings {
            fonts: ui::font::files()
                .chain([prev::pdf::signature::FONT_FILE, prev::icons::FONT_FILE].map(Into::into))
                .chain(mobile::fonts())
                .collect(),
            default_font: ui::font::TEXT,
            default_text_size: ui::font::DEFAULT_SIZE.into(),
            antialiasing: true,
            ..iced::Settings::default()
        })
        .window_size((390.0, 844.0))
        .title("prev")
        .theme(Mobile::theme)
        .subscription(Mobile::subscription)
        .run()
}

/// Drops old versions, which a phone has less room for.
fn prune() {
    if let Some(store) = VersionStore::default_location()
        && let Err(error) = store.prune(VERSIONS_KEPT, VERSIONS_SIZE)
    {
        eprintln!("prev: the old versions: {error}");
    }
}

/// Without a fixed width font, text in one would not show at all.
#[cfg(target_os = "ios")]
fn read_fixed_width() {
    let system = std::env::var_os("SIMULATOR_ROOT").unwrap_or_else(|| "/".into());
    let mut folders = vec![PathBuf::from(system).join("System/Library/Fonts")];
    let Ok(mut fonts) = iced::advanced::graphics::text::font_system().write() else {
        return;
    };
    let fonts = fonts.raw().db_mut();
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
            } else if entry.file_name().to_string_lossy().starts_with("Menlo.")
                && fonts.load_font_file(path).is_ok()
            {
                fonts.set_monospace_family("Menlo");
                return;
            }
        }
    }
    if let iced::font::Family::Name(own) = ui::font::TEXT.family {
        fonts.set_monospace_family(own);
    }
}

async fn apart<T: Send + 'static>(
    work: impl FnOnce() -> std::io::Result<T> + Send + 'static,
) -> Result<T, String> {
    let (sender, receiver) = oneshot::channel();
    std::thread::spawn(move || sender.send(work()));
    match receiver.await {
        Ok(done) => done.map_err(|error| error.to_string()),
        Err(error) => Err(error.to_string()),
    }
}

fn files() -> Dialog {
    let extensions: Vec<_> = filetype::EXTENSIONS
        .iter()
        .chain(filetype::MARKDOWN_EXTENSIONS)
        .chain(filetype::TEXT_EXTENSIONS)
        .copied()
        .collect();
    Dialog::new(fl!("dialog-open")).kind("prev", &extensions, &MEDIA_TYPES)
}

/// Opens a web page, writes a mail or calls.
fn link(address: String) -> Task<Message> {
    let known = address
        .split_once(':')
        .is_some_and(|(scheme, _)| LINKS.iter().any(|known| scheme.eq_ignore_ascii_case(known)));
    if known {
        Task::perform(desktop::open_uri(address), Message::Followed)
    } else {
        Task::none()
    }
}

fn sample() -> std::io::Result<PathBuf> {
    let folder = std::env::temp_dir();
    std::fs::create_dir_all(&folder)?;
    let path = folder.join("Annual report.pdf");
    std::fs::write(&path, SAMPLE)?;
    Ok(path)
}

impl Mobile {
    fn new() -> (Self, Task<Message>) {
        let mut mobile = Self {
            shown: Shown::Start(None),
            copy: None,
            next: None,
            turn: 0,
            id: TabId::new(),
            panel: Panel::default(),
            exports: Vec::new(),
            room: Size::new(390.0, 844.0),
            scale: 1.0,
            insets: Padding::ZERO,
            settings: settings::State::load(),
            system: following::System::new(),
            theme: Theme::Light,
            recent: recents::latest_on_phone(start::RECENT_SHOWN),
        };
        mobile.look();
        let given = std::env::args_os().nth(1);
        let given = given.map_or_else(Task::none, |path| Task::done(Message::Open(path.into())));
        let recognition = mobile.settings.start_recognition().map(Message::Settings);
        (mobile, Task::batch([recognition, given]))
    }

    fn theme(&self) -> Theme {
        self.theme.clone()
    }

    /// Draws everything as the settings and the system want it now.
    fn look(&mut self) {
        let wanted = look::wanted_look(&self.settings.settings);
        self.theme = self.system.apply("prev", &wanted);
    }

    fn is_dark(&self) -> bool {
        Scheme::of(&self.theme).dark
    }

    fn subscription(&self) -> Subscription<Message> {
        let holding = matches!(&self.shown, Shown::Pdf(window) if window.wants_release());
        let released = if holding {
            iced::event::listen_with(|event, _, _| match event {
                Event::Touch(
                    touch::Event::FingerLifted { .. } | touch::Event::FingerLost { .. },
                )
                | Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                    Some(Message::Released)
                }
                _ => None,
            })
        } else {
            Subscription::none()
        };
        Subscription::batch([
            released,
            window::events().map(|(id, event)| Message::Window(id, event)),
            following::changes().map(Message::Look),
            mobile::events().map(Message::System),
            self.settings.subscription().map(Message::Settings),
            iced::event::listen_with(|event, status, _| match event {
                Event::Keyboard(keyboard::Event::KeyPressed {
                    key: Key::Named(Named::BrowserBack),
                    repeat,
                    ..
                }) => (!repeat).then_some(Message::Back),
                Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. })
                    if status == iced::event::Status::Ignored =>
                {
                    Some(Message::Key(key, modifiers))
                }
                _ => None,
            }),
        ])
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        let failed = self.failed().is_some();
        let mut task = self.act(message);
        if self.failed().is_some() != failed {
            task = Task::batch([task, self.fit()]);
        }
        let slides = matches!(&self.shown, Shown::Pdf(window) if window.in_slideshow());
        mobile::dress(Screen {
            full: slides,
            dark: self.is_dark() || slides,
            ..Screen::default()
        });
        task
    }

    fn act(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Window(id, event) => match event {
                window::Event::Opened { size, .. } | window::Event::Resized(size) => {
                    self.room = size;
                    Task::batch([self.fit(), window::scale_factor(id).map(Message::Scale)])
                }
                window::Event::Rescaled(scale) => self.scaled(scale),
                _ => Task::none(),
            },
            Message::Scale(scale) => self.scaled(scale),
            Message::System(mobile::Event::Insets(insets)) => {
                self.insets = insets;
                dropdown::set_clear(insets.top, insets.bottom);
                self.fit()
            }
            Message::System(mobile::Event::Opened(files)) => files
                .into_iter()
                .find(|file| !file.is_link())
                .map_or_else(Task::none, |file| self.take(file)),
            Message::System(mobile::Event::Leaving) => {
                self.keep_place();
                self.settle().0
            }
            Message::System(_) => Task::none(),
            Message::Look(change) => {
                self.system.update(change);
                self.look();
                Task::none()
            }
            Message::Settings(settings::Message::Reread) => {
                self.view_pdf(PdfWindow::recognize_text)
            }
            Message::Settings(message) => {
                let task = self.settings.update(message).map(Message::Settings);
                self.look();
                self.recent = recents::latest_on_phone(start::RECENT_SHOWN);
                task
            }
            Message::Nothing => Task::none(),
            Message::ClearRecent => {
                recents::clear();
                self.recent.clear();
                Task::none()
            }
            Message::OpenRecent(index) => {
                let Some(recent) = self.recent.get(index).cloned() else {
                    return Task::none();
                };
                let looks = recent.clone();
                Task::perform(apart(move || Ok(looks.regain())), move |file| {
                    Message::Regained(recent.clone(), file.unwrap_or_default())
                })
            }
            Message::Regained(_, Some(file)) => self.take(file),
            Message::Regained(recent, None) => {
                recents::forget_on_phone(&recent);
                self.leave();
                let gone = fl!("phone-recent-gone", name = recent.name);
                self.shown = Shown::Start(Some(gone));
                Task::none()
            }
            Message::Pick => Task::perform(files().one(), Message::Picked),
            Message::PickImage => {
                let chosen = dialog::choose_photo(fl!("phone-open-image"), self.is_dark());
                Task::perform(chosen, Message::Picked)
            }
            Message::Picked(Ok(Some(file))) => self.take(file),
            Message::Picked(Ok(None)) | Message::Followed(Ok(())) => Task::none(),
            Message::Copied(turn, ..) if turn != self.turn => Task::none(),
            Message::Copied(_, file, Ok(path)) => self.open(path, Some(file)),
            Message::Picked(Err(error)) | Message::Copied(_, _, Err(error)) => {
                let (task, settled) = self.settle();
                if settled {
                    self.leave();
                    self.shown = Shown::Start(Some(error));
                }
                task
            }
            Message::Followed(Err(error)) => {
                eprintln!("prev: {error}");
                Task::none()
            }
            Message::Sample => match sample() {
                Ok(path) => self.open(path, None),
                Err(error) => {
                    self.shown = Shown::Start(Some(error.to_string()));
                    Task::none()
                }
            },
            Message::Open(path) => self.take(File {
                name: path
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned()),
                path,
                size: None,
                media_type: None,
            }),
            Message::Assistant(id, _) if id != self.id => Task::none(),
            Message::Assistant(_, message) => self.panel_update(message),
            Message::Tool(later) => self.go_on(later),
            Message::Pdf(turn, pdf_window::Message::ToggleAssistant)
            | Message::Image(turn, image_window::Message::ToggleAssistant)
            | Message::Text(turn, markdown::Message::ToggleAssistant)
                if turn == self.turn =>
            {
                self.toggle_assistant()
            }
            Message::Pdf(turn, pdf_window::Message::Settings)
            | Message::Image(turn, image_window::Message::Settings)
            | Message::Text(turn, markdown::Message::Settings)
                if turn == self.turn =>
            {
                self.shortcut(Action::Settings)
            }
            Message::Released => {
                self.view_pdf(|window| window.update(pdf_window::Message::ThumbnailsReleased))
            }
            Message::Pdf(turn, _) if turn != self.turn => Task::none(),
            Message::Pdf(_, pdf_window::Message::Open) => self.act(Message::Pick),
            Message::Pdf(_, pdf_window::Message::Share)
            | Message::Text(_, markdown::Message::Share) => self.share(),
            Message::Pdf(_, pdf_window::Message::CloseWindow) => self.act(Message::Close),
            Message::Pdf(_, pdf_window::Message::PageColors(chosen)) => {
                colors::choose(chosen);
                self.settings.settings.page_colors = chosen;
                self.settings.save();
                self.view_pdf(PdfWindow::show_colors)
            }
            Message::Pdf(_, message) => {
                let task = self.view_pdf(|window| {
                    let task = window.update(message);
                    window.take_effects();
                    task
                });
                let kept = self.follow();
                Task::batch([task, kept, self.yield_side()])
            }
            Message::Image(turn, _) if turn != self.turn => Task::none(),
            Message::Image(_, image_window::Message::Open) => self.act(Message::PickImage),
            Message::Image(turn, image_window::Message::Share) => {
                let edited = match &mut self.shown {
                    Shown::Image(window) => window.share_edited(),
                    _ => None,
                };
                match edited {
                    Some(task) => task.map(move |message| Message::Image(turn, message)),
                    None => self.share(),
                }
            }
            Message::Image(_, image_window::Message::CloseWindow) => self.act(Message::Close),
            Message::Image(_, message) => {
                let mut closing = false;
                let task = self.view_image(|window| {
                    let task = window.update(message);
                    closing = window.take_closing();
                    task
                });
                if closing {
                    self.leave();
                    return Task::batch([task, self.go_to_next()]);
                }
                let kept = self.follow();
                Task::batch([task, kept, self.yield_side()])
            }
            Message::Text(turn, _) if turn != self.turn => Task::none(),
            Message::Text(_, markdown::Message::LinkClicked(address)) => {
                link(markdown::web_address(&address).unwrap_or(address))
            }
            Message::Text(_, markdown::Message::Open) => self.act(Message::Pick),
            Message::Text(_, markdown::Message::CloseWindow) => self.act(Message::Close),
            Message::Text(_, message) => {
                let saved = matches!(message, markdown::Message::Saved(_, Ok(())));
                let task = self.view_text(|window| {
                    let task = window.update(message);
                    window.take_effects();
                    task
                });
                let kept = if saved { self.keep() } else { Task::none() };
                Task::batch([task, kept, self.yield_side()])
            }
            Message::Kept(turn, _) | Message::CopySaved(turn, _) if turn != self.turn => {
                Task::none()
            }
            Message::Kept(_, result) => {
                if let Some(copy) = &mut self.copy {
                    copy.failed = result.err().map(|failure| failure.to_string());
                }
                Task::none()
            }
            Message::SaveCopy => {
                let Some(copy) = &self.copy else {
                    return Task::none();
                };
                let name = copy
                    .path
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let turn = self.turn;
                let kind = files_here::media_type(&copy.path);
                let dialog = Dialog::new(fl!("phone-save-copy")).kind("", &[], &[kind]);
                Task::perform(async move { dialog.save(&name).await }, move |saved| {
                    Message::CopySaved(turn, saved)
                })
            }
            Message::CopySaved(_, saved) => {
                let task = self.write();
                let Some(copy) = &mut self.copy else {
                    return task;
                };
                let file = match saved {
                    Ok(Some(saved)) => saved.file,
                    Ok(None) => return task,
                    Err(error) => {
                        copy.failed = Some(error);
                        return task;
                    }
                };
                let Some(original) = &copy.original else {
                    return task;
                };
                copy.failed = original
                    .move_to(file, &copy.path)
                    .err()
                    .map(|error| error.to_string());
                if copy.failed.is_some() {
                    return task;
                }
                Task::batch([task, self.go_to_next()])
            }
            Message::Discard => {
                self.leave();
                self.go_to_next()
            }
            Message::Key(key, modifiers) => match shortcuts::lookup(&key, modifiers) {
                Some(Action::Escape) => self.escape(),
                _ if self.is_covered() => Task::none(),
                Some(action) => self.shortcut(action),
                None => {
                    let task = match &mut self.shown {
                        Shown::Image(_) => self.view_image(|window| {
                            window.key(&key, modifiers).unwrap_or_else(Task::none)
                        }),
                        _ => self.view_pdf(|window| {
                            let task = window.key(&key, modifiers);
                            window.take_effects();
                            task.unwrap_or_else(Task::none)
                        }),
                    };
                    let kept = self.follow();
                    Task::batch([task, kept])
                }
            },
            Message::Back if self.settings.back() => Task::none(),
            Message::Back if self.panel.open && !self.has_room_beside() => self.toggle_assistant(),
            Message::Back if matches!(self.shown, Shown::Start(_)) => {
                mobile::move_to_background();
                Task::none()
            }
            Message::Back => self
                .close_open()
                .unwrap_or_else(|| self.act(Message::Close)),
            Message::Close => {
                self.next = None;
                let (task, settled) = self.settle();
                let asks = match &mut self.shown {
                    Shown::Image(window) => !window.request_close(),
                    _ => false,
                };
                if settled && !asks {
                    self.leave();
                }
                task
            }
        }
    }

    /// Closes what is open over the document; `None` once nothing is.
    fn close_open(&mut self) -> Option<Task<Message>> {
        let turn = self.turn;
        match &mut self.shown {
            Shown::Pdf(window) => window
                .back()
                .map(|task| task.map(move |message| Message::Pdf(turn, message))),
            Shown::Image(window) => window
                .back()
                .map(|task| task.map(move |message| Message::Image(turn, message))),
            Shown::Text(window) => window
                .back()
                .map(|task| task.map(move |message| Message::Text(turn, message))),
            Shown::Start(_) => None,
        }
    }

    /// Whether the settings or the assistant hide the document.
    fn is_covered(&self) -> bool {
        self.settings.page.is_some() || (self.panel.open && !self.has_room_beside())
    }

    /// Goes back as far as the document, which stays open.
    fn escape(&mut self) -> Task<Message> {
        if self.is_covered() {
            return self.act(Message::Back);
        }
        self.close_open().unwrap_or_else(Task::none)
    }

    fn shortcut(&mut self, action: Action) -> Task<Message> {
        match action {
            Action::Open => return self.act(Message::Pick),
            Action::Settings => {
                let page = settings::Message::Show(Some(settings::Page::Main));
                return self.act(Message::Settings(page));
            }
            Action::CloseWindow if !matches!(self.shown, Shown::Start(_)) => {
                return self.act(Message::Close);
            }
            Action::GoToPage => return Task::none(),
            _ => {}
        }
        let task = match &mut self.shown {
            Shown::Start(_) => return Task::none(),
            Shown::Pdf(_) => self.view_pdf(|window| {
                let task = match action {
                    Action::Find => {
                        window.update(pdf_window::Message::Touch(pdf_window::TouchMessage::Search))
                    }
                    _ => window.shortcut(action).unwrap_or_else(Task::none),
                };
                window.take_effects();
                task
            }),
            Shown::Image(_) => self.view_image(|window| {
                let crops = action == Action::Crop && !window.is_selecting();
                if crops {
                    let select = image_window::TouchMessage::Select(true);
                    return window.update(image_window::Message::Touch(select));
                }
                window.shortcut(action).unwrap_or_else(Task::none)
            }),
            Shown::Text(_) => self.view_text(|window| {
                let task = match action {
                    Action::Find => {
                        window.update(markdown::Message::Touch(markdown::TouchMessage::Search))
                    }
                    _ => window.shortcut(action).unwrap_or_else(Task::none),
                };
                window.take_effects();
                task
            }),
        };
        let kept = self.follow();
        Task::batch([task, kept, self.yield_side()])
    }

    /// Opens the file that waited until the one shown could close.
    fn go_to_next(&mut self) -> Task<Message> {
        let next = self.next.take().map(|file| self.take(file));
        next.unwrap_or_else(Task::none)
    }

    fn leave(&mut self) {
        self.keep_place();
        self.turn += 1;
        self.shown = Shown::Start(None);
        self.copy = None;
        self.forget_chat();
        self.recent = recents::latest_on_phone(start::RECENT_SHOWN);
    }

    /// A document has a chat of its own, which ends with it.
    fn forget_chat(&mut self) {
        self.id = TabId::new();
        self.panel = Panel::default();
    }

    /// Keeps where a PDF was read, for the next time it opens.
    fn keep_place(&self) {
        if let (Shown::Pdf(window), Some(copy)) = (&self.shown, &self.copy)
            && let Some(place) = window.place_to_keep()
        {
            recents::left_at(&copy.known, place);
        }
    }

    /// Gives the file, with every edit, to another app.
    fn share(&mut self) -> Task<Message> {
        let task = self.write();
        let Some(copy) = &self.copy else {
            return task;
        };
        let path = copy.path.clone();
        let shared = Task::perform(
            apart(move || device::share(&path).map_err(std::io::Error::other)),
            Message::Followed,
        );
        Task::batch([task, self.keep(), shared])
    }

    /// How often the document shown was written.
    fn writes(&self) -> u64 {
        match &self.shown {
            Shown::Pdf(window) => window.writes(),
            Shown::Image(window) => window.writes(),
            _ => 0,
        }
    }

    /// Saves the copy to the original once it was written.
    fn follow(&mut self) -> Task<Message> {
        let writes = self.writes();
        match &mut self.copy {
            Some(copy) if copy.writes != writes => {
                copy.writes = writes;
                self.keep()
            }
            _ => Task::none(),
        }
    }

    /// Saves the copy to the file it came from.
    fn keep(&self) -> Task<Message> {
        let Some(Copy {
            path,
            original: Some(original),
            ..
        }) = &self.copy
        else {
            return Task::none();
        };
        let (original, copy, turn) = (original.clone(), path.clone(), self.turn);
        Task::perform(apart(move || Ok(original.save(&copy))), move |result| {
            let result = result.unwrap_or_else(|error| Err(Failure::Refused(error)));
            Message::Kept(turn, result)
        })
    }

    /// Writes what was changed to the copy before returning.
    fn write(&mut self) -> Task<Message> {
        if let Shown::Text(window) = &mut self.shown {
            window.flush_now();
        }
        let mut failed = None;
        if let Shown::Image(window) = &mut self.shown {
            failed = window.flush_now().err();
        }
        let task = self.view_pdf(|window| window.flush_now().0);
        let writes = self.writes();
        if let Some(copy) = &mut self.copy {
            copy.writes = writes;
            copy.unwritten = failed;
        }
        task
    }

    /// Saves what was changed before returning; false if that fails, and the document must stay.
    fn settle(&mut self) -> (Task<Message>, bool) {
        let task = self.write();
        let notice = match &self.shown {
            Shown::Text(window) if window.is_unsaved() => Some(window.notice()),
            Shown::Pdf(window) if window.is_unsaved() => Some(window.notice()),
            _ => None,
        };
        let Some(copy) = &mut self.copy else {
            return (task, true);
        };
        if let Some(notice) = notice {
            copy.failed = notice.map(str::to_owned);
            return (task, false);
        }
        if copy.unwritten.is_some() {
            copy.failed = copy.unwritten.take();
            return (task, false);
        }
        if let Some(original) = &copy.original {
            let saved = original.save(&copy.path);
            copy.failed = saved.err().map(|failure| failure.to_string());
        }
        (task, copy.failed.is_none())
    }

    /// Tells the document the room it has.
    fn fit(&mut self) -> Task<Message> {
        let (mut room, mut insets) = (self.room, self.insets_below());
        let taken = self.taken();
        if taken > 0.0 {
            room.width -= taken;
            insets.right = 0.0;
        }
        Task::batch([
            self.view_pdf(|window| window.set_room(room, insets)),
            self.view_image(|window| window.set_room(room, insets)),
            self.view_text(|window| window.set_room(room, insets)),
        ])
    }

    /// Android has only an address for a file, not a path, and documents are edited in a copy.
    fn take(&mut self, file: File) -> Task<Message> {
        let (task, settled) = self.settle();
        if !settled {
            self.next = Some(file);
            return task;
        }
        if let Shown::Image(window) = &mut self.shown
            && !window.request_close()
        {
            self.next = Some(file);
            return task;
        }
        self.turn += 1;
        let turn = self.turn;
        let from = file.clone();
        let copied = Task::perform(apart(move || files_here::local(&from)), move |copy| {
            Message::Copied(turn, file.clone(), copy)
        });
        Task::batch([task, copied])
    }

    fn scaled(&mut self, scale: f32) -> Task<Message> {
        self.scale = scale;
        Task::batch([
            self.view_image(|window| window.set_device_scale(scale)),
            self.view_pdf(|window| window.set_device_scale(scale)),
        ])
    }

    fn open(&mut self, path: PathBuf, from: Option<File>) -> Task<Message> {
        let (settled, done) = self.settle();
        if !done {
            return settled;
        }
        self.keep_place();
        self.turn += 1;
        self.copy = None;
        self.forget_chat();
        let turn = self.turn;
        let kind = match filetype::detect_path(&path) {
            Ok(kind) => kind,
            Err(error) => {
                self.shown = Shown::Start(Some(error.to_string()));
                return Task::none();
            }
        };
        let lasting = from.as_ref().filter(|file| !is_from_library(file));
        let known = match lasting {
            Some(file) => file.path.clone(),
            None => once(),
        };
        versions::know_as(&path, &known);
        let text = |kind| {
            let (window, task) =
                MarkdownWindow::open_to_read(path.clone(), kind, Editing::default());
            let shown = Shown::Text(Box::new(window));
            (shown, task.map(move |message| Message::Text(turn, message)))
        };
        let image = |source| {
            let (mut window, task) = ImageWindow::open(vec![(path.clone(), source)]);
            if from.as_ref().is_some_and(|file| !takes_edits(file, &path)) {
                window.set_read_only();
            }
            let shown = Shown::Image(Box::new(window));
            (
                shown,
                task.map(move |message| Message::Image(turn, message)),
            )
        };
        let (shown, task) = match kind {
            Some(FileKind::Image(format)) => image(Source::Raster(format)),
            Some(FileKind::Svg) => image(Source::Svg),
            Some(FileKind::Markdown) => text(markdown::Kind::Markdown),
            Some(FileKind::Text) => text(markdown::Kind::Text),
            Some(FileKind::Pdf) => {
                let (mut window, task) = PdfWindow::open(path.clone());
                window.set_known_as(known.clone());
                let shown = Shown::Pdf(Box::new(window));
                (shown, task.map(move |message| Message::Pdf(turn, message)))
            }
            None => {
                let unknown = fl!("app-cannot-open");
                (Shown::Start(Some(unknown)), Task::none())
            }
        };
        if !matches!(shown, Shown::Start(_)) {
            if let Some(file) = lasting.cloned() {
                std::thread::spawn(move || recents::opened_on_phone(&file));
            }
            self.copy = Some(Copy {
                known,
                original: from
                    .filter(|file| takes_edits(file, &path))
                    .and_then(|file| Original::new(file, &path).ok()),
                path,
                failed: None,
                writes: 0,
                unwritten: None,
            });
        }
        self.shown = shown;
        Task::batch([settled, task, self.fit(), self.scaled(self.scale)])
    }

    fn view_image(
        &mut self,
        change: impl FnOnce(&mut ImageWindow) -> Task<image_window::Message>,
    ) -> Task<Message> {
        let turn = self.turn;
        match &mut self.shown {
            Shown::Image(window) => {
                change(window).map(move |message| Message::Image(turn, message))
            }
            _ => Task::none(),
        }
    }

    fn view_text(
        &mut self,
        change: impl FnOnce(&mut MarkdownWindow) -> Task<markdown::Message>,
    ) -> Task<Message> {
        let turn = self.turn;
        match &mut self.shown {
            Shown::Text(window) => change(window).map(move |message| Message::Text(turn, message)),
            _ => Task::none(),
        }
    }

    fn view_pdf(
        &mut self,
        change: impl FnOnce(&mut PdfWindow) -> Task<pdf_window::Message>,
    ) -> Task<Message> {
        let turn = self.turn;
        match &mut self.shown {
            Shown::Pdf(window) => change(window).map(move |message| Message::Pdf(turn, message)),
            _ => Task::none(),
        }
    }

    fn view(&self) -> Element<'_, Message> {
        let content = match &self.shown {
            Shown::Start(error) => {
                start::view(error.as_deref(), &self.recent, self.room, self.insets)
            }
            Shown::Pdf(window) => {
                let turn = self.turn;
                let window = window
                    .view()
                    .map(move |message| Message::Pdf(turn, message));
                self.below_failure(window)
            }
            Shown::Image(window) => {
                let turn = self.turn;
                let window = window
                    .view()
                    .map(move |message| Message::Image(turn, message));
                self.below_failure(window)
            }
            Shown::Text(window) => {
                let turn = self.turn;
                let window = window
                    .view(&self.theme())
                    .map(move |message| Message::Text(turn, message));
                self.below_failure(window)
            }
        };
        let content = container(content).style(style::surface);
        let Some(page) = self.settings.page else {
            return iced::widget::stack![content].into();
        };
        let page = self.settings.view(page, &self.system, self.insets);
        let page = container(page.map(Message::Settings)).style(style::surface);
        assistant::over(content.into(), page.into())
    }

    fn below_failure<'a>(&'a self, window: Element<'a, Message>) -> Element<'a, Message> {
        let window = self.with_assistant(window);
        let Some(failed) = self.failed() else {
            return column![phone::nothing(), window].into();
        };
        let failed = container(not_saved(failed)).padding(Padding {
            bottom: 0.0,
            ..self.insets
        });
        column![failed, window].into()
    }

    /// What the system covers of the document, under the notice of a failure if there is one.
    fn insets_below(&self) -> Padding {
        let top = if self.failed().is_some() {
            0.0
        } else {
            self.insets.top
        };
        Padding { top, ..self.insets }
    }

    fn failed(&self) -> Option<&str> {
        self.copy.as_ref()?.failed.as_deref()
    }
}

/// Whether the file can hold what is changed in the copy: not one from the photo library, or one the copy is in another format than.
fn takes_edits(file: &File, copy: &Path) -> bool {
    let converted = file.media_type.as_deref().is_some_and(|kind| {
        (kind.starts_with("image/hei") || kind == "image/avif")
            && copy.extension().is_some_and(|extension| extension == "png")
    });
    !is_from_library(file) && !converted
}

fn is_from_library(file: &File) -> bool {
    let address = file.path.to_string_lossy();
    file.path.starts_with(scramble_ui::system::files::copies())
        || ["media/picker", "photopicker"]
            .iter()
            .any(|part| address.contains(part))
}

/// A name for a document that can't be opened again, so it takes no other one's versions.
fn once() -> PathBuf {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    PathBuf::from(format!("once/{}", now.unwrap_or_default().as_nanos()))
}

/// Says that the edits are not in the file, and what can be done.
fn not_saved(why: &str) -> Element<'_, Message> {
    // An iPhone asks nothing: the copy goes to prev's folder in Files.
    let save = if cfg!(target_os = "ios") {
        fl!("phone-save-copy-files")
    } else {
        fl!("phone-save-copy")
    };
    container(
        column![
            ui::styled(why, Type::BodyMedium).style(style::error_text),
            row![
                ui::button(Kind::Text, fl!("phone-discard"))
                    .height(48.0)
                    .on_press(Message::Discard),
                ui::button(Kind::Filled, save)
                    .height(48.0)
                    .on_press(Message::SaveCopy),
            ]
            .spacing(8),
        ]
        .spacing(8),
    )
    .width(Fill)
    .padding(16)
    .style(style::chrome)
    .into()
}
