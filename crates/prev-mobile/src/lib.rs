//! A trial of prev on iPhone, iPad and Android: prev's own viewers under a small touch interface.

#[cfg(target_os = "android")]
#[allow(unsafe_code)]
mod android;
mod original;

use std::path::{Path, PathBuf};

use iced::futures::channel::oneshot;
use iced::keyboard::{self, Key, key::Named};
use iced::widget::{Id, column, container, operation, row, space};
use iced::{
    Center, Element, Event, Fill, Padding, Size, Subscription, Task, Theme, mouse, touch, window,
};
use prev::dialog::{self, phone as files_here};
use prev::filetype::{self, FileKind};
use prev::fl;
use prev::image::canvas::CanvasEvent;
use prev::image::window::{self as image_window, ImageWindow, Source};
use prev::markdown::{self, Editing, MarkdownWindow};
use prev::pdf::colors;
use prev::pdf::window::{self as pdf_window, PdfWindow};
use prev::ui::button::Kind;
use prev::ui::font::Type;
use prev::ui::icon::{self, Icon};
use prev::ui::phone::{self, Find, title, tool};
use prev::ui::{self, dropdown, scheme, style};
use prev_store::paths::{self, Locations};
use scramble_ui::desktop;
use scramble_ui::mobile::{self, File, Screen};
use scramble_ui::system::files::{Dialog, Saved};
use scramble_ui::touch::{Gesture, Gestures, Through};

use original::{Failure, Original};

const SAMPLE: &[u8] = include_bytes!("../../../packaging/app-store/documents/Annual report.pdf");
const NARROW: f32 = 600.0;
const CLOSER: f32 = 2.5;
const TEXT_STEP: f32 = 1.15;
const DEVICES: &str = if cfg!(target_os = "android") {
    "Android"
} else {
    "iPhone and iPad"
};
/// An iPhone asks nothing: the copy goes to prev's folder in Files.
const SAVE_COPY: &str = if cfg!(target_os = "ios") {
    "Save a copy in Files"
} else {
    "Save a copy"
};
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
    Dark(bool),
    Pick,
    PickImage,
    Picked(Result<Option<File>, String>),
    Copied(u32, File, Result<PathBuf, String>),
    Followed(Result<(), String>),
    Sample,
    Open(PathBuf),
    Pdf(u32, pdf_window::Message),
    /// The finger that held pages left.
    Released,
    Image(u32, image_window::Message),
    Text(u32, markdown::Message),
    Edit(bool),
    Undo(bool),
    /// A save reached the original, or didn't.
    Kept(u32, Result<(), Failure>),
    SaveCopy,
    CopySaved(u32, Result<Option<Saved>, String>),
    Discard,
    Gesture(Gesture),
    Zoom(Step),
    Search(bool),
    Back,
    Close,
}

#[derive(Debug, Clone, Copy)]
enum Step {
    Closer,
    Away,
    Whole,
}

enum Shown {
    Start(Option<String>),
    Pdf(Box<PdfWindow>),
    Image(Box<ImageWindow>),
    Text {
        window: Box<MarkdownWindow>,
        /// What a pinch has yet to change the text's size by.
        pinched: f32,
    },
}

/// The copy of a file that is shown and edited.
struct Copy {
    path: PathBuf,
    /// None if the file it came from is not known.
    original: Option<Original>,
    /// Why the last edits are only in the copy.
    failed: Option<String>,
    /// How often the document was written when it was last saved to the original.
    writes: u64,
}

struct Mobile {
    shown: Shown,
    copy: Option<Copy>,
    name: String,
    /// Tells the answers about this document from those about an earlier one.
    turn: u32,
    room: Size,
    scale: f32,
    insets: Padding,
    dark: bool,
    searching: bool,
    /// Until the fingers leave, what is shown is where they put it, not where it was last drawn.
    pinching: bool,
    search: Id,
}

