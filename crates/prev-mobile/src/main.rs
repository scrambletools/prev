//! A trial of prev on iPhone and iPad: prev's own PDF viewer under a small touch interface.

mod fingertip;
mod gestures;
#[cfg(target_os = "ios")]
mod ios;
#[cfg(target_os = "ios")]
use ios as platform;
#[cfg(not(target_os = "ios"))]
mod platform;

use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use iced::futures::channel::mpsc::{self, UnboundedReceiver};
use iced::widget::scrollable::{AbsoluteOffset, Direction};
use iced::widget::{Id, column, container, operation, row, scrollable, space, stack, text_input};
use iced::{Center, Element, Fill, Padding, Subscription, Task, Theme, window};
use prev::fl;
use prev::i18n::{Describe, lasting};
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
use gestures::{Gesture, Gestures};

const SAMPLE: &[u8] = include_bytes!("../../../packaging/app-store/documents/Annual report.pdf");
const BAR: f32 = 56.0;
const NARROW: f32 = 600.0;
const CLOSER: f32 = 2.5;

static OPENED: Mutex<Option<UnboundedReceiver<PathBuf>>> = Mutex::new(None);

#[derive(Debug, Clone)]
enum Message {
    Window(window::Id, window::Event),
    Scale(f32),
    Insets(Padding),
    Dark(bool),
    Pick,
    Sample,
    Open(PathBuf),
    Opened(u32, Result<Opened, Error>),
    Password(String),
    Unlock,
    Unlocked(u32, Result<Option<DocumentInfo>, Error>),
    Viewer(PdfMessage),
    Gesture(Gesture),
    Copy,
    Colors,
    Search(bool),
    Close,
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
    pages: Id,
    search: Id,
}

fn main() -> iced::Result {
    let (sender, receiver) = mpsc::unbounded();
    *OPENED.lock().expect("no other thread yet") = Some(receiver);
    if let Some(path) = std::env::args_os().nth(1) {
        let _ = sender.unbounded_send(PathBuf::from(path));
    }
    platform::start(move |path| {
        let _ = sender.unbounded_send(path);
    });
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

fn opened() -> impl iced::futures::Stream<Item = PathBuf> {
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
            Subscription::run(opened).map(Message::Open),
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
            Message::Viewer(message) => self.view_pages(|viewer| viewer.update(message)),
            Message::Gesture(gesture) => self.view_pages(|viewer| gestured(viewer, gesture)),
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
                } else {
                    self.view_pages(|viewer| {
                        viewer.update(PdfMessage::SearchChanged(String::new()))
                    })
                }
            }
            Message::Close => {
                self.turn += 1;
                self.searching = false;
                self.shown = Shown::Start(None);
                Task::none()
            }
        }
    }

    fn scaled(&mut self, scale: f32) -> Task<Message> {
        self.scale = scale;
        self.view_pages(|viewer| viewer.update(PdfMessage::DeviceScale(scale)))
    }

    fn open(&mut self, path: PathBuf) -> Task<Message> {
        self.turn += 1;
        self.searching = false;
        self.name = path
            .file_stem()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let engine: Arc<dyn Engine> = Arc::new(PdfiumEngine);
        let (handle, opened) = DocumentHandle::open(engine, path);
        self.shown = Shown::Opening(handle);
        let turn = self.turn;
        Task::perform(opened, move |result| Message::Opened(turn, flatten(result)))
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
        };
        container(content).style(style::surface).into()
    }

    fn start<'a>(&'a self, error: Option<&'a str>) -> Element<'a, Message> {
        let mut content = column![
            icon::icon(Icon::PictureAsPdf, 56).style(style::primary_text),
            ui::styled("prev", Type::HeadlineMedium),
            ui::styled(
                "A trial for iPhone and iPad. It opens and reads PDFs, and changes nothing in them.",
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
                ui::button(Kind::Filled, "Open a PDF")
                    .height(48.0)
                    .on_press(Message::Pick),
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
            self.search_bar(viewer)
        } else {
            self.bar(viewer)
        };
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
        let pages = Gestures::new(pages, Message::Gesture);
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
        column![Fingertip::new(bar), stack![pages, copy]].into()
    }

    fn bar<'a>(&'a self, viewer: &'a PdfViewer) -> Element<'a, Message> {
        let page = format!(
            "{} {}",
            viewer.page_label(viewer.current),
            fl!("pdf-page-of", count = viewer.page_count())
        );
        let title = container(
            ui::styled(self.name.as_str(), Type::TitleMedium)
                .wrapping(iced::widget::text::Wrapping::None),
        )
        .width(Fill)
        .clip(true);
        let mut bar = row![tool(Icon::ArrowBack, Message::Close), title]
            .spacing(4)
            .align_y(Center);
        bar = bar.push(ui::styled(page, Type::LabelLarge).style(style::on_surface_variant));
        if self.width >= NARROW {
            bar = bar
                .push(tool(
                    Icon::ZoomOut,
                    Message::Viewer(PdfMessage::Zoom(Zoom::Out)),
                ))
                .push(tool(
                    Icon::ZoomIn,
                    Message::Viewer(PdfMessage::Zoom(Zoom::In)),
                ))
                .push(tool(
                    Icon::FitPage,
                    Message::Viewer(PdfMessage::Zoom(Zoom::FitPage)),
                ));
        }
        bar.push(tool(Icon::DarkMode, Message::Colors))
            .push(tool(Icon::Search, Message::Search(true)))
            .push(tool(Icon::FolderOpen, Message::Pick))
            .into()
    }

    fn search_bar<'a>(&'a self, viewer: &'a PdfViewer) -> Element<'a, Message> {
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
        let input = text_input(lasting(fl!("pdf-search")), &search.query)
            .id(self.search.clone())
            .on_input(|query| Message::Viewer(PdfMessage::SearchChanged(query)))
            .on_submit(Message::Viewer(PdfMessage::NextMatch));
        let count =
            container(ui::styled(found, Type::LabelMedium).style(style::on_surface_variant))
                .padding([0, 8]);
        row![
            component::search_bar(input, vec![count.into()], Fill),
            tool(Icon::ExpandLess, Message::Viewer(PdfMessage::PreviousMatch)),
            tool(Icon::ExpandMore, Message::Viewer(PdfMessage::NextMatch)),
            tool(Icon::Close, Message::Search(false)),
        ]
        .align_y(Center)
        .into()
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
    }
}
