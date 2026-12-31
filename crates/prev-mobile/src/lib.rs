//! A trial of prev on iPhone, iPad and Android: prev's own viewers under a small touch interface.

#[cfg(target_os = "android")]
#[allow(unsafe_code)]
mod android;
mod original;

use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use iced::futures::channel::oneshot;
use iced::keyboard::{self, Key, key::Named};
use iced::widget::scrollable::{AbsoluteOffset, Direction};
use iced::widget::{Id, column, container, operation, row, scrollable, space, stack, text_input};
use iced::{Center, Element, Event, Fill, Padding, Subscription, Task, Theme, window};
use prev::filetype::{self, FileKind};
use prev::fl;
use prev::i18n::{Describe, lasting};
use prev::image::canvas::CanvasEvent;
use prev::image::window::{self as image_window, ImageWindow, Source};
use prev::markdown::{self, Editing, MarkdownWindow};
use prev::pdf::canvas::PageCanvas;
use prev::pdf::layout::Fit;
use prev::pdf::viewer::{Granularity, PdfMessage, PdfViewer, Request, TextSelection, Zoom};
use prev::ui::button::Kind;
use prev::ui::font::Type;
use prev::ui::icon::{self, Icon};
use prev::ui::{self, component, scheme, style};
use prev_pdf::engine::{Engine, Error};
use prev_pdf::page_colors::PageColors;
use prev_pdf::pdfium_engine::PdfiumEngine;
use prev_pdf::worker::{DocumentHandle, DocumentInfo, Opened, RenderPool, flatten};

use scramble_ui::desktop;
use scramble_ui::mobile::{self, Enter, Field, File, Screen};
use scramble_ui::system::files::{Choice, Dialog, Photos, Saved};
use scramble_ui::touch::{Fingertip, Gesture, Gestures, Through};

use original::{Failure, Original};

const SAMPLE: &[u8] = include_bytes!("../../../packaging/app-store/documents/Annual report.pdf");
const BAR: f32 = 56.0;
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
    Opened(u32, Result<Opened, Error>),
    Password(String),
    Unlock,
    Unlocked(u32, Result<Option<DocumentInfo>, Error>),
    Viewer(PdfMessage),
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
    Copy,
    Colors,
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
    Opening(DocumentHandle),
    Locked {
        handle: DocumentHandle,
        password: String,
        wrong: bool,
    },
    Document(Box<PdfViewer>),
    Image(Box<ImageWindow>),
    Text {
        window: Box<MarkdownWindow>,
        copy: PathBuf,
        /// None if the file it came from is not known.
        original: Option<Original>,
        /// Why the last edits are only in the copy.
        failed: Option<String>,
        /// What a pinch has yet to change the text's size by.
        pinched: f32,
    },
}

struct Mobile {
    shown: Shown,
    name: String,
    /// Tells the answers about this document from those about an earlier one.
    turn: u32,
    width: f32,
    scale: f32,
    insets: Padding,
    dark: bool,
    colors: PageColors,
    searching: bool,
    /// Until the fingers leave, what is shown is where they put it, not where it was last drawn.
    pinching: bool,
    pages: Id,
    search: Id,
}