pub fn run() -> iced::Result {
    #[cfg(target_os = "ios")]
    mobile::start();
    let _ = std::fs::remove_dir_all(files_here::copies());
    if let Some(locations) = Locations::defaults() {
        // Kept by the path of a copy, which only this run knows.
        let versions = files_here::copies().join("versions");
        paths::set_locations(Locations {
            versions,
            ..locations
        });
    }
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
    Dialog::new("Open a file").kind("prev", &extensions, &MEDIA_TYPES)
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
        prev::i18n::set_language(None);
        let mobile = Self {
            shown: Shown::Start(None),
            copy: None,
            name: String::new(),
            turn: 0,
            room: Size::new(390.0, 844.0),
            scale: 1.0,
            insets: Padding::ZERO,
            dark: false,
            searching: false,
            pinching: false,
            search: Id::unique(),
        };
        let dark = iced::system::theme().map(|mode| Message::Dark(mode == iced::theme::Mode::Dark));
        let given = std::env::args_os().nth(1);
        let given = given.map_or_else(Task::none, |path| Task::done(Message::Open(path.into())));
        (mobile, Task::batch([dark, given]))
    }

    fn theme(&self) -> Theme {
        scheme::theme("prev".into(), scheme::DEFAULT_SEED, self.dark)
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
            iced::system::theme_changes()
                .map(|mode| Message::Dark(mode == iced::theme::Mode::Dark)),
            mobile::events().map(Message::System),
            iced::event::listen_with(|event, _, _| match event {
                Event::Keyboard(keyboard::Event::KeyPressed {
                    key: Key::Named(Named::BrowserBack),
                    ..
                }) => Some(Message::Back),
                _ => None,
            }),
        ])
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        let task = self.act(message);
        let slides = matches!(&self.shown, Shown::Pdf(window) if window.in_slideshow());
        mobile::dress(Screen {
            full: slides,
            dark: self.dark || slides,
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
            Message::System(mobile::Event::Leaving) => self.settle().0,
            Message::System(_) => Task::none(),
            Message::Dark(dark) => {
                self.dark = dark;
                Task::none()
            }
            Message::Pick => Task::perform(files().one(), Message::Picked),
            Message::PickImage => {
                let chosen = dialog::choose_photo("Open an image".to_owned(), self.dark);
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
            Message::Released => {
                self.view_pdf(|window| window.update(pdf_window::Message::ThumbnailsReleased))
            }
            Message::Pdf(turn, _) if turn != self.turn => Task::none(),
            Message::Pdf(_, pdf_window::Message::Open) => self.act(Message::Pick),
            Message::Pdf(_, pdf_window::Message::CloseWindow) => self.act(Message::Close),
            Message::Pdf(_, pdf_window::Message::PageColors(chosen)) => {
                colors::choose(chosen);
                self.view_pdf(PdfWindow::show_colors)
            }
            Message::Pdf(_, message) => {
                let task = self.view_pdf(|window| {
                    let task = window.update(message);
                    window.take_effects();
                    task
                });
                let writes = match &self.shown {
                    Shown::Pdf(window) => window.writes(),
                    _ => 0,
                };
                match &mut self.copy {
                    Some(copy) if copy.writes != writes => {
                        copy.writes = writes;
                        Task::batch([task, self.keep()])
                    }
                    _ => task,
                }
            }
            Message::Image(_, image_window::Message::Canvas(CanvasEvent::ViewChanged { .. }))
                if self.pinching =>
            {
                Task::none()
            }
            Message::Image(turn, message) => {
                self.view_image(|window| window.update(message), Some(turn))
            }
            Message::Text(turn, markdown::Message::LinkClicked(address)) => {
                if turn == self.turn {
                    link(markdown::web_address(&address).unwrap_or(address))
                } else {
                    Task::none()
                }
            }
            Message::Text(turn, message) => {
                let saved = matches!(message, markdown::Message::Saved(_, Ok(())));
                let task = self.view_text(|window| window.update(message), Some(turn));
                if saved && turn == self.turn {
                    Task::batch([task, self.keep()])
                } else {
                    task
                }
            }
            Message::Edit(edit) => {
                self.searching = false;
                let none = markdown::Message::SearchChanged(String::new());
                Task::batch([
                    self.view_text(|window| window.update(none), None),
                    self.view_text(|window| window.edit_reading(edit), None),
                ])
            }
            Message::Undo(redo) => self.view_text(|window| window.undo_edit(redo), None),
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
                let dialog = Dialog::new("Save a copy").kind("", &[], &[kind]);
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
                if let Some(name) = &file.name {
                    self.name = stem(Path::new(name));
                }
                copy.failed = original
                    .move_to(file, &copy.path)
                    .err()
                    .map(|error| error.to_string());
                task
            }
            Message::Discard => {
                self.leave();
                Task::none()
            }
            Message::Gesture(Gesture::Pinched) => {
                self.pinching = false;
                Task::none()
            }
            Message::Gesture(gesture) => {
                self.pinching = matches!(gesture, Gesture::Pinch { .. }) || self.pinching;
                self.gestured(gesture)
            }
            Message::Zoom(step) => match &self.shown {
                Shown::Image(_) => {
                    let message = match step {
                        Step::Closer => image_window::Message::ZoomIn,
                        Step::Away => image_window::Message::ZoomOut,
                        Step::Whole => image_window::Message::FitToWindow,
                    };
                    self.view_image(|window| window.update(message), None)
                }
                Shown::Text { .. } => match step {
                    Step::Closer => self.view_text(|window| window.zoom_reading(true), None),
                    Step::Away => self.view_text(|window| window.zoom_reading(false), None),
                    Step::Whole => Task::none(),
                },
                _ => Task::none(),
            },
            Message::Search(searching) => {
                self.searching = searching;
                if searching {
                    operation::focus(self.search.clone())
                } else {
                    let none = markdown::Message::SearchChanged(String::new());
                    self.view_text(|window| window.update(none), None)
                }
            }
            Message::Back if self.searching => self.act(Message::Search(false)),
            Message::Back if matches!(self.shown, Shown::Start(_)) => {
                mobile::move_to_background();
                Task::none()
            }
            Message::Back if self.is_editing() => self.act(Message::Edit(false)),
            Message::Back => {
                let mut closed = None;
                let task = self.view_pdf(|window| {
                    closed = Some(window.back());
                    Task::none()
                });
                match closed.flatten() {
                    Some(closing) => {
                        let turn = self.turn;
                        closing.map(move |message| Message::Pdf(turn, message))
                    }
                    None => Task::batch([task, self.act(Message::Close)]),
                }
            }
            Message::Close => {
                let (task, settled) = self.settle();
                if settled {
                    self.leave();
                }
                task
            }
        }
    }

    fn leave(&mut self) {
        self.turn += 1;
        self.searching = false;
        self.shown = Shown::Start(None);
        self.copy = None;
    }

    fn is_editing(&self) -> bool {
        matches!(&self.shown, Shown::Text { window, .. } if window.is_editing())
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
        if let Shown::Text { window, .. } = &mut self.shown {
            window.flush_now();
        }
        let task = self.view_pdf(|window| window.flush_now().0);
        if let (Shown::Pdf(window), Some(copy)) = (&self.shown, &mut self.copy) {
            copy.writes = window.writes();
        }
        task
    }

    /// Saves what was changed before returning; false if that fails, and the document must stay.
    fn settle(&mut self) -> (Task<Message>, bool) {
        let task = self.write();
        let notice = match &self.shown {
            Shown::Text { window, .. } if window.is_unsaved() => Some(window.notice()),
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
        if let Some(original) = &copy.original {
            let saved = original.save(&copy.path);
            copy.failed = saved.err().map(|failure| failure.to_string());
        }
        (task, copy.failed.is_none())
    }

    /// Tells the document the room it has.
    fn fit(&mut self) -> Task<Message> {
        let (room, insets) = (self.room, self.insets);
        self.view_pdf(|window| window.set_room(room, insets))
    }

    /// Android has only an address for a file, not a path, and documents are edited in a copy.
    fn take(&mut self, file: File) -> Task<Message> {
        let (task, settled) = self.settle();
        if !settled {
            return task;
        }
        let picture = |path: &Path| {
            matches!(
                filetype::detect_path(path),
                Ok(Some(FileKind::Image(_) | FileKind::Svg))
            )
        };
        if file.path.is_absolute() && picture(&file.path) {
            return Task::batch([task, self.open(file.path, None)]);
        }
        self.turn += 1;
        let turn = self.turn;
        let from = file.clone();
        let copied = Task::perform(apart(move || files_here::local(&from)), move |copy| {
            Message::Copied(turn, file.clone(), copy)
        });
        Task::batch([task, copied])
    }

    fn gestured(&mut self, gesture: Gesture) -> Task<Message> {
        match &mut self.shown {
            Shown::Image(_) => self.view_image(|window| moved(window, gesture), None),
            Shown::Text { pinched, .. } => {
                let Gesture::Pinch { factor, .. } = gesture else {
                    return Task::none();
                };
                *pinched *= factor;
                let closer = *pinched >= TEXT_STEP;
                if !closer && *pinched > 1.0 / TEXT_STEP {
                    return Task::none();
                }
                *pinched = 1.0;
                self.view_text(|window| window.zoom_reading(closer), None)
            }
            _ => Task::none(),
        }
    }

    fn scaled(&mut self, scale: f32) -> Task<Message> {
        self.scale = scale;
        if matches!(self.shown, Shown::Image(_)) {
            return self.view_image(|window| window.set_device_scale(scale), None);
        }
        self.view_pdf(|window| window.set_device_scale(scale))
    }

    fn open(&mut self, path: PathBuf, from: Option<File>) -> Task<Message> {
        let (settled, done) = self.settle();
        if !done {
            return settled;
        }
        self.turn += 1;
        self.copy = None;
        self.searching = false;
        self.pinching = false;
        self.name = stem(&path);
        let turn = self.turn;
        let kind = match filetype::detect_path(&path) {
            Ok(kind) => kind,
            Err(error) => {
                self.shown = Shown::Start(Some(error.to_string()));
                return Task::none();
            }
        };
        let text = |kind| {
            let (window, task) =
                MarkdownWindow::open_to_read(path.clone(), kind, Editing::default());
            let shown = Shown::Text {
                window: Box::new(window),
                pinched: 1.0,
            };
            (shown, task.map(move |message| Message::Text(turn, message)))
        };
        let image = |source| {
            let (window, task) = ImageWindow::open(vec![(path.clone(), source)]);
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
                if let Some(file) = &from {
                    window.set_known_as(file.path.clone());
                }
                let shown = Shown::Pdf(Box::new(window));
                (shown, task.map(move |message| Message::Pdf(turn, message)))
            }
            None => {
                let unknown = "prev can't open this kind of file.";
                (Shown::Start(Some(unknown.to_owned())), Task::none())
            }
        };
        if matches!(shown, Shown::Pdf(_) | Shown::Text { .. }) {
            self.copy = Some(Copy {
                original: from.and_then(|file| Original::new(file, &path).ok()),
                path,
                failed: None,
                writes: 0,
            });
        }
        self.shown = shown;
        Task::batch([settled, task, self.fit(), self.scaled(self.scale)])
    }

    fn view_image(
        &mut self,
        change: impl FnOnce(&mut ImageWindow) -> Task<image_window::Message>,
        of: Option<u32>,
    ) -> Task<Message> {
        let turn = self.turn;
        match &mut self.shown {
            Shown::Image(window) if of.is_none_or(|of| of == turn) => {
                change(window).map(move |message| Message::Image(turn, message))
            }
            _ => Task::none(),
        }
    }

    fn view_text(
        &mut self,
        change: impl FnOnce(&mut MarkdownWindow) -> Task<markdown::Message>,
        of: Option<u32>,
    ) -> Task<Message> {
        let turn = self.turn;
        match &mut self.shown {
            Shown::Text { window, .. } if of.is_none_or(|of| of == turn) => {
                change(window).map(move |message| Message::Text(turn, message))
            }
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
            Shown::Start(error) => self.start(error.as_deref()),
            Shown::Pdf(window) => {
                let turn = self.turn;
                let window = window
                    .view()
                    .map(move |message| Message::Pdf(turn, message));
                match self.failed() {
                    Some(failed) => column![
                        container(not_saved(failed)).padding(Padding {
                            bottom: 0.0,
                            ..self.insets
                        }),
                        window
                    ]
                    .into(),
                    None => window,
                }
            }
            Shown::Image(window) => self.image(window),
            Shown::Text { window, .. } => self.text(window, self.failed()),
        };
        container(content).style(style::surface).into()
    }

    fn failed(&self) -> Option<&str> {
        self.copy.as_ref()?.failed.as_deref()
    }

    fn start<'a>(&'a self, error: Option<&'a str>) -> Element<'a, Message> {
        let mut content = column![
            icon::icon(Icon::Draft, 56).style(style::primary_text),
            ui::styled("prev", Type::HeadlineMedium),
            ui::styled(
                format!(
                    "A trial for {DEVICES}. It opens PDFs, Markdown and text files to read and edit, and images to look at."
                ),
                Type::BodyLarge
            )
            .center()
            .style(style::on_surface_variant),
        ]
        .spacing(16)
        .align_x(Center)
        .max_width(360);
        if let Some(error) = error {
            content = content.push(
                ui::styled(error, Type::BodyMedium)
                    .center()
                    .style(style::error_text),
            );
        }
        content = content
            .push(space().height(8))
            .push(
                ui::button(Kind::Filled, "Open a PDF, Markdown or text")
                    .height(48.0)
                    .on_press(Message::Pick),
            )
            .push(
                ui::button(Kind::Tonal, "Open an image")
                    .height(48.0)
                    .on_press(Message::PickImage),
            )
            .push(
                ui::button(Kind::Text, "Try a sample")
                    .height(48.0)
                    .on_press(Message::Sample),
            );
        container(content)
            .center(Fill)
            .padding(self.insets)
            .padding(24)
            .into()
    }

    fn image<'a>(&'a self, window: &'a ImageWindow) -> Element<'a, Message> {
        let turn = self.turn;
        let image = window
            .canvas()
            .map(move |message| Message::Image(turn, message));
        let bar = self.bar(true, []);
        self.under_bar(
            bar,
            Gestures::new(image, Message::Gesture).through(Through::Scrolling),
        )
    }

    fn text<'a>(
        &'a self,
        window: &'a MarkdownWindow,
        failed: Option<&'a str>,
    ) -> Element<'a, Message> {
        let turn = self.turn;
        let editing = window.is_editing();
        let room = Padding {
            top: 20.0,
            right: 20.0 + self.insets.right,
            bottom: 20.0 + self.insets.bottom,
            left: 20.0 + self.insets.left,
        };
        // Made before the bar, as it counts the matches.
        let page = if editing {
            window.editing_view(Padding {
                bottom: 20.0,
                ..room
            })
        } else {
            window.reading_view(&self.theme(), room)
        };
        let page = page.map(move |message| Message::Text(turn, message));
        let bar = if self.searching {
            let (query, current, found) = window.search();
            let count = match (query.trim().is_empty(), current, found) {
                (true, ..) => String::new(),
                (_, _, 0) | (_, None, _) => fl!("pdf-search-not-found"),
                (_, Some(current), found) => {
                    let current = current + 1;
                    fl!("pdf-search-match", current = current, total = found)
                }
            };
            phone::search(self.search.clone(), query, count, move |step| match step {
                Find::Typed(query) => Message::Text(turn, markdown::Message::SearchChanged(query)),
                Find::Next => Message::Text(turn, markdown::Message::NextMatch),
                Find::Previous => Message::Text(turn, markdown::Message::PreviousMatch),
                Find::Close => Message::Search(false),
            })
        } else {
            let mut tools = vec![tool(Icon::Search, fl!("pdf-search"), Message::Search(true))];
            if editing {
                tools.insert(
                    0,
                    tool(
                        Icon::Undo,
                        fl!("pdf-undo"),
                        window.can_undo(false).then_some(Message::Undo(false)),
                    ),
                );
                tools.insert(
                    1,
                    tool(
                        Icon::Redo,
                        fl!("pdf-redo"),
                        window.can_undo(true).then_some(Message::Undo(true)),
                    ),
                );
                tools.push(tool(
                    Icon::Check,
                    fl!("markup-note-done"),
                    Message::Edit(false),
                ));
            } else if window.is_readable() {
                tools.push(tool(Icon::Edit, fl!("menu-edit"), Message::Edit(true)));
            }
            self.bar(false, tools)
        };
        // The editor follows fingers by itself, and stays clear of the keyboard.
        let page: Element<'_, Message> = if editing {
            container(page)
                .padding(Padding::ZERO.bottom(self.insets.bottom))
                .into()
        } else {
            Gestures::new(page, Message::Gesture)
                .through(Through::Everything)
                .into()
        };
        match failed {
            Some(failed) => self.under_bar(bar, column![not_saved(failed), page]),
            None => self.under_bar(bar, page),
        }
    }

    fn under_bar<'a>(
        &self,
        bar: Vec<Element<'a, Message>>,
        content: impl Into<Element<'a, Message>>,
    ) -> Element<'a, Message> {
        column![phone::top(bar, self.insets), content.into()].into()
    }

    fn bar<'a>(
        &'a self,
        fits: bool,
        tools: impl IntoIterator<Item = Element<'a, Message>>,
    ) -> Vec<Element<'a, Message>> {
        let back = tool(Icon::ArrowBack, fl!("menu-back"), Message::Close);
        let mut bar = vec![back, title(self.name.as_str())];
        if self.room.width >= NARROW {
            let zoom = |glyph, label, step| tool(glyph, label, Message::Zoom(step));
            bar.push(zoom(Icon::ZoomOut, fl!("pdf-zoom-out"), Step::Away));
            bar.push(zoom(Icon::ZoomIn, fl!("pdf-zoom-in"), Step::Closer));
            if fits {
                bar.push(zoom(Icon::FitPage, fl!("pdf-fit-page"), Step::Whole));
            }
        }
        bar.extend(tools);
        if !self.is_editing() {
            bar.push(tool(Icon::FolderOpen, fl!("action-open"), Message::Pick));
        }
        bar
    }
}

fn moved(window: &mut ImageWindow, gesture: Gesture) -> Task<image_window::Message> {
    match gesture {
        Gesture::Scroll(by) => window.scroll_by(by.x, by.y),
        Gesture::Pinch { factor, around, .. } => window.zoom_by(factor, (around.x, around.y)),
        Gesture::DoubleTap(at) if window.is_fitted() => window.zoom_by(CLOSER, (at.x, at.y)),
        Gesture::DoubleTap(_) => window.fit_whole(),
        _ => Task::none(),
    }
}

fn stem(path: &Path) -> String {
    path.file_stem()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Says that the edits are not in the file, and what can be done.
fn not_saved(why: &str) -> Element<'_, Message> {
    container(
        column![
            ui::styled(why, Type::BodyMedium).style(style::error_text),
            row![
                ui::button(Kind::Text, "Discard changes")
                    .height(48.0)
                    .on_press(Message::Discard),
                ui::button(Kind::Filled, SAVE_COPY)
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
