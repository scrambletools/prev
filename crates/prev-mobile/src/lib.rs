//! A trial of prev on iPhone, iPad and Android: prev's own viewers under a small touch interface.

#[cfg(target_os = "android")]
mod android;
#[cfg(target_os = "android")]
use android as platform;
mod fingertip;
mod gestures;
#[cfg(target_os = "ios")]
mod ios;
#[cfg(target_os = "ios")]
use ios as platform;
#[cfg(not(any(target_os = "ios", target_os = "android")))]
mod platform;

use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use iced::futures::channel::mpsc::{self, UnboundedReceiver};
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

use fingertip::Fingertip;
use gestures::{Gesture, Gestures, Through};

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
const FIXED_WIDTH: [&str; 4] = ["Menlo", "Courier New", "Courier", "Droid Sans Mono"];

static OPENED: Mutex<Option<UnboundedReceiver<Message>>> = Mutex::new(None);

#[derive(Debug, Clone)]
enum Message {
    Window(window::Id, window::Event),
    Scale(f32),
    Insets(Padding),
    Dark(bool),
    Pick,
    PickPhoto,
    Sample,
    Open(PathBuf),
    Opened(u32, Result<Opened, Error>),
    Password(String),
    Unlock,
    Unlocked(u32, Result<Option<DocumentInfo>, Error>),
    Viewer(PdfMessage),
    Image(u32, image_window::Message),
    Text(u32, markdown::Message),
    Gesture(Gesture),
    Zoom(Step),
    Copy,
    Colors,
    Search(bool),
    Back,
    #[cfg(target_os = "android")]
    Reopen,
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
        /// What a pinch has yet to change the text's size by.
        pinched: f32,
    },
}

struct Mobile {
    shown: Shown,
    name: String,
    /// Tells the answers about this document from those about an earlier one.
    turn: u32,
    window: Option<window::Id>,
    width: f32,
    scale: f32,
    insets: Padding,
    dark: bool,
    colors: PageColors,
    searching: bool,
    /// Until the fingers leave, what is shown is where they put it, not where it was last drawn.
    pinching: bool,
    /// Where to go back to once the window is made again.
    place: Option<AbsoluteOffset<Option<f32>>>,
    pages: Id,
    search: Id,
}