pub fn run() -> iced::Result {
    #[cfg(target_os = "ios")]
    mobile::start();
    let _ = std::fs::remove_dir_all(copies());
    #[cfg(target_os = "ios")]
    read_fixed_width();
    iced::application(Mobile::new, Mobile::update, Mobile::view)
        .settings(iced::Settings {
            fonts: ui::font::files()
                .chain([prev::icons::FONT_FILE].map(Into::into))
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

fn copies() -> PathBuf {
    std::env::temp_dir().join("opened")
}

/// Android has the HEIC and AVIF decoders that prev does not carry.
fn copied(file: &File) -> std::io::Result<PathBuf> {
    let decoded = file
        .media_type
        .as_deref()
        .is_some_and(|kind| kind.starts_with("image/hei") || kind == "image/avif");
    if decoded {
        file.save_png(&copies())
    } else {
        file.copy_to(&copies())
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

fn render_pool() -> Arc<RenderPool> {
    static POOL: OnceLock<Arc<RenderPool>> = OnceLock::new();
    Arc::clone(POOL.get_or_init(|| RenderPool::new(RenderPool::default_threads())))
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
            name: String::new(),
            turn: 0,
            width: 390.0,
            scale: 1.0,
            insets: Padding::ZERO,
            dark: false,
            colors: PageColors::Original,
            searching: false,
            pinching: false,
            pages: Id::unique(),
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
        Subscription::batch([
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
        mobile::dress(Screen {
            dark: self.dark,
            ..Screen::default()
        });
        task
    }

    fn act(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Window(id, event) => match event {
                window::Event::Opened { size, .. } | window::Event::Resized(size) => {
                    self.width = size.width;
                    window::scale_factor(id).map(Message::Scale)
                }
                window::Event::Rescaled(scale) => self.scaled(scale),
                _ => Task::none(),
            },
            Message::Scale(scale) => self.scaled(scale),
            Message::System(mobile::Event::Insets(insets)) => {
                self.insets = insets;
                Task::none()
            }
            Message::System(mobile::Event::Opened(files)) => files
                .into_iter()
                .find(|file| !file.is_link())
                .map_or_else(Task::none, |file| self.take(file)),
            Message::System(mobile::Event::Leaving) => {
                self.settle();
                Task::none()
            }
            Message::System(_) => Task::none(),
            Message::Dark(dark) => {
                self.dark = dark;
                Task::none()
            }
            Message::Pick => Task::perform(files().one(), Message::Picked),
            Message::PickImage => {
                let choice = Choice {
                    photos: "Photo gallery".to_owned(),
                    files: "Files".to_owned(),
                    cancel: fl!("common-cancel"),
                };
                let image = Dialog::new("Open an image")
                    .kind("Images", &[], &["image/*"])
                    .photos_or_files(Photos::Pictures, choice)
                    .dark(self.dark);
                Task::perform(image.one(), Message::Picked)
            }
            Message::Picked(Ok(Some(file))) => self.take(file),
            Message::Picked(Ok(None)) | Message::Followed(Ok(())) => Task::none(),
            Message::Copied(turn, ..) if turn != self.turn => Task::none(),
            Message::Copied(_, file, Ok(path)) => self.open(path, Some(file)),
            Message::Picked(Err(error)) | Message::Copied(_, _, Err(error)) => {
                if !self.settle() {
                    return Task::none();
                }
                self.shown = Shown::Start(Some(error));
                Task::none()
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
            Message::Opened(turn, _) | Message::Unlocked(turn, _) if turn != self.turn => {
                Task::none()
            }
            Message::Opened(_, Ok(Opened::Ready(info))) => self.ready(info),
            Message::Opened(_, Ok(Opened::NeedsPassword)) => {
                if let Shown::Opening(handle) = &self.shown {
                    self.shown = Shown::Locked {
                        handle: handle.clone(),
                        password: String::new(),
                        wrong: false,
                    };
                }
                Task::none()
            }
            Message::Opened(_, Err(error)) | Message::Unlocked(_, Err(error)) => {
                self.shown = Shown::Start(Some(format!(
                    "{}: {}",
                    fl!("pdf-open-failed"),
                    error.describe()
                )));
                Task::none()
            }
            Message::Password(typed) => {
                if let Shown::Locked { password, .. } = &mut self.shown {
                    *password = typed;
                }
                Task::none()
            }
            Message::Unlock => {
                let Shown::Locked {
                    handle, password, ..
                } = &self.shown
                else {
                    return Task::none();
                };
                let turn = self.turn;
                Task::perform(handle.authenticate(password.clone()), move |result| {
                    Message::Unlocked(turn, flatten(result))
                })
            }
            Message::Unlocked(_, Ok(Some(info))) => self.ready(info),
            Message::Unlocked(_, Ok(None)) => {
                if let Shown::Locked {
                    password, wrong, ..
                } = &mut self.shown
                {
                    password.clear();
                    *wrong = true;
                }
                Task::none()
            }
            Message::Viewer(PdfMessage::ViewChanged(view)) if self.pinching => {
                self.view_pages(|viewer| match (viewer.view.width, viewer.view.height) {
                    size if size == (view.width, view.height) => Task::none(),
                    _ => viewer.update(PdfMessage::ViewChanged(view)),
                })
            }
            Message::Viewer(message) => self.view_pages(|viewer| viewer.update(message)),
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
                if let Shown::Text { failed, .. } = &mut self.shown {
                    *failed = result.err().map(|failure| failure.to_string());
                }
                Task::none()
            }
            Message::SaveCopy => {
                let Shown::Text { copy, .. } = &self.shown else {
                    return Task::none();
                };
                let name = copy
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let turn = self.turn;
                let dialog = Dialog::new("Save a copy").kind("Text", &[], &["text/plain"]);
                Task::perform(async move { dialog.save(&name).await }, move |saved| {
                    Message::CopySaved(turn, saved)
                })
            }
            Message::CopySaved(_, saved) => {
                let Shown::Text {
                    window,
                    copy,
                    original,
                    failed,
                    ..
                } = &mut self.shown
                else {
                    return Task::none();
                };
                window.flush_now();
                let file = match saved {
                    Ok(Some(saved)) => saved.file,
                    Ok(None) => return Task::none(),
                    Err(error) => {
                        *failed = Some(error);
                        return Task::none();
                    }
                };
                let Some(original) = original else {
                    return Task::none();
                };
                if let Some(name) = &file.name {
                    self.name = stem(Path::new(name));
                }
                *failed = original
                    .move_to(file, copy)
                    .err()
                    .map(|error| error.to_string());
                Task::none()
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
                Shown::Document(_) => {
                    let zoom = match step {
                        Step::Closer => Zoom::In,
                        Step::Away => Zoom::Out,
                        Step::Whole => Zoom::FitPage,
                    };
                    self.view_pages(|viewer| viewer.update(PdfMessage::Zoom(zoom)))
                }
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
            Message::Copy => self.view_pages(|viewer| {
                let copied = viewer.copy_selection();
                viewer.selection = None;
                copied
            }),
            Message::Colors => {
                self.colors = match self.colors {
                    PageColors::Original => PageColors::Paper,
                    PageColors::Paper => PageColors::Dark,
                    PageColors::Dark => PageColors::Original,
                };
                let colors = self.colors;
                self.view_pages(|viewer| viewer.show_in(colors))
            }
            Message::Search(searching) => {
                self.searching = searching;
                if searching {
                    operation::focus(self.search.clone())
                } else if matches!(self.shown, Shown::Text { .. }) {
                    let none = markdown::Message::SearchChanged(String::new());
                    self.view_text(|window| window.update(none), None)
                } else {
                    self.view_pages(|viewer| {
                        viewer.update(PdfMessage::SearchChanged(String::new()))
                    })
                }
            }
            Message::Back if self.searching => self.act(Message::Search(false)),
            Message::Back if matches!(self.shown, Shown::Start(_)) => {
                mobile::move_to_background();
                Task::none()
            }
            Message::Back if self.is_editing() => self.act(Message::Edit(false)),
            Message::Back | Message::Close => {
                if self.settle() {
                    self.leave();
                }
                Task::none()
            }
        }
    }

    fn leave(&mut self) {
        self.turn += 1;
        self.searching = false;
        self.shown = Shown::Start(None);
    }

    fn is_editing(&self) -> bool {
        matches!(&self.shown, Shown::Text { window, .. } if window.is_editing())
    }

    /// Saves the copy to the file it came from.
    fn keep(&self) -> Task<Message> {
        let Shown::Text {
            copy,
            original: Some(original),
            ..
        } = &self.shown
        else {
            return Task::none();
        };
        let (original, copy, turn) = (original.clone(), copy.clone(), self.turn);
        Task::perform(apart(move || Ok(original.save(&copy))), move |result| {
            let result = result.unwrap_or_else(|error| Err(Failure::Refused(error)));
            Message::Kept(turn, result)
        })
    }

    /// Saves what was typed before returning; false if that fails, and the text must stay.
    fn settle(&mut self) -> bool {
        let Shown::Text {
            window,
            copy,
            original,
            failed,
            ..
        } = &mut self.shown
        else {
            return true;
        };
        window.flush_now();
        if window.is_unsaved() {
            *failed = window.notice().map(str::to_owned);
            return false;
        }
        let Some(original) = original else {
            return true;
        };
        *failed = original.save(copy).err().map(|failure| failure.to_string());
        failed.is_none()
    }

    /// Android has only an address for a file, not a path, and text is edited in a copy.
    fn take(&mut self, file: File) -> Task<Message> {
        if !self.settle() {
            return Task::none();
        }
        let text = |path: &Path| {
            matches!(
                filetype::detect_path(path),
                Ok(Some(FileKind::Markdown | FileKind::Text))
            )
        };
        if file.path.is_absolute() && !text(&file.path) {
            return self.open(file.path, None);
        }
        self.turn += 1;
        let turn = self.turn;
        let from = file.clone();
        Task::perform(apart(move || copied(&from)), move |copy| {
            Message::Copied(turn, file.clone(), copy)
        })
    }

    fn gestured(&mut self, gesture: Gesture) -> Task<Message> {
        match &mut self.shown {
            Shown::Document(_) => self.view_pages(|viewer| gestured(viewer, gesture)),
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
        self.view_pages(|viewer| viewer.update(PdfMessage::DeviceScale(scale)))
    }

    fn open(&mut self, path: PathBuf, from: Option<File>) -> Task<Message> {
        if !self.settle() {
            return Task::none();
        }
        self.turn += 1;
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
                original: from
                    .clone()
                    .and_then(|file| Original::new(file, &path).ok()),
                copy: path.clone(),
                failed: None,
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
                let engine: Arc<dyn Engine> = Arc::new(PdfiumEngine);
                let (handle, opened) = DocumentHandle::open(engine, path);
                let task =
                    Task::perform(opened, move |result| Message::Opened(turn, flatten(result)));
                (Shown::Opening(handle), task)
            }
            None => {
                let unknown = "prev can't open this kind of file.";
                (Shown::Start(Some(unknown.to_owned())), Task::none())
            }
        };
        self.shown = shown;
        Task::batch([task, self.scaled(self.scale)])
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

    fn ready(&mut self, info: DocumentInfo) -> Task<Message> {
        let handle = match &self.shown {
            Shown::Opening(handle) | Shown::Locked { handle, .. } => handle.clone(),
            _ => return Task::none(),
        };
        let mut viewer = PdfViewer::new(handle, info, render_pool());
        viewer.colors = self.colors;
        self.shown = Shown::Document(Box::new(viewer));
        self.scaled(self.scale)
    }

    fn view_pages(
        &mut self,
        change: impl FnOnce(&mut PdfViewer) -> Task<PdfMessage>,
    ) -> Task<Message> {
        let Shown::Document(viewer) = &mut self.shown else {
            return Task::none();
        };
        let mut tasks = vec![change(viewer).map(Message::Viewer)];
        for request in viewer.take_requests() {
            match request {
                Request::ScrollTo { x, y } => tasks.push(operation::scroll_to(
                    self.pages.clone(),
                    AbsoluteOffset {
                        x: Some(x),
                        y: Some(y),
                    },
                )),
                Request::OpenUri(uri) => tasks.push(link(uri)),
                _ => {}
            }
        }
        Task::batch(tasks)
    }

    fn view(&self) -> Element<'_, Message> {
        let content = match &self.shown {
            Shown::Start(error) => self.start(error.as_deref()),
            Shown::Opening(_) => container(ui::styled(fl!("pdf-opening"), Type::BodyLarge))
                .center(Fill)
                .into(),
            Shown::Locked {
                password, wrong, ..
            } => self.locked(password, *wrong),
            Shown::Document(viewer) => self.document(viewer),
            Shown::Image(window) => self.image(window),
            Shown::Text { window, failed, .. } => self.text(window, failed.as_deref()),
        };
        container(content).style(style::surface).into()
    }

    fn start<'a>(&'a self, error: Option<&'a str>) -> Element<'a, Message> {
        let mut content = column![
            icon::icon(Icon::Draft, 56).style(style::primary_text),
            ui::styled("prev", Type::HeadlineMedium),
            ui::styled(
                format!(
                    "A trial for {DEVICES}. It opens Markdown and text files to read and edit, and PDFs and images to read."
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

    fn locked<'a>(&'a self, password: &'a str, wrong: bool) -> Element<'a, Message> {
        let mut content = column![
            icon::icon(Icon::Lock, 48).style(style::on_surface_variant),
            ui::styled(
                fl!("pdf-password-protected", name = self.name.as_str()),
                Type::TitleLarge
            )
            .center(),
            component::text_field(
                lasting(fl!("pdf-password")),
                password,
                component::Backdrop::Surface,
                |input| input
                    .secure(true)
                    .on_input(Message::Password)
                    .on_submit(Message::Unlock),
            ),
        ]
        .spacing(16)
        .align_x(Center)
        .max_width(320);
        if wrong {
            content = content.push(
                ui::styled(fl!("pdf-password-wrong"), Type::BodyMedium).style(style::error_text),
            );
        }
        content = content.push(
            row![
                ui::button(Kind::Text, fl!("common-close"))
                    .height(48.0)
                    .on_press(Message::Close),
                ui::button(Kind::Filled, fl!("pdf-unlock"))
                    .height(48.0)
                    .on_press(Message::Unlock),
            ]
            .spacing(8),
        );
        // Above the middle, clear of the keyboard.
        container(content)
            .center_x(Fill)
            .height(Fill)
            .padding(Padding {
                top: self.insets.top + 72.0,
                right: 24.0,
                bottom: 0.0,
                left: 24.0,
            })
            .into()
    }

    fn document<'a>(&'a self, viewer: &'a PdfViewer) -> Element<'a, Message> {
        let bar = if self.searching {
            self.search_pages(viewer)
        } else {
            let page = format!(
                "{} {}",
                viewer.page_label(viewer.current),
                fl!("pdf-page-of", count = viewer.page_count())
            );
            let page = ui::styled(page, Type::LabelLarge).style(style::on_surface_variant);
            let tools = [
                tool(Icon::DarkMode, Message::Colors),
                tool(Icon::Search, Message::Search(true)),
            ];
            self.bar(Some(page.into()), true, tools)
        };
        let scrollbar = component::thin_scrollbar();
        let pages = scrollable(PageCanvas::new(viewer, Message::Viewer))
            .id(self.pages.clone())
            .direction(Direction::Both {
                vertical: scrollbar,
                horizontal: scrollbar,
            })
            .style(style::scrollbar)
            .width(Fill)
            .height(Fill);
        let pages = Gestures::new(pages, Message::Gesture).through(Through::Scrolling);
        let copy: Element<'_, Message> = if viewer.selection.is_some() {
            container(
                prev::ui::button::with_icon(Kind::Filled, Icon::ContentCopy, "Copy")
                    .height(48.0)
                    .on_press(Message::Copy),
            )
            .center_x(Fill)
            .align_bottom(Fill)
            .padding(Padding::ZERO.bottom(24.0 + self.insets.bottom))
            .into()
        } else {
            space().into()
        };
        self.under_bar(bar, stack![pages, copy])
    }

    fn image<'a>(&'a self, window: &'a ImageWindow) -> Element<'a, Message> {
        let turn = self.turn;
        let image = window
            .canvas()
            .map(move |message| Message::Image(turn, message));
        let bar = self.bar(None, true, []);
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
            self.search_bar(query, count, move |step| {
                Message::Text(
                    turn,
                    match step {
                        Find::Typed(query) => markdown::Message::SearchChanged(query),
                        Find::Next => markdown::Message::NextMatch,
                        Find::Previous => markdown::Message::PreviousMatch,
                    },
                )
            })
        } else {
            let mut tools = vec![tool(Icon::Search, Message::Search(true))];
            if editing {
                tools.insert(
                    0,
                    tool_if(Icon::Undo, window.can_undo(false), Message::Undo(false)),
                );
                tools.insert(
                    1,
                    tool_if(Icon::Redo, window.can_undo(true), Message::Undo(true)),
                );
                tools.push(tool(Icon::Check, Message::Edit(false)));
            } else if window.is_readable() {
                tools.push(tool(Icon::Edit, Message::Edit(true)));
            }
            self.bar(None, false, tools)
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
        bar: Element<'a, Message>,
        content: impl Into<Element<'a, Message>>,
    ) -> Element<'a, Message> {
        let bar = container(bar)
            .width(Fill)
            .height(BAR + self.insets.top)
            .padding(Padding {
                top: self.insets.top,
                right: 8.0 + self.insets.right,
                bottom: 0.0,
                left: 8.0 + self.insets.left,
            })
            .align_y(Center)
            .style(style::chrome);
        column![Fingertip::new(bar), content.into()].into()
    }

    fn bar<'a>(
        &'a self,
        place: Option<Element<'a, Message>>,
        fits: bool,
        tools: impl IntoIterator<Item = Element<'a, Message>>,
    ) -> Element<'a, Message> {
        let title = container(
            ui::styled(self.name.as_str(), Type::TitleMedium)
                .wrapping(iced::widget::text::Wrapping::None),
        )
        .width(Fill)
        .clip(true);
        let mut bar = row![tool(Icon::ArrowBack, Message::Close), title]
            .spacing(4)
            .align_y(Center)
            .push(place);
        if self.width >= NARROW {
            bar = bar
                .push(tool(Icon::ZoomOut, Message::Zoom(Step::Away)))
                .push(tool(Icon::ZoomIn, Message::Zoom(Step::Closer)));
            if fits {
                bar = bar.push(tool(Icon::FitPage, Message::Zoom(Step::Whole)));
            }
        }
        let bar = bar.extend(tools);
        if self.is_editing() {
            return bar.into();
        }
        bar.push(tool(Icon::FolderOpen, Message::Pick)).into()
    }

    fn search_pages<'a>(&'a self, viewer: &'a PdfViewer) -> Element<'a, Message> {
        let search = &viewer.search;
        let shown = search.current.map(|current| current + 1);
        let found = match (search.query.is_empty(), shown) {
            (true, _) => String::new(),
            (_, Some(current)) => fl!(
                "pdf-search-match",
                current = current,
                total = search.matches.len()
            ),
            (_, None) if search.finished => fl!("pdf-search-not-found"),
            _ => fl!("pdf-searching"),
        };
        self.search_bar(&search.query, found, |step| {
            Message::Viewer(match step {
                Find::Typed(query) => PdfMessage::SearchChanged(query),
                Find::Next => PdfMessage::NextMatch,
                Find::Previous => PdfMessage::PreviousMatch,
            })
        })
    }

    fn search_bar<'a>(
        &'a self,
        query: &'a str,
        found: String,
        find: impl Fn(Find) -> Message + Copy + 'a,
    ) -> Element<'a, Message> {
        let input = text_input(lasting(fl!("pdf-search")), query)
            .id(self.search.clone())
            .on_input(move |query| find(Find::Typed(query)))
            .on_submit(find(Find::Next));
        let count =
            container(ui::styled(found, Type::LabelMedium).style(style::on_surface_variant))
                .padding([0, 8]);
        let field = component::search_bar(input, vec![count.into()], Fill);
        row![
            Field::new(field).enter(Enter::Search),
            tool(Icon::ExpandLess, find(Find::Previous)),
            tool(Icon::ExpandMore, find(Find::Next)),
            tool(Icon::Close, Message::Search(false)),
        ]
        .align_y(Center)
        .into()
    }
}

enum Find {
    Typed(String),
    Next,
    Previous,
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

fn tool<'a>(glyph: Icon, message: Message) -> Element<'a, Message> {
    tool_if(glyph, true, message)
}

fn tool_if<'a>(glyph: Icon, works: bool, message: Message) -> Element<'a, Message> {
    prev::ui::button::icon_button(glyph)
        .width(44.0)
        .height(44.0)
        .on_press_maybe(works.then_some(message))
        .into()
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

fn gestured(viewer: &mut PdfViewer, gesture: Gesture) -> Task<PdfMessage> {
    let in_document =
        |viewer: &PdfViewer, at: iced::Point| (viewer.view.x + at.x, viewer.view.y + at.y);
    match gesture {
        Gesture::Scroll(by) => viewer.update(PdfMessage::ScrollBy { dx: by.x, dy: by.y }),
        Gesture::Pinch { factor, around, .. } => viewer.update(PdfMessage::Zoom(Zoom::By {
            factor,
            anchor: (around.x, around.y),
        })),
        Gesture::DoubleTap(at) => {
            let zoom = match viewer.fit {
                Fit::Zoom(_) => Zoom::FitWidth,
                _ => Zoom::By {
                    factor: CLOSER,
                    anchor: (at.x, at.y),
                },
            };
            viewer.update(PdfMessage::Zoom(zoom))
        }
        Gesture::Tap(at) => {
            let (x, y) = in_document(viewer, at);
            viewer.selection = None;
            if viewer.link_at(x, y).is_none() {
                return Task::none();
            }
            let pressed = viewer.update(PdfMessage::Press { x, y, clicks: 1 });
            Task::batch([pressed, viewer.update(PdfMessage::Release { x, y })])
        }
        Gesture::HoldStart(at) => {
            let (x, y) = in_document(viewer, at);
            if let Some(place) = viewer
                .layout
                .hit(x, y)
                .filter(|_| viewer.is_over_text(x, y))
            {
                viewer.selection = Some(TextSelection {
                    anchor: place,
                    focus: place,
                    granularity: Granularity::Word,
                });
            }
            Task::none()
        }
        Gesture::HoldMove(at) => {
            let (x, y) = in_document(viewer, at);
            if let (Some(selection), Some(place)) =
                (&mut viewer.selection, viewer.layout.hit_nearest(x, y))
            {
                selection.focus = place;
            }
            Task::none()
        }
        Gesture::Pinched => Task::none(),
    }
}