pub fn run() -> iced::Result {
    let (sender, receiver) = mpsc::unbounded();
    *OPENED.lock().expect("no other thread yet") = Some(receiver);
    if let Some(path) = std::env::args_os().nth(1) {
        let _ = sender.unbounded_send(Message::Open(PathBuf::from(path)));
    }
    #[cfg(target_os = "android")]
    platform::on_return({
        let sender = sender.clone();
        move || {
            let _ = sender.unbounded_send(Message::Reopen);
        }
    });
    platform::start(move |path| {
        let _ = sender.unbounded_send(Message::Open(path));
    });
    read_system_fonts();
    iced::application(Mobile::new, Mobile::update, Mobile::view)
        .settings(iced::Settings {
            fonts: ui::font::files()
                .chain([prev::icons::FONT_FILE].map(Into::into))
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

/// Fonts for code and for the scripts prev's own font lacks, where the text library doesn't know the system's places.
fn read_system_fonts() {
    let folders = platform::font_folders();
    if folders.is_empty() {
        return;
    }
    let Ok(mut fonts) = iced::advanced::graphics::text::font_system().write() else {
        return;
    };
    let fonts = fonts.raw().db_mut();
    for folder in folders {
        fonts.load_fonts_dir(folder);
    }
    let there = |name: &str| {
        fonts
            .faces()
            .any(|face| face.families.iter().any(|(family, _)| family == name))
    };
    // Without a fixed width font, text in one would not show at all.
    let fixed = FIXED_WIDTH.into_iter().find(|name| there(name));
    let own = match ui::font::TEXT.family {
        iced::font::Family::Name(name) => name,
        _ => return,
    };
    fonts.set_monospace_family(fixed.unwrap_or(own));
}

fn opened() -> impl iced::futures::Stream<Item = Message> {
    let receiver = OPENED.lock().ok().and_then(|mut opened| opened.take());
    iced::futures::StreamExt::flatten(iced::futures::stream::iter(receiver))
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
            window: None,
            width: 390.0,
            scale: 1.0,
            insets: Padding::ZERO,
            dark: false,
            colors: PageColors::Original,
            searching: false,
            pinching: false,
            place: None,
            pages: Id::unique(),
            search: Id::unique(),
        };
        let dark = iced::system::theme().map(|mode| Message::Dark(mode == iced::theme::Mode::Dark));
        (mobile, dark)
    }

    fn theme(&self) -> Theme {
        scheme::theme("prev".into(), scheme::DEFAULT_SEED, self.dark)
    }

    fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([
            window::events().map(|(id, event)| Message::Window(id, event)),
            iced::system::theme_changes()
                .map(|mode| Message::Dark(mode == iced::theme::Mode::Dark)),
            Subscription::run(opened),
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
        match message {
            Message::Window(id, event) => {
                self.window = Some(id);
                match event {
                    window::Event::Opened { size, .. } | window::Event::Resized(size) => {
                        self.width = size.width;
                        // The safe area is known once the system has laid the window out.
                        Task::batch([
                            window::scale_factor(id).map(Message::Scale),
                            window::run(id, |_| platform::insets()).map(Message::Insets),
                        ])
                    }
                    window::Event::Rescaled(scale) => self.scaled(scale),
                    _ => Task::none(),
                }
            }
            Message::Scale(scale) => self.scaled(scale),
            Message::Insets(insets) => {
                self.insets = insets;
                Task::none()
            }
            Message::Dark(dark) => {
                self.dark = dark;
                Task::none()
            }
            Message::Pick => {
                platform::pick();
                Task::none()
            }
            Message::PickPhoto => {
                platform::pick_photo();
                Task::none()
            }
            Message::Sample => match sample() {
                Ok(path) => self.open(path),
                Err(error) => {
                    self.shown = Shown::Start(Some(error.to_string()));
                    Task::none()
                }
            },
            Message::Open(path) => self.open(path),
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
            Message::Viewer(message) => {
                let back = match message {
                    PdfMessage::ViewChanged(_) => self.place.take(),
                    _ => None,
                };
                let task = self.view_pages(|viewer| viewer.update(message));
                match back {
                    Some(place) => task.chain(operation::scroll_to(self.pages.clone(), place)),
                    None => task,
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
                    follow(&address);
                }
                Task::none()
            }
            Message::Text(turn, message) => {
                self.view_text(|window| window.update(message), Some(turn))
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
                if let Some(text) = viewer.selected_text() {
                    platform::copy(&text);
                }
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
            #[cfg(target_os = "android")]
            Message::Reopen => self.reopen(),
            Message::Back if self.searching => self.update(Message::Search(false)),
            Message::Back if matches!(self.shown, Shown::Start(_)) => {
                platform::leave();
                Task::none()
            }
            Message::Back | Message::Close => {
                self.turn += 1;
                self.searching = false;
                self.shown = Shown::Start(None);
                Task::none()
            }
        }
    }

    /// Makes the window again, where Android has taken what it drew in.
    #[cfg(target_os = "android")]
    fn reopen(&mut self) -> Task<Message> {
        let Some(id) = self.window else {
            return Task::none();
        };
        if let Shown::Document(viewer) = &self.shown {
            self.place.get_or_insert(AbsoluteOffset {
                x: Some(viewer.view.x),
                y: Some(viewer.view.y),
            });
        }
        let (_, open) = window::open(window::Settings::default());
        window::close(id).chain(open.discard())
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

    fn open(&mut self, path: PathBuf) -> Task<Message> {
        self.turn += 1;
        self.searching = false;
        self.pinching = false;
        self.place = None;
        self.name = path
            .file_stem()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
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
                Request::OpenUri(uri) => platform::open_url(&uri),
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
            Shown::Text { window, .. } => self.text(window),
        };
        container(content).style(style::surface).into()
    }

    fn start<'a>(&'a self, error: Option<&'a str>) -> Element<'a, Message> {
        let mut content = column![
            icon::icon(Icon::Draft, 56).style(style::primary_text),
            ui::styled("prev", Type::HeadlineMedium),
            ui::styled(
                format!(
                    "A trial for {DEVICES}. It opens PDFs, images, Markdown and text files, and changes nothing in them."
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
                ui::button(Kind::Filled, "Open a file")
                    .height(48.0)
                    .on_press(Message::Pick),
            )
            .push(
                ui::button(Kind::Tonal, "Open a photo")
                    .height(48.0)
                    .on_press(Message::PickPhoto),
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

    fn text<'a>(&'a self, window: &'a MarkdownWindow) -> Element<'a, Message> {
        let turn = self.turn;
        let room = Padding {
            top: 20.0,
            right: 20.0 + self.insets.right,
            bottom: 20.0 + self.insets.bottom,
            left: 20.0 + self.insets.left,
        };
        // Made before the bar, as it counts the matches.
        let page = window
            .reading_view(&self.theme(), room)
            .map(move |message| Message::Text(turn, message));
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
            self.bar(None, false, [tool(Icon::Search, Message::Search(true))])
        };
        self.under_bar(
            bar,
            Gestures::new(page, Message::Gesture).through(Through::Everything),
        )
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
        bar.extend(tools)
            .push(tool(Icon::FolderOpen, Message::Pick))
            .into()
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
        row![
            component::search_bar(input, vec![count.into()], Fill),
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

/// Opens a web page or writes a mail; a file beside the document is not there to open.
fn follow(address: &str) {
    if let Some(web) = markdown::web_address(address) {
        platform::open_url(&web);
    } else if address.contains("://") || address.starts_with("mailto:") {
        platform::open_url(address);
    }
}

fn moved(window: &mut ImageWindow, gesture: Gesture) -> Task<image_window::Message> {
    match gesture {
        Gesture::Scroll(by) => window.scroll_by(by.x, by.y),
        Gesture::Pinch { factor, around } => window.zoom_by(factor, (around.x, around.y)),
        Gesture::DoubleTap(at) if window.is_fitted() => window.zoom_by(CLOSER, (at.x, at.y)),
        Gesture::DoubleTap(_) => window.fit_whole(),
        _ => Task::none(),
    }
}

fn tool<'a>(glyph: Icon, message: Message) -> Element<'a, Message> {
    prev::ui::button::icon_button(glyph)
        .width(44.0)
        .height(44.0)
        .on_press(message)
        .into()
}

fn gestured(viewer: &mut PdfViewer, gesture: Gesture) -> Task<PdfMessage> {
    let in_document =
        |viewer: &PdfViewer, at: iced::Point| (viewer.view.x + at.x, viewer.view.y + at.y);
    match gesture {
        Gesture::Scroll(by) => viewer.update(PdfMessage::ScrollBy { dx: by.x, dy: by.y }),
        Gesture::Pinch { factor, around } => viewer.update(PdfMessage::Zoom(Zoom::By {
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
