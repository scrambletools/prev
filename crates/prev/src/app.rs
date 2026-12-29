//! The iced application: one window per document, plus start and settings
//! windows.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use iced::keyboard::{self, Key, Modifiers};
use iced::widget::{container, space, stack, text, toggler};
use iced::window::{self, settings::PlatformSpecific};
use iced::{Center, Color, Element, Event, Fill, Size, Subscription, Task, Theme, event};
use prev::default_app;
use prev::dnd::DragEvent;
use prev::filetype::{self, FileKind};
use prev::image::window::{self as image_window, ImageWindow, Source};
use prev::markdown::{self, MarkdownWindow};
#[cfg(target_os = "macos")]
use prev::menu_macos::Chosen;
use prev::pdf::window::{self as pdf_window, Effect, PdfWindow};
use prev::recents::{self, Recent};
use prev::shortcuts::{self, Action};
use prev::ui::button::{self, Kind};
use prev::ui::component::Backdrop;
use prev::ui::dir::row;
use prev::ui::{Icon, Type, component, icon, style};
use prev::{column, row};
use prev::{dialog, omarchy, portal, ui};
use prev_store::settings::{self, Appearance, SYSTEM_LANGUAGE, Settings};
use raw_window_handle::RawWindowHandle;

use crate::External;

mod agents;
pub(crate) mod assistant;
mod keep;
mod recognition;
mod settings_view;
mod split;
mod tab_strip;
mod tabs;
mod tools;

pub(crate) use tabs::TabId;
use tabs::{Spot, Tab, Window};

/// The app id desktops match windows and launchers by: prev.run
/// reversed. Inside the Flatpak it is the Flatpak's own, which takes three
/// parts and names the desktop entry the Flatpak exports.
#[cfg(target_os = "linux")]
fn app_id() -> String {
    match std::env::var("FLATPAK_ID") {
        Ok(id) if !id.is_empty() => id,
        _ if prev_store::paths::PRODUCTION => "run.prev".to_owned(),
        _ => "run.prev.Devel".to_owned(),
    }
}

/// The line over each side in Split View.
const SIDE_LINE: f32 = 2.0;
/// How long a notice shows before it goes away by itself.
const NOTICE_TIME: std::time::Duration = std::time::Duration::from_secs(10);
/// How many recent files the start window lists.
const RECENT_SHOWN: usize = 12;
const RECENT_ROW_HEIGHT: f32 = 52.0;

pub struct Prev {
    /// The tab that started the drag under way, told how it ends.
    drag_origin: Option<TabId>,
    /// Whether Ctrl (Control on macOS) is held, which puts drops in the
    /// window's sidebar: among a document's pages, or with an image
    /// window's images.
    control: bool,
    /// The modifier keys held, for a tab that comes to the front.
    modifiers: Modifiers,
    windows: BTreeMap<window::Id, Window>,
    /// What the windows show: each window has one tab or more.
    tabs: BTreeMap<TabId, Tab>,
    recent: Vec<Recent>,
    settings: Settings,
    settings_path: Option<PathBuf>,
    settings_error: Option<String>,
    /// The assistant's models, as the file the apps share has them.
    assistant_models: Vec<assistant::AssistantModel>,
    models_path: Option<PathBuf>,
    omarchy_dir: Option<PathBuf>,
    omarchy: Option<omarchy::Palette>,
    /// The desktop's, Windows' or macOS's accent color, when it has one.
    system_accent: Option<Color>,
    system_mode: iced::theme::Mode,
    theme: Theme,
    /// Documents still being written after their windows closed.
    pending_saves: usize,
    /// Whether the system allows animations (its reduced motion setting).
    system_animations: bool,
    /// Whether the keyboard layout in use types right to left, if the
    /// system says.
    keyboard_rtl: Option<bool>,
    /// The window that last had the focus, which menu bar items act on.
    focused: Option<window::Id>,
    /// Agents waiting to be allowed to control prev, and the ones turned
    /// away.
    agents: agents::Agents,
    /// The Settings tab shown, kept for the next time Settings opens.
    settings_tab: settings_view::SettingsTab,
    /// The fixed width fonts installed, listed as Settings opens.
    editor_fonts: Vec<String>,
    /// The fonts installed that draw text, listed as Settings opens.
    document_fonts: Vec<String>,
    /// Settings' Updates row and the check, download or install it runs.
    updater: ui::update::Updater,
    /// Whether Update and Restart waits for markup, as last told to the updater.
    updates_held: bool,
    /// The model being added in Settings' Assistant tab.
    model_form: assistant::ModelForm,
    /// The notices each tab showed after the last update, so new ones
    /// get their timer.
    notices_seen: BTreeMap<TabId, Vec<String>>,
    /// The languages for text recognition being downloaded.
    downloads: recognition::Downloads,
    /// Storage paths as typed in the settings dialog, before applying.
    storage_drafts: [String; 3],
    /// Why a typed or chosen path was refused, per storage row.
    storage_errors: [Option<String>; 3],
    /// How the last attempt to make prev the system's default app went.
    /// Not a setting: only the system's own setting changes.
    default_app: Option<Result<default_app::Outcome, default_app::Failure>>,
    /// How many of the file types prev opens now, as last read.
    default_app_status: Option<default_app::Status>,
}

/// The files and folders prev keeps, whose places the settings choose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Storage {
    Signatures,
    Versions,
    Bookmarks,
}

impl Storage {
    const ALL: [Storage; 3] = [Storage::Signatures, Storage::Versions, Storage::Bookmarks];

    fn index(self) -> usize {
        self as usize
    }

    fn label(self) -> String {
        match self {
            Storage::Signatures => prev::fl!("settings-storage-signatures"),
            Storage::Versions => prev::fl!("settings-storage-versions"),
            Storage::Bookmarks => prev::fl!("settings-storage-bookmarks"),
        }
    }

    /// The title of the dialog that chooses where to keep it.
    fn choose_title(self) -> String {
        match self {
            Storage::Signatures => prev::fl!("dialog-choose-signatures"),
            Storage::Versions => prev::fl!("dialog-choose-versions"),
            Storage::Bookmarks => prev::fl!("dialog-choose-bookmarks"),
        }
    }

    fn path(self, settings: &Settings) -> &std::path::Path {
        match self {
            Storage::Signatures => &settings.signatures,
            Storage::Versions => &settings.versions,
            Storage::Bookmarks => &settings.bookmarks,
        }
    }
}

/// Whether prev can keep `storage` at `path`: a full path to an existing
/// folder it can write in (for bookmarks, a file in one).
fn check_storage(storage: Storage, path: &std::path::Path) -> Result<(), String> {
    let shown = shown_path(path);
    if !path.is_absolute() {
        return Err(prev::fl!("settings-full-path"));
    }
    let folder = match storage {
        Storage::Bookmarks => {
            if path.is_dir() {
                return Err(prev::fl!("settings-path-is-folder", path = shown));
            }
            path.parent().unwrap_or(path)
        }
        _ => path,
    };
    if !folder.exists() {
        return Err(prev::fl!(
            "settings-folder-missing",
            path = shown_path(folder)
        ));
    }
    if !folder.is_dir() {
        return Err(prev::fl!(
            "settings-path-is-file",
            path = shown_path(folder)
        ));
    }
    // Writing a file is the only sure test of permission.
    let probe = folder.join(format!(".prev-write-test-{}", std::process::id()));
    match std::fs::write(&probe, b"") {
        Ok(()) => {
            let _ = std::fs::remove_file(&probe);
            Ok(())
        }
        Err(error) => Err(prev::fl!(
            "settings-cannot-write",
            path = shown_path(folder),
            error = error.to_string()
        )),
    }
}

/// The app icon for window systems that take it from the window (X11);
/// Wayland compositors use the desktop entry's.
fn window_icon() -> Option<window::Icon> {
    let png = include_bytes!("../../../data/icons/hicolor/64x64/apps/run.prev.png");
    let image = image::load_from_memory(png).ok()?.into_rgba8();
    let (width, height) = image.dimensions();
    window::icon::from_rgba(image.into_raw(), width, height).ok()
}

/// A path as the settings dialog shows it, with `~` for the home folder.
fn shown_path(path: &std::path::Path) -> String {
    prev_store::paths::abbreviate_home(path)
        .to_string_lossy()
        .into_owned()
}

enum Content {
    Start,
    Document(Document),
}

struct Document {
    path: PathBuf,
    kind: Result<Option<FileKind>, String>,
    pdf: Option<Box<PdfWindow>>,
    images: Option<Box<ImageWindow>>,
    markdown: Option<Box<MarkdownWindow>>,
}

#[derive(Debug, Clone)]
pub enum Message {
    External(External),
    WindowOpened(window::Id),
    SurfaceKnown(window::Id, Option<usize>),
    /// The user double-clicked prev's strip under a transparent title bar.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    TitleBarDoubleClicked(window::Id),
    WindowClosed(window::Id),
    /// The window manager or a button asked to close a window.
    CloseRequested(window::Id),
    /// The user pressed, moved or closed a tab.
    Tabs(window::Id, tab_strip::Gesture),
    /// The left side of a split window takes this share of it.
    SplitMoved(window::Id, f32),
    /// Open or close the menu at the end of a window's tabs.
    TabMenu(window::Id, bool),
    Resized(window::Id, Size),
    /// Whether a window is full screen, asked after it resizes: the window
    /// manager can change it with its own keys.
    ModeKnown(window::Id, window::Mode),
    /// The size of the monitor a new window opened on, if known. Only
    /// asked for off Linux.
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    MonitorSize(window::Id, Option<Size>),
    /// The pointer moved, reported while a drag may leave its window.
    PointerMoved(window::Id, iced::Point),
    /// A file dropped through the windowing system rather than prev's own
    /// drag and drop: on Windows and X11.
    FileDropped(window::Id, PathBuf),
    /// A notice has shown for NOTICE_TIME.
    NoticeExpired(TabId, String),
    /// A drop was read: where it landed, what it brought, and whether Ctrl
    /// sent it to the sidebar.
    DropDecoded(
        window::Id,
        f32,
        f32,
        prev::drag::Action,
        prev::drag::Dropped,
        bool,
    ),
    ScaleFactor(window::Id, f32),
    Frame(std::time::Instant),
    Pdf(TabId, pdf_window::Message),
    Image(TabId, image_window::Message),
    Markdown(TabId, markdown::Message),
    SystemTheme(iced::theme::Mode),
    Key(window::Id, Key, Modifiers),
    Shortcut(window::Id, Action),
    /// Escape was taken by a widget, such as a search field letting go.
    EscapeTaken(window::Id),
    Modifiers(window::Id, Modifiers),
    MouseReleased(window::Id),
    /// The pointer entered (`true`) or left a window.
    Pointer(window::Id, bool),
    CloseSettings(window::Id),
    CornerRadius(f32),
    OverlayTransparency(f32),
    AnimationsToggled(bool),
    SliderReleased,
    StorageDraft(Storage, String),
    StorageApply(Storage),
    MakeDefaultApp,
    DefaultAppDone(Result<default_app::Outcome, default_app::Failure>),
    DefaultAppStatus(Option<default_app::Status>),
    StorageChoose(Storage),
    StorageChosen(Storage, Result<Option<PathBuf>, String>),
    AutoHideToolbarToggled(bool),
    Perform(TabId, Action),
    DialogFinished(TabId, Result<Vec<PathBuf>, String>),
    AppearanceSelected(Appearance),
    /// A language tag, or `system`.
    LanguageSelected(String),
    /// The input language's tag, or `system`.
    InputLanguageSelected(String),
    /// The raw text font's family, or empty for the system's.
    EditorFontSelected(String),
    /// The Markdown font's family, or empty for prev's own.
    DocumentFontSelected(String),
    VimModeToggled(bool),
    /// The Updates row's buttons and the work they started.
    Update(ui::update::Event),
    /// The keyboard layout changed direction.
    KeyboardDirection(Option<bool>),
    SystemAccentToggled(bool),
    OutsideControlToggled(bool),
    SettingsTab(settings_view::SettingsTab),
    ModelSettings(assistant::ModelMessage),
    /// Open or close a window's assistant panel.
    ToggleAssistant(TabId),
    Assistant(TabId, assistant::PanelMessage),
    /// The assistant's models, saved again by prev or another app.
    Models(Result<Vec<assistant::AssistantModel>, String>),
    /// A task finished with nothing to do.
    Nothing,
    /// Forget the agents allowed to control prev, so they are asked about
    /// again.
    ForgetAgents,
    /// The user allowed the agent asking to control prev, or not.
    AgentAnswered(bool),
    /// A new prompt's buttons now take clicks.
    AgentPromptReady,
    /// The user allowed the tool call waiting on a window, or not.
    RunAnswered(TabId, bool),
    /// Settings: ask before a tool of this kind runs, or not.
    AskBeforeToggled(tools::Kind, bool),
    /// A tool that waited on something answers.
    ToolAnswer(tools::Answer, Result<tools::Output, prev::control::Error>),
    /// point_at found the text to outline on a page, or not.
    ToolPoint(
        TabId,
        tools::Answer,
        usize,
        f32,
        Result<prev_pdf::geometry::Rect, prev::control::Error>,
    ),
    /// A tool waiting for an image's markup to open looks again.
    ToolDeferred(tools::Answer, &'static str, serde_json::Value, u32),
    /// apply_redactions counted the marks to apply, or found none.
    ToolRedact(TabId, tools::Answer, Result<usize, prev::control::Error>),
    /// replace_image saved the new image, or could not.
    ToolReplaced(
        TabId,
        tools::Answer,
        Result<(u32, u32), prev::control::Error>,
    ),
    /// A markup tool found the edits to make in a window, then answers.
    ToolMarkup(
        TabId,
        tools::Route,
        tools::Answer,
        Vec<prev::pdf::viewer::editing::AgentEdit>,
        tools::Output,
    ),
    /// A color picked for the scheme, as "#RRGGBB".
    AccentPicked(String),
    DismissNotice(TabId),
    AnimationsEnabled(Option<bool>),
    SystemAccent(Option<(u8, u8, u8)>),
    FinalSaveDone,
    /// Window `id` got the keyboard focus.
    WindowFocused(window::Id),
    WindowUnfocused(window::Id),
    /// The recent files, for the start window.
    RecentFiles(Vec<Recent>),
    OpenRecent(TabId, PathBuf),
    ClearRecent,
    /// The files for the menu bar and the Dock.
    #[cfg(target_os = "macos")]
    MenuRecentFiles(Vec<Recent>),
    RememberFilesToggled(bool),
    OpenInTabsToggled(bool),
    /// Settings: text recognition and its languages.
    Recognition(recognition::RecognitionMessage),
    /// Files chosen in an Open dialog shown with no window open.
    #[cfg(target_os = "macos")]
    OpenChosen(Result<Vec<PathBuf>, String>),
}

impl Prev {
    pub fn boot(paths: Vec<PathBuf>, omarchy_dir: Option<PathBuf>) -> (Self, Task<Message>) {
        let settings_path = settings::default_path();
        let legacy = settings::legacy_path();
        let loaded = settings_path
            .as_deref()
            .map(|path| Settings::load_or_create(path, legacy.as_deref()));
        let (settings, settings_error) = match loaded {
            Some(Ok(settings)) => (settings, None),
            Some(Err(error)) => (
                Settings::default(),
                Some(prev::i18n::Describe::describe(&error)),
            ),
            None => (Settings::default(), None),
        };
        // Shortcuts the settings change, before the menu bar shows them.
        let key_problems = shortcuts::configure(&settings.keys);
        for problem in &key_problems {
            eprintln!("prev: {problem}");
        }
        let settings_error =
            settings_error.or_else(|| (!key_problems.is_empty()).then(|| key_problems.join("\n")));
        prev_store::sandbox::regain_folders();
        // Signatures, versions and bookmarks live where the settings say.
        prev_store::paths::set_locations(settings.locations());
        recents::set_remembering(settings.remember_files);
        prev::i18n::set_language(settings.chosen_language());
        let mut prev = Self {
            drag_origin: None,
            control: false,
            modifiers: Modifiers::default(),
            windows: BTreeMap::new(),
            tabs: BTreeMap::new(),
            recent: Vec::new(),
            settings,
            settings_path,
            settings_error,
            assistant_models: Vec::new(),
            models_path: ui::assistant::file(prev_store::paths::PRODUCTION),
            omarchy_dir,
            system_accent: None,
            omarchy: None,
            system_mode: iced::theme::Mode::None,
            theme: Theme::Light,
            pending_saves: 0,
            storage_drafts: Default::default(),
            storage_errors: Default::default(),
            default_app: None,
            default_app_status: None,
            system_animations: true,
            keyboard_rtl: None,
            focused: None,
            agents: agents::Agents::default(),
            settings_tab: settings_view::SettingsTab::default(),
            editor_fonts: Vec::new(),
            document_fonts: Vec::new(),
            updater: prev::update::updater(),
            updates_held: false,
            model_form: assistant::ModelForm::default(),
            notices_seen: BTreeMap::new(),
            downloads: recognition::Downloads::default(),
        };
        let models = prev.load_models();
        ui::component::set_floating_bars(prev.settings.auto_hide_toolbar);
        prev::pdf::colors::choose(prev.settings.page_colors);
        ui::shape::set_surface(prev.settings.corner_radius);
        ui::component::set_floating_transparency(prev.settings.overlay_transparency);
        prev.apply_motion();
        prev.apply_input_direction();
        #[cfg(target_os = "macos")]
        prev::menu_macos::install();
        prev.reload_omarchy();
        let recognition = prev.start_recognition();
        let task = prev.open_paths(paths);
        #[cfg(target_os = "macos")]
        let task = Task::batch([task, load_menu_recent()]);
        let system = iced::system::theme().map(Message::SystemTheme);
        // The portal's own answer, in case it came after iced stopped
        // waiting for it.
        #[cfg(target_os = "linux")]
        let system = Task::batch([
            system,
            Task::perform(portal::color_scheme(), |mode| {
                mode.map_or(Message::Nothing, Message::SystemTheme)
            }),
        ]);
        let motion = Task::perform(portal::animations_enabled(), Message::AnimationsEnabled);
        let defaults = Task::perform(default_app::move_old_defaults(), |()| Message::Nothing);
        (
            prev,
            Task::batch([
                task,
                system,
                motion,
                read_system_accent(),
                models,
                defaults,
                recognition,
            ]),
        )
    }

    fn reload_omarchy(&mut self) {
        self.omarchy = self.omarchy_dir.as_deref().and_then(omarchy::load);
        self.refresh_theme();
    }

    /// Rebuilds the M3 scheme after a setting, the system mode or the
    /// Omarchy theme changed.
    fn refresh_theme(&mut self) {
        let (seed, dark) = theme_choice(
            &self.settings,
            self.omarchy.as_ref(),
            self.system_accent,
            self.system_mode == iced::theme::Mode::Dark,
        );
        let name = match (&self.omarchy, self.settings.system_accent) {
            (Some(palette), true) => format!("prev ({})", palette.name),
            _ => "prev".to_owned(),
        };
        self.theme = ui::scheme::theme(name, seed, dark);
    }

    /// Opens files that came from outside prev; an empty list opens a
    /// start window.
    fn open_paths(&mut self, paths: Vec<PathBuf>) -> Task<Message> {
        if paths.is_empty() {
            let mut own = Spot::own_window();
            return Task::batch([self.place(Content::Start, &mut own).1, load_recent()]);
        }
        let spot = self.spot(None);
        self.open_at(paths, spot)
    }

    /// Opens files chosen in `tab`, dropped on it or linked from it.
    fn open_from(&mut self, tab: TabId, paths: Vec<PathBuf>) -> Task<Message> {
        if paths.is_empty() {
            return Task::none();
        }
        let spot = self.spot(Some(tab));
        self.open_at(paths, spot)
    }

    fn open_at(&mut self, paths: Vec<PathBuf>, mut spot: Spot) -> Task<Message> {
        let start_windows: Vec<window::Id> = self
            .windows
            .keys()
            .copied()
            .filter(|id| self.is_start_window(*id))
            .collect();
        let mut tasks = Vec::new();
        let mut images = Vec::new();
        let mut forward = Vec::new();
        for path in paths {
            let path = prev_store::paths::canonical(&path);
            if let Some(id) = self.tab_showing(&path) {
                recents::opened(&path);
                // Of several in one window, the first is shown.
                if !forward.contains(&id) {
                    forward.push(id);
                    tasks.push(self.bring_forward(id));
                    tasks.push(self.with_images(id, |images| images.show(&path)));
                }
                continue;
            }
            let kind = filetype::detect_path(&path);
            // Images opened together are one entry.
            let another_image =
                !images.is_empty() && matches!(kind, Ok(Some(FileKind::Image(_) | FileKind::Svg)));
            if matches!(kind, Ok(Some(_))) && !another_image {
                recents::opened(&path);
            }
            match kind {
                Ok(Some(FileKind::Image(format))) => images.push((path, Source::Raster(format))),
                Ok(Some(FileKind::Svg)) => images.push((path, Source::Svg)),
                _ => tasks.push(self.open_document(path, &mut spot)),
            }
        }
        // Images opened together share one window, as in Preview.
        if !images.is_empty() {
            tasks.push(self.open_images(images, &mut spot));
        }
        // One may have shown its file in place.
        tasks.extend(
            start_windows
                .into_iter()
                .filter(|id| self.is_start_window(*id))
                .map(window::close),
        );
        Task::batch(tasks)
    }

    fn open_images(&mut self, files: Vec<(PathBuf, Source)>, spot: &mut Spot) -> Task<Message> {
        let path = files[0].0.clone();
        let (images, loading) = ImageWindow::open(files);
        let content = Content::Document(Document {
            path,
            kind: Ok(None),
            pdf: None,
            images: Some(Box::new(images)),
            markdown: None,
        });
        let (id, placed) = self.place(content, spot);
        Task::batch([
            placed,
            loading.map(move |message| Message::Image(id, message)),
        ])
    }

    fn markdown_mut(&mut self, id: TabId) -> Option<&mut MarkdownWindow> {
        match &mut self.tabs.get_mut(&id)?.content {
            Content::Document(document) => document.markdown.as_deref_mut(),
            _ => None,
        }
    }

    fn images_mut(&mut self, id: TabId) -> Option<&mut ImageWindow> {
        match &mut self.tabs.get_mut(&id)?.content {
            Content::Document(document) => document.images.as_deref_mut(),
            _ => None,
        }
    }

    fn with_images(
        &mut self,
        id: TabId,
        run: impl FnOnce(&mut ImageWindow) -> Task<image_window::Message>,
    ) -> Task<Message> {
        match self.images_mut(id) {
            Some(images) => {
                let asked = images.asks_to_close();
                let task = run(images).map(move |message| Message::Image(id, message));
                let answered = asked && !images.asks_to_close();
                let started = images.take_drag_started();
                let closing = images.take_closing();
                if started {
                    self.drag_origin = Some(id);
                }
                if closing {
                    Task::batch([task, self.drop_tab(id)])
                } else {
                    if answered {
                        self.keep_open(id);
                    }
                    task
                }
            }
            None => Task::none(),
        }
    }

    fn open_document(&mut self, path: PathBuf, spot: &mut Spot) -> Task<Message> {
        let kind = filetype::detect_path(&path).map_err(|error| error.to_string());
        let mut document = Document {
            path: path.clone(),
            kind,
            pdf: None,
            images: None,
            markdown: None,
        };
        let text = match document.kind {
            Ok(Some(FileKind::Pdf)) => {
                let (pdf, opening) = PdfWindow::open(path);
                document.pdf = Some(Box::new(pdf));
                let (id, placed) = self.place(Content::Document(document), spot);
                return Task::batch([
                    placed,
                    opening.map(move |message| Message::Pdf(id, message)),
                ]);
            }
            Ok(Some(FileKind::Markdown)) => markdown::Kind::Markdown,
            Ok(Some(FileKind::Text)) => markdown::Kind::Text,
            _ => return self.place(Content::Document(document), spot).1,
        };
        let (window, loading) = MarkdownWindow::open(path, text, self.editing());
        document.markdown = Some(Box::new(window));
        let (id, placed) = self.place(Content::Document(document), spot);
        Task::batch([
            placed,
            loading.map(move |message| Message::Markdown(id, message)),
        ])
    }

    fn pdf_mut(&mut self, id: TabId) -> Option<&mut PdfWindow> {
        match &mut self.tabs.get_mut(&id)?.content {
            Content::Document(document) => document.pdf.as_deref_mut(),
            _ => None,
        }
    }

    /// Runs a PDF window update and applies the window changes it asks for.
    fn with_pdf(
        &mut self,
        id: TabId,
        run: impl FnOnce(&mut PdfWindow) -> Task<pdf_window::Message>,
    ) -> Task<Message> {
        let Some(pdf) = self.pdf_mut(id) else {
            return Task::none();
        };
        let task = run(pdf).map(move |message| Message::Pdf(id, message));
        let started = pdf.take_drag_started();
        let effects = pdf.take_effects();
        if started {
            self.drag_origin = Some(id);
        }
        let effect_tasks: Vec<Task<Message>> = effects
            .into_iter()
            .map(|effect| match effect {
                Effect::EnterFullscreen => self.set_fullscreen(id, Some(true)),
                Effect::LeaveFullscreen => self.set_fullscreen(id, Some(false)),
                Effect::Quit => quit(),
                Effect::Open(paths) => self.open_from(id, paths),
                Effect::ToSidebar(_) => Task::none(),
            })
            .collect();
        Task::batch(std::iter::once(task).chain(effect_tasks))
    }

    /// The tab that shows the file at `path`.
    fn tab_showing(&self, path: &Path) -> Option<TabId> {
        self.tabs.iter().find_map(|(id, tab)| match &tab.content {
            Content::Document(document)
                if document.path == path
                    || document
                        .images
                        .as_ref()
                        .is_some_and(|images| images.paths().any(|shown| shown == path)) =>
            {
                Some(*id)
            }
            _ => None,
        })
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        let task = self.update_inner(message);
        let followed = self.follow();
        self.one_side_panel();
        self.hold_updates();
        #[cfg(target_os = "macos")]
        prev::menu_macos::name_close(self.focused_tab().is_some_and(|tab| self.has_company(tab)));
        Task::batch([task, followed, self.time_notices()])
    }

    /// Keeps Update and Restart from quitting prev while a window has markup that would be lost.
    fn hold_updates(&mut self) {
        let held = self.tabs.values().any(|tab| {
            matches!(&tab.content, Content::Document(Document { images: Some(images), .. })
                if images.unexported())
        });
        if held != self.updates_held {
            self.updates_held = held;
            self.updater
                .hold(held.then(|| prev::fl!("settings-update-held")));
        }
    }

    fn place_to_keep(&self, id: TabId) -> Option<(PathBuf, prev_store::recent::Place)> {
        match &self.tabs.get(&id)?.content {
            Content::Document(Document {
                path,
                pdf: Some(pdf),
                ..
            }) => Some((path.clone(), pdf.place_to_keep()?)),
            _ => None,
        }
    }

    /// Writes the text edits not saved yet and lets prev go.
    fn quit_now(&mut self) -> Task<Message> {
        for id in self.tabs.keys() {
            if let Some((path, place)) = self.place_to_keep(*id) {
                recents::left_at(&path, place);
            }
        }
        for tab in self.tabs.values_mut() {
            if let Content::Document(Document {
                markdown: Some(document),
                ..
            }) = &mut tab.content
            {
                document.flush_now();
            }
        }
        prev::drag::clean_up();
        quit()
    }

    /// A tab shows one panel on its right at a time: one of its own,
    /// such as the inspector, opened while the assistant was open, closes
    /// the assistant. Opening the assistant closes the window's own.
    fn one_side_panel(&mut self) {
        for tab in self.tabs.values_mut() {
            let Content::Document(document) = &mut tab.content else {
                continue;
            };
            let Some(panel) = tab.assistant.as_mut().filter(|panel| panel.open) else {
                continue;
            };
            let own = document
                .pdf
                .as_ref()
                .is_some_and(|pdf| pdf.has_side_panel())
                || document
                    .images
                    .as_ref()
                    .is_some_and(|images| images.has_side_panel())
                || document
                    .markdown
                    .as_ref()
                    .is_some_and(|markdown| markdown.has_side_panel());
            if own {
                panel.open = false;
                if let Some(pdf) = document.pdf.as_mut() {
                    pdf.set_assistant_shown(false);
                }
                if let Some(images) = document.images.as_mut() {
                    images.set_assistant_shown(false);
                }
                if let Some(markdown) = document.markdown.as_mut() {
                    markdown.set_assistant_shown(false);
                }
            }
        }
    }

    /// Every tab's notices, as they show now.
    fn notices(&self) -> BTreeMap<TabId, Vec<String>> {
        self.tabs
            .iter()
            .map(|(id, tab)| {
                let mut notices: Vec<String> = tab.notice.iter().cloned().collect();
                if let Content::Document(document) = &tab.content {
                    notices.extend(
                        document
                            .pdf
                            .as_ref()
                            .and_then(|pdf| pdf.notice())
                            .map(str::to_owned),
                    );
                    notices.extend(
                        document
                            .markdown
                            .as_ref()
                            .and_then(|markdown| markdown.notice())
                            .map(str::to_owned),
                    );
                    if let Some(images) = &document.images {
                        notices.extend(images.notices().into_iter().map(str::to_owned));
                    }
                }
                (*id, notices)
            })
            .collect()
    }

    /// Notices that have just appeared go away after NOTICE_TIME, unless
    /// they have been replaced or dismissed by then.
    fn time_notices(&mut self) -> Task<Message> {
        let now = self.notices();
        let mut timers = Vec::new();
        for (id, notices) in &now {
            let seen = self.notices_seen.get(id);
            for notice in notices {
                if seen.is_some_and(|seen| seen.contains(notice)) {
                    continue;
                }
                let (id, notice) = (*id, notice.clone());
                timers.push(Task::perform(
                    prev::image::editor::spawn(|| std::thread::sleep(NOTICE_TIME)),
                    move |_| Message::NoticeExpired(id, notice.clone()),
                ));
            }
        }
        self.notices_seen = now;
        Task::batch(timers)
    }

    /// Clears `notice` from tab `id`, wherever it still shows.
    fn expire_notice(&mut self, id: TabId, notice: &str) {
        let Some(tab) = self.tabs.get_mut(&id) else {
            return;
        };
        if tab.notice.as_deref() == Some(notice) {
            tab.notice = None;
        }
        if let Content::Document(document) = &mut tab.content {
            if let Some(pdf) = document.pdf.as_mut() {
                pdf.dismiss_notice(notice);
            }
            if let Some(markdown) = document.markdown.as_mut() {
                markdown.dismiss_notice(notice);
            }
            if let Some(images) = document.images.as_mut() {
                images.dismiss_notice(notice);
            }
        }
    }

    fn update_inner(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::NoticeExpired(id, notice) => {
                self.expire_notice(id, &notice);
                Task::none()
            }
            Message::External(External::OpenPaths(paths)) => self.open_paths(paths),
            Message::External(External::Control(call)) => self.control(call),
            Message::External(External::Assistant(id, heard)) => self.panel_heard(id, heard),
            #[cfg(target_os = "macos")]
            Message::External(External::Menu(Chosen::Action(action))) => {
                match (self.focused_window(), action) {
                    (Some(id), action) => self.shortcut(id, action),
                    (None, Action::Quit) => quit(),
                    (None, Action::Open) => {
                        Task::perform(dialog::open_files(), Message::OpenChosen)
                    }
                    (None, _) => Task::none(),
                }
            }
            #[cfg(target_os = "macos")]
            Message::External(External::Menu(Chosen::Recent(path))) => self.open_paths(vec![path]),
            #[cfg(target_os = "macos")]
            Message::External(External::Menu(Chosen::ClearRecent)) => {
                self.update_inner(Message::ClearRecent)
            }
            #[cfg(target_os = "macos")]
            Message::External(External::RecentChanged) => load_menu_recent(),
            #[cfg(target_os = "macos")]
            Message::MenuRecentFiles(files) => {
                prev::menu_macos::show_recent(files);
                Task::none()
            }
            // Logging out may give a window no chance to close, so its place is kept here too.
            Message::WindowUnfocused(id) => {
                let places: Vec<_> = self
                    .windows
                    .get(&id)
                    .into_iter()
                    .flat_map(|window| &window.tabs)
                    .filter_map(|tab| self.place_to_keep(*tab))
                    .collect();
                if !places.is_empty() {
                    std::thread::spawn(move || {
                        for (path, place) in places {
                            recents::left_at(&path, place);
                        }
                    });
                }
                Task::none()
            }
            Message::RecentFiles(files) => {
                self.recent = files;
                Task::none()
            }
            Message::OpenRecent(tab, path) => self.open_from(tab, vec![path]),
            Message::ClearRecent => {
                recents::clear();
                self.recent.clear();
                Task::none()
            }
            Message::RememberFilesToggled(remember) => {
                self.settings.remember_files = remember;
                recents::set_remembering(remember);
                if !remember {
                    recents::clear();
                    self.recent.clear();
                }
                self.save_settings();
                Task::none()
            }
            Message::OpenInTabsToggled(enabled) => {
                self.settings.open_in_tabs = enabled;
                self.save_settings();
                Task::none()
            }
            Message::SplitMoved(id, share) => {
                self.split_moved(id, share);
                Task::none()
            }
            Message::Tabs(id, gesture) => self.tab_gesture(id, gesture),
            Message::TabMenu(id, open) => {
                if let Some(window) = self.windows.get_mut(&id) {
                    window.menu_open = open;
                }
                Task::none()
            }
            Message::Recognition(message) => self.recognition_update(message),
            Message::WindowFocused(id) => {
                self.focused = Some(id);
                // Back from the system's own dialogs or settings, where the
                // default app may have changed.
                if self
                    .windows
                    .get(&id)
                    .is_some_and(|window| window.settings_open)
                {
                    refresh_default_app_status()
                } else if self.front(id).is_some_and(|tab| self.shows_start(tab)) {
                    load_recent()
                } else {
                    Task::none()
                }
            }
            #[cfg(target_os = "macos")]
            Message::OpenChosen(result) => match result {
                Ok(paths) if paths.is_empty() => Task::none(),
                Ok(paths) => self.open_paths(paths),
                Err(_) => Task::none(),
            },
            Message::External(External::OmarchyThemeChanged) => {
                self.reload_omarchy();
                Task::none()
            }
            Message::External(External::Drag(event)) => self.handle_drag(event),
            Message::WindowOpened(id) => Task::batch([
                window::run(id, wayland_surface)
                    .map(move |surface| Message::SurfaceKnown(id, surface)),
                window::scale_factor(id).map(move |scale| Message::ScaleFactor(id, scale)),
                fit_to_monitor(id),
            ]),
            Message::MonitorSize(id, Some(monitor)) => {
                // Room for the taskbar and window borders.
                let room = Size::new(monitor.width * 0.9, monitor.height * 0.85);
                let Some(window) = self.windows.get(&id) else {
                    return Task::none();
                };
                if window.size.width <= room.width && window.size.height <= room.height {
                    return Task::none();
                }
                let size = Size::new(
                    window.size.width.min(room.width),
                    window.size.height.min(room.height),
                );
                let at = iced::Point::new(
                    (monitor.width - size.width) / 2.0,
                    (monitor.height - size.height) / 2.0,
                );
                Task::batch([window::resize(id, size), window::move_to(id, at)])
            }
            Message::MonitorSize(_, None) => Task::none(),
            Message::ScaleFactor(id, scale) => {
                // Sliding bars and sheets step by whole pixels of it.
                ui::motion::set_scale_factor(scale);
                let Some(window) = self.windows.get_mut(&id) else {
                    return Task::none();
                };
                window.scale = scale;
                let tabs = window.tabs.clone();
                Task::batch(tabs.into_iter().map(|tab| self.scale_tab(tab, scale)))
            }
            Message::Pdf(_, pdf_window::Message::ToggleFloatingBars)
            | Message::Image(_, image_window::Message::ToggleFloatingBars)
            | Message::Markdown(_, markdown::Message::ToggleFloatingBars) => {
                let enabled = !self.settings.auto_hide_toolbar;
                self.update(Message::AutoHideToolbarToggled(enabled))
            }
            Message::Pdf(id, pdf_window::Message::PageColors(colors)) => {
                self.settings.page_colors = colors;
                prev::pdf::colors::choose(colors);
                self.save_settings();
                let tabs: Vec<TabId> = self.tabs.keys().copied().collect();
                let shown = tabs
                    .into_iter()
                    .map(|tab| self.with_pdf(tab, PdfWindow::show_colors))
                    .collect::<Vec<_>>();
                let close = self.with_pdf(id, |pdf| pdf.update(pdf_window::Message::Menu(None)));
                Task::batch(shown.into_iter().chain([close]))
            }
            Message::Pdf(id, pdf_window::Message::OpenSettings)
            | Message::Image(id, image_window::Message::OpenSettings)
            | Message::Markdown(id, markdown::Message::OpenSettings) => {
                self.perform(id, Action::Settings)
            }
            Message::Pdf(id, pdf_window::Message::Open)
            | Message::Image(id, image_window::Message::Open)
            | Message::Markdown(id, markdown::Message::Open) => self.perform(id, Action::Open),
            Message::Pdf(id, pdf_window::Message::ToggleFullscreen)
            | Message::Image(id, image_window::Message::ToggleFullscreen)
            | Message::Markdown(id, markdown::Message::ToggleFullscreen) => {
                self.perform(id, Action::ToggleFullscreen)
            }
            Message::Pdf(id, pdf_window::Message::CloseWindow)
            | Message::Image(id, image_window::Message::CloseWindow)
            | Message::Markdown(id, markdown::Message::CloseWindow) => {
                self.perform(id, Action::CloseWindow)
            }
            Message::Pdf(id, pdf_window::Message::ToggleAssistant)
            | Message::Image(id, image_window::Message::ToggleAssistant)
            | Message::Markdown(id, markdown::Message::ToggleAssistant)
            | Message::ToggleAssistant(id) => self.toggle_assistant(id),
            Message::Assistant(id, message) => self.panel_update(id, message),
            Message::Models(models) => {
                self.models_loaded(models);
                Task::none()
            }
            Message::Nothing => Task::none(),
            // The assistant's messages, back from the window's side.
            Message::Pdf(_, pdf_window::Message::Side(outside))
            | Message::Image(_, image_window::Message::Side(outside))
            | Message::Markdown(_, markdown::Message::Side(outside)) => {
                match outside.take::<Message>() {
                    Some(message) => self.update_inner(message),
                    None => Task::none(),
                }
            }
            Message::Pdf(id, message) => self.with_pdf(id, |pdf| pdf.update(message)),
            Message::Image(id, message) => {
                // An export with markup finishes as MarkupExported.
                if let image_window::Message::Exported(result)
                | image_window::Message::MarkupExported(_, _, result) = &message
                {
                    self.image_exported(id, result);
                }
                self.with_images(id, |images| images.update(message))
            }
            Message::Markdown(id, message) => {
                let Some(document) = self.markdown_mut(id) else {
                    return Task::none();
                };
                let task = document
                    .update(message)
                    .map(move |message| Message::Markdown(id, message));
                let mut paths = Vec::new();
                let mut close = false;
                for effect in document.take_effects() {
                    match effect {
                        markdown::Effect::OpenPath(path) => paths.push(path),
                        markdown::Effect::Close => close = true,
                        markdown::Effect::SourceShare(share) => {
                            self.settings.source_share = (share * 1000.0).round() / 1000.0;
                            self.save_settings();
                        }
                    }
                }
                let opened = self.open_from(id, paths);
                let closed = if close {
                    self.drop_tab(id)
                } else {
                    Task::none()
                };
                Task::batch([task, opened, closed])
            }
            Message::SystemTheme(mode) => {
                // iced reports no preference when the portal is slow to
                // answer at startup, which can come after the portal's own
                // light or dark: keep that.
                if mode == iced::theme::Mode::None && self.system_mode != iced::theme::Mode::None {
                    return Task::none();
                }
                self.system_mode = mode;
                self.refresh_theme();
                // A change of accent often comes with one of mode.
                read_system_accent()
            }
            Message::SystemAccent(accent) => {
                self.system_accent =
                    accent.map(|(red, green, blue)| Color::from_rgb8(red, green, blue));
                self.refresh_theme();
                Task::none()
            }
            Message::Frame(now) => {
                let ids: Vec<TabId> = self.tabs.keys().copied().collect();
                Task::batch(
                    ids.into_iter()
                        .map(|id| self.with_pdf(id, |pdf| pdf.bench_frame(now))),
                )
            }
            Message::SurfaceKnown(id, surface) => {
                if let Some(window) = self.windows.get_mut(&id) {
                    window.surface = surface;
                    #[cfg(target_os = "macos")]
                    {
                        window.title_bar = prev::title_bar_macos::height(surface.unwrap_or(0));
                    }
                }
                // Drops on Windows go to a target registered on each window;
                // on macOS each window registers the types it takes.
                #[cfg(any(windows, target_os = "macos"))]
                if let Some(handle) = surface {
                    prev::dnd::register(handle);
                }
                Task::none()
            }
            Message::WindowClosed(id) => self.window_closed(id),
            Message::TitleBarDoubleClicked(id) => {
                #[cfg(target_os = "macos")]
                if let Some(view) = self.windows.get(&id).and_then(|window| window.surface) {
                    prev::title_bar_macos::double_clicked(view);
                }
                #[cfg(not(target_os = "macos"))]
                let _ = id;
                Task::none()
            }
            Message::Resized(id, size) => {
                if let Some(window) = self.windows.get_mut(&id) {
                    window.size = size;
                    // Entering or leaving full screen resizes the window,
                    // and the bar leaves or comes back.
                    #[cfg(target_os = "macos")]
                    {
                        window.title_bar =
                            prev::title_bar_macos::height(window.surface.unwrap_or(0));
                    }
                }
                window::mode(id).map(move |mode| Message::ModeKnown(id, mode))
            }
            Message::ModeKnown(id, mode) => {
                if let Some(window) = self.windows.get_mut(&id) {
                    window.fullscreen = mode == window::Mode::Fullscreen;
                }
                self.tell_tabs(id);
                Task::none()
            }
            Message::PointerMoved(id, point) => {
                let Some(tab) = self.front(id) else {
                    return Task::none();
                };
                let left = keep::bounds(tab).map_or(0.0, |bounds| bounds.x);
                if let Some(images) = self.images_mut(tab) {
                    images.set_left(left);
                    images.pointer_at(point);
                }
                let Some(window) = self.windows.get(&id) else {
                    return Task::none();
                };
                let size = window.size;
                let outside =
                    point.x < 0.0 || point.y < 0.0 || point.x > size.width || point.y > size.height;
                // Over the other side is out of the document too.
                if !outside && window.tab_at(point.x) == tab {
                    return Task::none();
                }
                self.with_pdf(tab, |pdf| pdf.drag_pages_out())
            }
            Message::FileDropped(id, path) => {
                // No drop position comes with it; take the window's middle.
                let Some(window) = self.windows.get(&id) else {
                    return Task::none();
                };
                let (x, y) = (window.size.width / 2.0, window.size.height / 2.0);
                let dropped = prev::drag::Dropped::Files(vec![path]);
                self.drop_in(id, x, y, prev::drag::Action::Copy, dropped, self.control)
            }
            Message::DropDecoded(id, x, y, action, dropped, to_panel) => {
                self.drop_in(id, x, y, action, dropped, to_panel)
            }
            Message::CloseRequested(id) => self.close_window(id),
            Message::FinalSaveDone => {
                self.pending_saves = self.pending_saves.saturating_sub(1);
                self.exit_if_done()
            }
            // Ctrl+Tab goes through tabs on every system; macOS keeps ⌘Tab.
            Message::Key(id, Key::Named(keyboard::key::Named::Tab), modifiers)
                if cfg!(target_os = "macos")
                    && modifiers.control()
                    && !modifiers.alt()
                    && !modifiers.logo() =>
            {
                let action = if modifiers.shift() {
                    Action::PreviousTab
                } else {
                    Action::NextTab
                };
                self.shortcut(id, action)
            }
            Message::Key(_, Key::Named(keyboard::key::Named::Tab), modifiers)
                if !modifiers.command() && !modifiers.alt() =>
            {
                if modifiers.shift() {
                    iced::widget::operation::focus_previous()
                } else {
                    iced::widget::operation::focus_next()
                }
            }
            Message::EscapeTaken(id) => self
                .front(id)
                .and_then(|id| Some((id, self.markdown_mut(id)?)))
                .map(|(id, markdown)| {
                    markdown
                        .escape_taken()
                        .map(move |message| Message::Markdown(id, message))
                })
                .unwrap_or_else(Task::none),
            Message::Key(id, key, modifiers) => match shortcuts::lookup(&key, modifiers) {
                Some(action) => self.shortcut(id, action),
                None => {
                    let Some(id) = self.front(id) else {
                        return Task::none();
                    };
                    let handled = self.pdf_mut(id).and_then(|pdf| pdf.key(&key, modifiers));
                    if let Some(task) = handled {
                        let task = task.map(move |message| Message::Pdf(id, message));
                        return Task::batch([task, self.with_pdf(id, |_| Task::none())]);
                    }
                    self.images_mut(id)
                        .and_then(|images| images.key(&key, modifiers))
                        .map(|task| task.map(move |message| Message::Image(id, message)))
                        .unwrap_or_else(Task::none)
                }
            },
            Message::Shortcut(id, action) => self.shortcut(id, action),
            Message::Modifiers(id, modifiers) => {
                // Shift, or Command on macOS, moves dropped pages instead of
                // copying them; Ctrl puts drops in the sidebar.
                self.control = modifiers.control();
                self.modifiers = modifiers;
                prev::dnd::set_prefer_move(
                    modifiers.shift() || (cfg!(target_os = "macos") && modifiers.logo()),
                );
                let shown = self.windows.get(&id).map(tabs::Window::shown);
                for tab in shown.into_iter().flatten() {
                    if let Some(tab) = self.tabs.get_mut(&tab) {
                        tab.set_modifiers(modifiers);
                    }
                }
                Task::none()
            }
            Message::StorageDraft(storage, text) => {
                self.storage_drafts[storage.index()] = text;
                self.storage_errors[storage.index()] = None;
                Task::none()
            }
            Message::MakeDefaultApp => {
                self.default_app = None;
                Task::perform(default_app::make_default(), Message::DefaultAppDone)
            }
            Message::DefaultAppDone(result) => {
                self.default_app = Some(result);
                refresh_default_app_status()
            }
            Message::DefaultAppStatus(status) => {
                self.default_app_status = status;
                Task::none()
            }
            Message::StorageApply(storage) => {
                let typed = PathBuf::from(self.storage_drafts[storage.index()].trim());
                self.set_storage(storage, typed);
                Task::none()
            }
            Message::StorageChoose(storage) => {
                let path = storage.path(&self.settings);
                let current = match storage {
                    Storage::Bookmarks => path.parent().map(std::path::Path::to_path_buf),
                    _ => Some(path.to_path_buf()),
                }
                .filter(|folder| folder.is_dir());
                Task::perform(
                    dialog::choose_folder(storage.choose_title(), current),
                    move |result| Message::StorageChosen(storage, result),
                )
            }
            Message::StorageChosen(storage, Ok(Some(folder))) => {
                prev_store::sandbox::keep_folder(&folder);
                let path = match storage {
                    // A folder for the bookmarks file keeps its name.
                    Storage::Bookmarks => folder.join(
                        self.settings
                            .bookmarks
                            .file_name()
                            .unwrap_or(std::ffi::OsStr::new("bookmarks.toml")),
                    ),
                    _ => folder,
                };
                self.set_storage(storage, path);
                Task::none()
            }
            Message::StorageChosen(_, Ok(None)) => Task::none(),
            Message::StorageChosen(_, Err(error)) => {
                self.settings_error = Some(prev::fl!("app-file-dialog-failed", error = error));
                Task::none()
            }
            Message::AnimationsToggled(enabled) => {
                self.settings.animations = enabled;
                self.apply_motion();
                self.save_settings();
                Task::none()
            }
            Message::OverlayTransparency(percent) => {
                self.settings.overlay_transparency = percent;
                ui::component::set_floating_transparency(percent);
                Task::none()
            }
            Message::CornerRadius(radius) => {
                self.settings.corner_radius = radius;
                ui::shape::set_surface(radius);
                Task::none()
            }
            // Sliders save when let go, not on every step.
            Message::SliderReleased => {
                self.save_settings();
                Task::none()
            }
            Message::CloseSettings(id) => {
                if let Some(window) = self.windows.get_mut(&id) {
                    window.settings_open = false;
                }
                Task::none()
            }
            Message::Pointer(id, inside) => {
                if let Some(window) = self.windows.get_mut(&id) {
                    window.pointer_inside = inside;
                }
                self.tell_tabs(id);
                Task::none()
            }
            Message::AutoHideToolbarToggled(enabled) => {
                self.settings.auto_hide_toolbar = enabled;
                ui::component::set_floating_bars(enabled);
                self.save_settings();
                Task::none()
            }
            Message::MouseReleased(id) => match self.front(id) {
                Some(tab) if self.pdf_mut(tab).is_some_and(|pdf| pdf.wants_release()) => self
                    .with_pdf(tab, |pdf| {
                        pdf.update(pdf_window::Message::ThumbnailsReleased)
                    }),
                _ => Task::none(),
            },
            Message::Perform(id, action) => self.perform(id, action),
            Message::DialogFinished(id, result) => match result {
                Ok(paths) => self.open_from(id, paths),
                Err(error) => {
                    if let Some(tab) = self.tabs.get_mut(&id) {
                        tab.notice = Some(prev::fl!("app-file-dialog-failed", error = error));
                    }
                    Task::none()
                }
            },
            Message::AppearanceSelected(appearance) => {
                self.settings.appearance = appearance;
                self.save_settings();
                self.refresh_theme();
                Task::none()
            }
            Message::LanguageSelected(tag) => {
                self.settings.language = tag;
                prev::i18n::set_language(self.settings.chosen_language());
                #[cfg(target_os = "macos")]
                prev::menu_macos::install();
                // Without a keyboard layout, fields follow the interface.
                self.apply_input_direction();
                self.save_settings();
                Task::none()
            }
            Message::InputLanguageSelected(tag) => {
                self.settings.input_language = tag;
                self.apply_input_direction();
                self.save_settings();
                Task::none()
            }
            Message::EditorFontSelected(family) => {
                self.settings.editor_font = (!family.is_empty()).then_some(family);
                self.apply_editing();
                self.save_settings();
                Task::none()
            }
            Message::DocumentFontSelected(family) => {
                self.settings.document_font = (!family.is_empty()).then_some(family);
                self.apply_editing();
                self.save_settings();
                Task::none()
            }
            Message::Update(event) => match self.updater.update(event) {
                ui::update::Effect::Task(task) => task.map(Message::Update),
                ui::update::Effect::Quit => self.quit_now(),
            },
            Message::VimModeToggled(on) => {
                self.settings.vim_mode = on;
                self.apply_editing();
                self.save_settings();
                Task::none()
            }
            Message::KeyboardDirection(right_to_left) => {
                self.keyboard_rtl = right_to_left;
                self.apply_input_direction();
                Task::none()
            }
            Message::AnimationsEnabled(enabled) => {
                self.system_animations = enabled != Some(false);
                self.apply_motion();
                Task::none()
            }
            Message::DismissNotice(id) => {
                if let Some(tab) = self.tabs.get_mut(&id) {
                    tab.notice = None;
                }
                Task::none()
            }
            Message::AccentPicked(hex) => {
                self.settings.accent_color = Some(hex);
                self.save_settings();
                self.refresh_theme();
                Task::none()
            }
            Message::SystemAccentToggled(enabled) => {
                self.settings.system_accent = enabled;
                self.save_settings();
                self.refresh_theme();
                Task::none()
            }
            Message::ModelSettings(message) => self.model_settings(message),
            Message::SettingsTab(tab) => {
                self.settings_tab = tab;
                self.assistant_tab_shown()
            }
            Message::OutsideControlToggled(enabled) => {
                self.settings.outside_control = enabled;
                if !enabled {
                    self.outside_control_off();
                }
                self.save_settings();
                Task::none()
            }
            Message::ForgetAgents => {
                self.settings.allowed_agents.clear();
                self.save_settings();
                Task::none()
            }
            Message::AgentAnswered(allow) => self.agent_answered(allow),
            Message::AgentPromptReady => Task::none(),
            Message::RunAnswered(id, allow) => self.run_answered(id, allow),
            Message::AskBeforeToggled(kind, asks) => {
                kind.set_asks(&mut self.settings.ask_before, asks);
                self.save_settings();
                Task::none()
            }
            Message::ToolAnswer(answer, result) => {
                answer.send(result);
                Task::none()
            }
            Message::ToolReplaced(id, answer, result) => self.image_replaced(id, &answer, result),
            Message::ToolRedact(id, answer, marks) => self.redact(id, &answer, marks),
            Message::ToolPoint(id, answer, page, seconds, rect) => {
                self.point(id, &answer, page, seconds, rect)
            }
            Message::ToolDeferred(answer, name, arguments, tries) => match tools::find(name) {
                Some(tool) => tool.start_after(self, arguments, answer, tries),
                None => Task::none(),
            },
            Message::ToolMarkup(id, route, answer, edits, output) => {
                self.agent_markup(id, route, &answer, edits, output)
            }
        }
    }

    fn exit_if_done(&self) -> Task<Message> {
        if self.windows.is_empty() && self.pending_saves == 0 {
            prev::drag::clean_up();
            quit()
        } else {
            Task::none()
        }
    }

    fn handle_drag(&mut self, event: DragEvent) -> Task<Message> {
        // The window that started a drag learns how it ended.
        if let DragEvent::SourceEnded { action } = event {
            let Some(id) = self.drag_origin.take() else {
                return Task::none();
            };
            return self.with_pdf(id, |pdf| pdf.drag_ended(action));
        }
        let surface = match event {
            DragEvent::Entered { surface, .. }
            | DragEvent::Moved { surface, .. }
            | DragEvent::Left { surface }
            | DragEvent::Dropped { surface, .. } => surface,
            DragEvent::SourceEnded { .. } => return Task::none(),
        };
        let Some((&id, window)) = self
            .windows
            .iter_mut()
            .find(|(_, window)| window.surface == Some(surface))
        else {
            return Task::none();
        };
        match event {
            DragEvent::Entered { accepted, x, y, .. } => {
                window.drag_hover = accepted.then(|| window.tab_at(x as f32));
                if accepted {
                    self.drag_over(id, x as f32, y as f32);
                }
            }
            DragEvent::Left { .. } => {
                if let Some(tab) = window.drag_hover.take()
                    && let Some(tab) = self.tabs.get_mut(&tab)
                {
                    tab.drag_over(None);
                }
            }
            DragEvent::Moved { x, y, .. } => {
                if window.drag_hover.is_some() {
                    self.drag_over(id, x as f32, y as f32);
                }
            }
            DragEvent::Dropped {
                x,
                y,
                mime,
                data,
                action,
                ..
            } => {
                window.drag_hover = None;
                let (x, y) = (x as f32, y as f32);
                let over = window.tab_at(x);
                let Some(tab) = self.tabs.get_mut(&over) else {
                    return Task::none();
                };
                tab.set_left(keep::bounds(over).map_or(0.0, |bounds| bounds.x));
                let to_panel = self.control || prev::dnd::control_held();
                // Pictures joining an image window's images need files.
                let as_file = matches!(
                    &tab.content,
                    Content::Document(Document { images: Some(images), .. })
                        if images.takes_files(x, to_panel)
                );
                return Task::perform(
                    prev::image::editor::spawn(move || {
                        if as_file {
                            prev::drag::decode_as_file(&mime, data)
                        } else {
                            prev::drag::decode(&mime, data)
                        }
                    }),
                    move |dropped| {
                        Message::DropDecoded(
                            id,
                            x,
                            y,
                            action,
                            dropped.unwrap_or(prev::drag::Dropped::Nothing),
                            to_panel,
                        )
                    },
                );
            }
            DragEvent::SourceEnded { .. } => {}
        }
        Task::none()
    }

    /// Something is dragged over window `id` at `x`, `y`.
    fn drag_over(&mut self, id: window::Id, x: f32, y: f32) {
        let Some(window) = self.windows.get_mut(&id) else {
            return;
        };
        let over = window.tab_at(x);
        let before = window.drag_hover.replace(over);
        if let Some(before) = before.filter(|before| *before != over)
            && let Some(tab) = self.tabs.get_mut(&before)
        {
            tab.drag_over(None);
        }
        if let Some(tab) = self.tabs.get_mut(&over) {
            tab.set_left(keep::bounds(over).map_or(0.0, |bounds| bounds.x));
            tab.drag_over(Some((x, y)));
        }
    }

    /// Hands a drop to the window it landed on, opening files it leaves.
    fn drop_in(
        &mut self,
        window: window::Id,
        x: f32,
        y: f32,
        action: prev::drag::Action,
        dropped: prev::drag::Dropped,
        to_panel: bool,
    ) -> Task<Message> {
        let Some(id) = self.tab_at(window, x) else {
            return Task::none();
        };
        // Files let go over the tabs become tabs.
        if self.is_over_strip(window, y) {
            return match dropped {
                prev::drag::Dropped::Files(files) if !files.is_empty() => {
                    let spot = self.spot_among_tabs(window);
                    self.open_at(files, spot)
                }
                _ => Task::none(),
            };
        }
        let from_here = self.drag_origin == Some(id);
        let Some(tab) = self.tabs.get_mut(&id) else {
            return Task::none();
        };
        let (task, files) = match &mut tab.content {
            Content::Document(Document { pdf: Some(pdf), .. }) => {
                let (task, files) = pdf.drop_in(x, y, dropped, action, to_panel);
                (task.map(move |message| Message::Pdf(id, message)), files)
            }
            // An image dragged out of the sidebar and let go over it again.
            Content::Document(Document {
                images: Some(_), ..
            }) if from_here && matches!(dropped, prev::drag::Dropped::Files(_)) => {
                (Task::none(), Vec::new())
            }
            Content::Document(Document {
                images: Some(images),
                ..
            }) => {
                let (task, files) = images.drop_in(x, y, dropped, action, to_panel);
                (task.map(move |message| Message::Image(id, message)), files)
            }
            _ => match dropped {
                prev::drag::Dropped::Files(files) => (Task::none(), files),
                _ => (Task::none(), Vec::new()),
            },
        };
        // Updates that start drags or change windows run as usual.
        let after = self.with_pdf(id, |_| Task::none());
        Task::batch([task, after, self.open_from(id, files)])
    }

    /// Runs `action` in window `id`, from its shortcut or a menu item: the
    /// window's document takes it first, then the app.
    fn shortcut(&mut self, id: window::Id, action: Action) -> Task<Message> {
        if action == Action::Escape
            && let Some(tab) = self.front(id)
            && let Some(task) = self.answer_prompt(tab, false)
        {
            return task;
        }
        if action == Action::Escape
            && let Some(window) = self.windows.get_mut(&id)
            && (window.settings_open || window.menu_open)
        {
            window.settings_open = false;
            window.menu_open = false;
            return Task::none();
        }
        let Some(id) = self.front(id) else {
            return Task::none();
        };
        if let Some(task) = self.pdf_mut(id).and_then(|pdf| pdf.shortcut(action)) {
            let task = task.map(move |message| Message::Pdf(id, message));
            return Task::batch([task, self.with_pdf(id, |_| Task::none())]);
        }
        if let Some(task) = self
            .markdown_mut(id)
            .and_then(|document| document.shortcut(action))
        {
            return task.map(move |message| Message::Markdown(id, message));
        }
        let mut taken = false;
        let task = self.with_images(id, |images| match images.shortcut(action) {
            Some(task) => {
                taken = true;
                task
            }
            None => Task::none(),
        });
        if taken {
            task
        } else {
            self.perform(id, action)
        }
    }

    fn perform(&mut self, id: TabId, action: Action) -> Task<Message> {
        match action {
            Action::Open => Task::perform(dialog::open_files(), move |result| {
                Message::DialogFinished(id, result)
            }),
            Action::CloseWindow => self.close_tab(id),
            Action::NewTab => match self.window_of(id) {
                Some(window) => self.new_tab(window),
                None => Task::none(),
            },
            Action::NextTab => self.step_tab(id, 1),
            Action::PreviousTab => self.step_tab(id, -1),
            Action::MoveTab => self.tear_off(id),
            Action::MergeWindows => self.merge_windows(id),
            Action::SplitView => self.toggle_split(id),
            Action::OtherSide => self.other_side(id),
            Action::LinkScrolling => {
                self.toggle_link_scrolling();
                Task::none()
            }
            Action::Quit => {
                // Windows with markup that would be lost ask first.
                let asking = self.asking_to_close(|_| true);
                match asking
                    .first()
                    .and_then(|tab| Some((*tab, self.window_of(*tab)?)))
                {
                    Some((tab, id)) => Task::batch([self.show(tab), window::gain_focus(id)]),
                    None => self.quit_now(),
                }
            }
            Action::Settings => {
                self.reset_storage_drafts();
                self.editor_fonts = ui::source_editor::fonts::families();
                self.document_fonts = ui::source_editor::fonts::all_families();
                let window = self.window_of(id);
                if let Some(window) = window.and_then(|id| self.windows.get_mut(&id)) {
                    window.settings_open = true;
                }
                Task::batch([refresh_default_app_status(), self.assistant_tab_shown()])
            }
            Action::ToggleFullscreen => self.set_fullscreen(id, None),
            Action::Escape => self.set_fullscreen(id, Some(false)),
            _ => Task::none(),
        }
    }

    fn set_fullscreen(&mut self, tab: TabId, fullscreen: Option<bool>) -> Task<Message> {
        let Some(id) = self.window_of(tab) else {
            return Task::none();
        };
        let Some(window) = self.windows.get_mut(&id) else {
            return Task::none();
        };
        let fullscreen = fullscreen.unwrap_or(!window.fullscreen);
        if fullscreen == window.fullscreen {
            return Task::none();
        }
        window.fullscreen = fullscreen;
        self.tell_tabs(id);
        window::set_mode(
            id,
            if fullscreen {
                window::Mode::Fullscreen
            } else {
                window::Mode::Windowed
            },
        )
    }

    fn save_settings(&mut self) {
        self.settings_error = match &self.settings_path {
            Some(path) => self
                .settings
                .save_to(path)
                .err()
                .map(|error| prev::fl!("settings-save-failed", error = error.to_string())),
            None => Some(prev::fl!("settings-no-location")),
        };
    }

    pub fn title(&self, id: window::Id) -> String {
        let title = self
            .front(id)
            .map_or_else(|| "prev".to_owned(), |tab| self.base_title(tab));
        if prev_store::paths::PRODUCTION {
            title
        } else {
            prev::fl!("app-title-dev", title = title)
        }
    }

    fn base_title(&self, id: TabId) -> String {
        match self.tabs.get(&id).map(|tab| &tab.content) {
            Some(Content::Document(document)) => {
                let path = document
                    .images
                    .as_ref()
                    .map_or(document.path.as_path(), |images| images.current_path());
                path.file_name().map_or_else(
                    || path.display().to_string(),
                    |name| name.to_string_lossy().into_owned(),
                )
            }
            _ => "prev".to_owned(),
        }
    }

    pub fn theme(&self, _id: window::Id) -> Option<Theme> {
        Some(self.theme.clone())
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let benchmarking = self.tabs.values().any(|tab| {
            matches!(&tab.content, Content::Document(Document { pdf: Some(pdf), .. }) if pdf.wants_frames())
        });
        let frames = if benchmarking {
            window::frames().map(Message::Frame)
        } else {
            Subscription::none()
        };
        Subscription::batch([
            frames,
            iced::system::theme_changes().map(Message::SystemTheme),
            Subscription::run(portal::accent_changes).map(Message::SystemAccent),
            Subscription::run(crate::external_events).map(Message::External),
            Subscription::run(prev::input::keyboard_changes).map(Message::KeyboardDirection),
            match &self.models_path {
                Some(path) => Subscription::run_with(path.clone(), |path| {
                    ui::assistant::changes(path.clone())
                })
                .map(Message::Models),
                None => Subscription::none(),
            },
            window::close_events().map(Message::WindowClosed),
            window::close_requests().map(Message::CloseRequested),
            event::listen_with(|event, status, id| match (event, status) {
                (
                    Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }),
                    event::Status::Ignored,
                ) => Some(Message::Key(id, key, modifiers)),
                (
                    Event::Keyboard(keyboard::Event::KeyPressed {
                        key: Key::Named(keyboard::key::Named::Escape),
                        ..
                    }),
                    event::Status::Captured,
                ) => Some(Message::EscapeTaken(id)),
                (Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers)), _) => {
                    Some(Message::Modifiers(id, modifiers))
                }
                (
                    Event::Mouse(iced::mouse::Event::ButtonReleased(iced::mouse::Button::Left)),
                    _,
                ) => Some(Message::MouseReleased(id)),
                (Event::Mouse(iced::mouse::Event::ButtonPressed(button)), _) => match button {
                    iced::mouse::Button::Back => Some(Message::Shortcut(id, Action::Back)),
                    iced::mouse::Button::Forward => Some(Message::Shortcut(id, Action::Forward)),
                    _ => None,
                },
                (Event::Mouse(iced::mouse::Event::CursorEntered), _) => {
                    Some(Message::Pointer(id, true))
                }
                (Event::Mouse(iced::mouse::Event::CursorLeft), _) => {
                    Some(Message::Pointer(id, false))
                }
                (Event::Window(window::Event::Rescaled(scale)), _) => {
                    Some(Message::ScaleFactor(id, scale))
                }
                (Event::Window(window::Event::Focused), _) => Some(Message::WindowFocused(id)),
                (Event::Window(window::Event::Unfocused), _) => Some(Message::WindowUnfocused(id)),
                (Event::Window(window::Event::Resized(size)), _) => {
                    Some(Message::Resized(id, size))
                }
                (Event::Window(window::Event::FileDropped(path)), _) => {
                    Some(Message::FileDropped(id, path))
                }
                (Event::Mouse(iced::mouse::Event::CursorMoved { position }), _)
                    if prev::drag::watching_pointer() =>
                {
                    Some(Message::PointerMoved(id, position))
                }
                _ => None,
            }),
        ])
    }

    /// What tab `id` shows, with its assistant beside it.
    fn tab_view(&self, id: TabId) -> Element<'_, Message> {
        let Some(tab) = self.tabs.get(&id) else {
            return space().into();
        };
        // The assistant goes in the tab's side, its whole height beside
        // the bars, where the inspector goes; the document carries its
        // messages back.
        let side = || {
            self.panel_view(id)
                .map(|panel| panel.map(prev::ui::Outside::new))
        };
        // The panel keeps its side in every language, as the inspector does.
        match &tab.content {
            Content::Start => {
                let window = (!self.has_company(id)).then_some(tab.window);
                let start = start_view(id, window, &self.recent);
                match self.panel_view(id) {
                    Some(panel) => iced::widget::row![start, panel].into(),
                    None => start,
                }
            }
            Content::Document(Document { pdf: Some(pdf), .. }) => pdf
                .view_with(side().map(|panel| panel.map(pdf_window::Message::Side)))
                .map(move |message| Message::Pdf(id, message)),
            Content::Document(Document {
                images: Some(images),
                ..
            }) => images
                .view_with(side().map(|panel| panel.map(image_window::Message::Side)))
                .map(move |message| Message::Image(id, message)),
            Content::Document(Document {
                markdown: Some(document),
                ..
            }) => document
                .view_with(
                    &self.theme,
                    side().map(|panel| panel.map(markdown::Message::Side)),
                )
                .map(move |message| Message::Markdown(id, message)),
            Content::Document(document) if self.has_company(id) => document_view(document),
            Content::Document(document) => with_close(tab.window, document_view(document)),
        }
    }

    pub fn view(&self, id: window::Id) -> Element<'_, Message> {
        let Some(window) = self.windows.get(&id) else {
            return text("").into();
        };
        let front = window.front;
        let Some(tab) = self.tabs.get(&front) else {
            return text("").into();
        };
        // A slideshow has the whole window.
        let content = match window.split.as_ref().filter(|_| !tab.in_slideshow()) {
            Some(split) => {
                let [left, right] = split.panes.map(|pane| self.pane_view(id, window, pane));
                ui::resize::split(left, right, split.share, move |share| {
                    Message::SplitMoved(id, share)
                })
                .into()
            }
            None => self.pane_view(id, window, front),
        };
        let body: Element<'_, Message> = match self.strip_view(id) {
            Some(strip) => iced::widget::column![strip, content].into(),
            None => content,
        };
        // Layers over the window are always in the tree, empty when not
        // shown, so opening one keeps the state underneath, such as the
        // scroll position.
        let full = || Element::from(space().width(Fill).height(Fill));
        let settings = if window.settings_open {
            self.settings_dialog(id)
        } else {
            full()
        };
        // Room for a transparent system title bar, in the chrome color, so
        // the bar shows prev's toolbar color behind its buttons and title.
        let body = if window.title_bar > 0.0 {
            iced::widget::column![
                iced::widget::mouse_area(
                    container(space())
                        .width(Fill)
                        .height(window.title_bar)
                        .style(style::chrome)
                )
                .on_double_click(Message::TitleBarDoubleClicked(id)),
                body
            ]
            .into()
        } else {
            body
        };
        // The question of the tab in front goes over the whole window.
        let prompt = self.agent_prompt(front).unwrap_or_else(full);
        ui::smooth::smooth(stack![body, settings, prompt])
    }

    /// What tab `id` of `window` shows, whether it has the window to itself
    /// or a side of it, with its notices.
    fn pane_view<'a>(
        &'a self,
        id: window::Id,
        window: &'a Window,
        pane: TabId,
    ) -> Element<'a, Message> {
        let full = || Element::from(space().width(Fill).height(Fill));
        let in_front = pane == window.front;
        let content = if in_front {
            keep::keep(pane, self.tab_view(pane))
        } else {
            let show = Message::Tabs(id, tab_strip::Gesture::Show(pane));
            keep::keep_beside(pane, self.tab_view(pane), show)
        };
        let notice = match self.tabs.get(&pane).and_then(|tab| tab.notice.as_ref()) {
            Some(notice) => component::snackbar(full(), notice, Message::DismissNotice(pane)),
            None => full(),
        };
        let drop = if window.drag_hover == Some(pane) {
            drop_highlight()
        } else {
            full()
        };
        let layers = stack![content, notice, drop];
        if window.split.is_none() || self.tabs.get(&window.front).is_some_and(Tab::in_slideshow) {
            return layers.into();
        }
        // The other side's question waits there. A line over the side in
        // front tells it from the other.
        let prompt = (!in_front)
            .then(|| self.agent_prompt(pane))
            .flatten()
            .unwrap_or_else(full);
        let line = container(space())
            .width(Fill)
            .height(SIDE_LINE)
            .style(move |theme| {
                let scheme = ui::Scheme::of(theme);
                container::Style::from(if in_front {
                    scheme.primary
                } else {
                    scheme.outline_variant
                })
            });
        iced::widget::column![line, layers.push(prompt)].into()
    }

    /// Motion is on only when both the settings and the system allow it.
    fn apply_motion(&self) {
        ui::motion::set_reduced(!self.settings.animations || !self.system_animations);
    }

    fn reset_storage_drafts(&mut self) {
        for storage in Storage::ALL {
            self.storage_drafts[storage.index()] = shown_path(storage.path(&self.settings));
            self.storage_errors[storage.index()] = None;
        }
    }

    /// Keeps `storage` at `path` from now on, in the settings file too,
    /// once the place checks out; otherwise says why under its row.
    fn set_storage(&mut self, storage: Storage, path: PathBuf) {
        let path = prev_store::paths::expand_home(&path);
        let path = match storage {
            // A folder given for the bookmarks file gets the file inside it.
            Storage::Bookmarks if path.is_dir() => path.join("bookmarks.toml"),
            _ => path,
        };
        if let Err(problem) = check_storage(storage, &path) {
            self.storage_errors[storage.index()] = Some(problem);
            return;
        }
        match storage {
            Storage::Signatures => self.settings.signatures = path,
            Storage::Versions => self.settings.versions = path,
            Storage::Bookmarks => self.settings.bookmarks = path,
        }
        prev_store::paths::set_locations(self.settings.locations());
        self.save_settings();
        self.storage_errors[storage.index()] = None;
        self.reset_storage_drafts();
    }

    /// Where prev keeps its files. Each path can be typed, then applied
    /// with Enter or Apply, or chosen with the folder dialog.
    fn storage_view(&self) -> Element<'_, Message> {
        let mut rows = column![].spacing(12);
        for storage in Storage::ALL {
            let draft = &self.storage_drafts[storage.index()];
            let changed = *draft != shown_path(storage.path(&self.settings));
            let mut entry = prev::line![
                container(component::text_field(
                    storage.label(),
                    draft,
                    Backdrop::ContainerHigh,
                    move |input| {
                        input
                            .on_input(move |text| Message::StorageDraft(storage, text))
                            .on_submit(Message::StorageApply(storage))
                    },
                ))
                .width(Fill),
            ]
            .spacing(8)
            .align_y(Center);
            if changed {
                entry = entry.push(component::beside_field(
                    ui::button(Kind::Filled, prev::fl!("settings-storage-apply"))
                        .on_press(Message::StorageApply(storage)),
                ));
            }
            entry = entry.push(component::beside_field(
                ui::button(Kind::Tonal, prev::fl!("settings-storage-choose"))
                    .on_press(Message::StorageChoose(storage)),
            ));
            rows = rows.push(entry);
            if let Some(problem) = &self.storage_errors[storage.index()] {
                rows = rows.push(ui::aligned(
                    ui::styled(problem.as_str(), Type::BodySmall).style(style::error_text),
                ));
            }
        }
        let file = self
            .settings_path
            .as_deref()
            .map(shown_path)
            .unwrap_or_default();
        rows.push(
            ui::styled(
                prev::fl!("settings-storage-note", file = file),
                Type::BodySmall,
            )
            .style(style::on_surface_variant),
        )
        .into()
    }

    /// Settings as a dialog over window `id`. They apply to every window.
    /// The interface's language: the system's, or one prev has text for,
    /// each named in its own language.
    fn language_field(&self) -> Element<'_, Message> {
        let system = LanguageChoice {
            tag: SYSTEM_LANGUAGE.to_owned(),
            label: prev::fl!(
                "settings-language-system",
                language = prev::i18n::system_language_name()
            ),
        };
        let mut choices = vec![system];
        choices.extend(
            prev::i18n::languages()
                .iter()
                .map(|(tag, name)| LanguageChoice {
                    tag: tag.clone(),
                    label: name.clone(),
                }),
        );
        // A language prev no longer has shows as following the system.
        let selected = choices
            .iter()
            .find(|choice| choice.tag == self.settings.language)
            .unwrap_or(&choices[0])
            .clone();
        ui::dropdown::pick(choices, Some(selected), |choice: LanguageChoice| {
            Message::LanguageSelected(choice.tag)
        })
        .width(Fill)
        .into()
    }

    /// The language typed into text fields: the keyboard layout's, or one
    /// of the languages in `INPUT_LANGUAGES`, each named in itself.
    fn input_language_field(&self) -> Element<'_, Message> {
        let mut choices = vec![LanguageChoice {
            tag: SYSTEM_LANGUAGE.to_owned(),
            label: prev::fl!("settings-input-language-system"),
        }];
        choices.extend(INPUT_LANGUAGES.iter().map(|(tag, name)| LanguageChoice {
            tag: (*tag).to_owned(),
            label: (*name).to_owned(),
        }));
        let selected = choices
            .iter()
            .find(|choice| choice.tag == self.settings.input_language)
            .unwrap_or(&choices[0])
            .clone();
        ui::dropdown::pick(choices, Some(selected), |choice: LanguageChoice| {
            Message::InputLanguageSelected(choice.tag)
        })
        .width(Fill)
        .into()
    }

    /// How text is edited: the font and keys chosen in Settings.
    fn editing(&self) -> markdown::Editing {
        markdown::Editing {
            font: ui::source_editor::fonts::font(self.settings.editor_font.as_deref()),
            document: ui::source_editor::fonts::any_font(
                self.settings.document_font.as_deref(),
                ui::font::TEXT,
            ),
            vim: self.settings.vim_mode,
            share: self.settings.source_share,
        }
    }

    /// Gives every text window the editor settings.
    fn apply_editing(&mut self) {
        let editing = self.editing();
        for tab in self.tabs.values_mut() {
            if let Content::Document(Document {
                markdown: Some(document),
                ..
            }) = &mut tab.content
            {
                document.set_editing(editing.clone());
            }
        }
    }

    /// The raw text font: the system's fixed width font, or one of those installed.
    fn editor_font_field(&self) -> Element<'_, Message> {
        font_field(
            prev::fl!("settings-editor-font-system"),
            &self.editor_fonts,
            self.settings.editor_font.as_deref(),
            Message::EditorFontSelected,
        )
    }

    /// The Markdown font: prev's own, or any installed.
    fn document_font_field(&self) -> Element<'_, Message> {
        font_field(
            prev::fl!("settings-document-font-default"),
            &self.document_fonts,
            self.settings.document_font.as_deref(),
            Message::DocumentFontSelected,
        )
    }

    /// Sets the side empty text fields start on: the chosen input
    /// language's, else the keyboard layout's, else the interface's.
    fn apply_input_direction(&self) {
        let right_to_left = match self.settings.chosen_input_language() {
            Some(tag) => prev::i18n::is_right_to_left(tag),
            None => self.keyboard_rtl.unwrap_or_else(prev::i18n::right_to_left),
        };
        ui::dir::set_input_right_to_left(right_to_left);
    }

    /// The button that makes prev the system's default app, and how the
    /// last try went. Windows lets only the user choose, in its Settings.
    fn default_app_view(&self) -> Element<'_, Message> {
        let (note, button) = if cfg!(windows) {
            (
                prev::fl!("settings-default-app-note-windows"),
                prev::fl!("settings-default-app-button-windows"),
            )
        } else if cfg!(target_os = "macos") {
            (
                prev::fl!("settings-default-app-note-macos"),
                prev::fl!("settings-default-app-button"),
            )
        } else {
            (
                prev::fl!("settings-default-app-note"),
                prev::fl!("settings-default-app-button"),
            )
        };
        let summary = self.default_app_status.map(|status| {
            prev::fl!(
                "settings-default-app-status",
                set = status.set,
                total = status.total
            )
        });
        let mut action = row![].spacing(12).align_y(Center);
        if let (Some(status), Some(summary)) = (self.default_app_status, &summary) {
            action = action.push(component::tip(status_dot(status), summary.clone()));
        }
        action = action.push(ui::button(Kind::Tonal, button).on_press(Message::MakeDefaultApp));
        let mut rows = column![
            row![
                column![
                    ui::styled(prev::fl!("settings-default-app-label"), Type::BodyLarge),
                    ui::aligned(
                        ui::styled(note, Type::BodyMedium).style(style::on_surface_variant)
                    ),
                ]
                .spacing(2)
                .width(Fill),
                action,
            ]
            .spacing(16)
            .align_y(Center)
        ]
        .spacing(8);
        let problem = match &self.default_app {
            Some(Err(default_app::Failure::NoDesktopEntry)) => {
                Some(prev::fl!("settings-default-app-no-entry"))
            }
            Some(Err(default_app::Failure::NoBundle)) => {
                Some(prev::fl!("settings-default-app-no-bundle"))
            }
            Some(Err(default_app::Failure::Other(error))) => Some(prev::fl!(
                "settings-default-app-failed",
                error = error.as_str()
            )),
            _ => None,
        };
        if let Some(problem) = problem {
            rows = rows.push(ui::aligned(
                ui::styled(problem, Type::BodySmall).style(style::error_text),
            ));
        } else if let Some(summary) = summary {
            rows = rows.push(ui::aligned(
                ui::styled(summary, Type::BodySmall).style(style::on_surface_variant),
            ));
        }
        rows.into()
    }

    /// The switches that make prev ask before an agent's tool of each
    /// kind runs.
    fn ask_before_view(&self) -> Element<'_, Message> {
        let mut rows = column![ui::aligned(
            ui::styled(prev::fl!("settings-ask-before-note"), Type::BodyMedium)
                .style(style::on_surface_variant)
        )]
        .spacing(4);
        for kind in tools::Kind::ALL {
            let label = match kind {
                tools::Kind::Read => prev::fl!("settings-ask-reading"),
                tools::Kind::View => prev::fl!("settings-ask-viewing"),
                tools::Kind::Markup => prev::fl!("settings-ask-marking-up"),
                tools::Kind::Edit => prev::fl!("settings-ask-editing"),
                tools::Kind::Sign => prev::fl!("settings-ask-signing"),
                tools::Kind::Redact => prev::fl!("settings-ask-redacting"),
                tools::Kind::Export => prev::fl!("settings-ask-exporting"),
                tools::Kind::Print => prev::fl!("settings-ask-printing"),
            };
            rows = rows.push(
                row![
                    container(ui::styled(label, Type::BodyLarge)).width(Fill),
                    toggler(kind.asks(&self.settings.ask_before))
                        .on_toggle(move |asks| Message::AskBeforeToggled(kind, asks))
                        .size(28)
                        .style(style::switch),
                ]
                .spacing(16)
                .align_y(Center),
            );
        }
        rows.into()
    }

    /// The agents allowed to control prev, which Forget asks about again.
    fn allowed_agents_view(&self) -> Element<'_, Message> {
        if self.settings.allowed_agents.is_empty() {
            return space().into();
        }
        row![
            container(ui::aligned(
                ui::styled(
                    prev::fl!(
                        "settings-allowed-agents",
                        agents = self.settings.allowed_agents.join(", ")
                    ),
                    Type::BodyMedium
                )
                .style(style::on_surface_variant)
            ))
            .width(Fill),
            ui::button(Kind::Text, prev::fl!("settings-forget-agents"))
                .on_press(Message::ForgetAgents),
        ]
        .spacing(16)
        .align_y(Center)
        .into()
    }
}

/// A list of font families, with `default` first for no choice.
fn font_field<'a>(
    default: String,
    families: &[String],
    chosen: Option<&str>,
    picked: fn(String) -> Message,
) -> Element<'a, Message> {
    let mut choices = vec![LanguageChoice {
        tag: String::new(),
        label: default,
    }];
    choices.extend(families.iter().map(|family| LanguageChoice {
        tag: family.clone(),
        label: family.clone(),
    }));
    let chosen = chosen.unwrap_or_default();
    let selected = choices
        .iter()
        .find(|choice| choice.tag == chosen)
        .unwrap_or(&choices[0])
        .clone();
    ui::dropdown::pick(choices, Some(selected), move |choice: LanguageChoice| {
        picked(choice.tag)
    })
    .width(Fill)
    .into()
}

/// Reads again how many file types prev opens.
/// Reads the recent files away from the interface: one may be on a slow or missing drive.
fn load_recent() -> Task<Message> {
    Task::perform(
        prev::image::editor::spawn(|| recents::latest(RECENT_SHOWN)),
        |files| Message::RecentFiles(files.unwrap_or_default()),
    )
}

#[cfg(target_os = "macos")]
fn load_menu_recent() -> Task<Message> {
    let count = prev::menu_macos::recent_count();
    Task::perform(
        prev::image::editor::spawn(move || recents::latest(count)),
        |files| Message::MenuRecentFiles(files.unwrap_or_default()),
    )
}

fn refresh_default_app_status() -> Task<Message> {
    Task::perform(default_app::status(), Message::DefaultAppStatus)
}

/// A dot for how many file types prev opens: red for none, amber for
/// some, green for all. The same in every theme, as traffic lights are.
fn status_dot(status: default_app::Status) -> Element<'static, Message> {
    let color = if status.set == 0 {
        Color::from_rgb8(0xd9, 0x30, 0x25)
    } else if status.set < status.total {
        Color::from_rgb8(0xf2, 0xa9, 0x00)
    } else {
        Color::from_rgb8(0x1e, 0x8e, 0x3e)
    };
    container(iced::widget::space().width(12).height(12))
        .style(move |_: &Theme| container::Style {
            background: Some(color.into()),
            border: iced::border::rounded(6),
            ..container::Style::default()
        })
        .into()
}

/// Languages for the input language setting, named in themselves. The
/// setting only sets the side an empty field starts on, so any language
/// can be offered, not only those prev has text for.
const INPUT_LANGUAGES: &[(&str, &str)] = &[
    ("ar", "العربية"),
    ("bn", "বাংলা"),
    ("ca", "Català"),
    ("cs", "Čeština"),
    ("da", "Dansk"),
    ("de", "Deutsch"),
    ("el", "Ελληνικά"),
    ("en", "English"),
    ("es", "Español"),
    ("fa", "فارسی"),
    ("fi", "Suomi"),
    ("fr", "Français"),
    ("he", "עברית"),
    ("hi", "हिन्दी"),
    ("hu", "Magyar"),
    ("id", "Bahasa Indonesia"),
    ("it", "Italiano"),
    ("ja", "日本語"),
    ("ko", "한국어"),
    ("ms", "Bahasa Melayu"),
    ("nb", "Norsk bokmål"),
    ("nl", "Nederlands"),
    ("pl", "Polski"),
    ("ps", "پښتو"),
    ("pt", "Português"),
    ("ro", "Română"),
    ("ru", "Русский"),
    ("sv", "Svenska"),
    ("sw", "Kiswahili"),
    ("ta", "தமிழ்"),
    ("th", "ไทย"),
    ("tr", "Türkçe"),
    ("uk", "Українська"),
    ("ur", "اردو"),
    ("vi", "Tiếng Việt"),
    ("yi", "ייִדיש"),
    ("zh", "中文"),
];

/// An entry of a Settings list: a language, or the editor's font.
#[derive(Debug, Clone, PartialEq, Eq)]
struct LanguageChoice {
    tag: String,
    label: String,
}

impl std::fmt::Display for LanguageChoice {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.label)
    }
}

/// Ends the app, stopping the clipboard worker first.
fn quit<T>() -> Task<T> {
    prev::dnd::shutdown_clipboard();
    iced::exit()
}

/// Colors offered for the scheme when the system accent is not used,
/// prev's blue first.
const ACCENT_SWATCHES: [Color; 11] = [
    ui::scheme::DEFAULT_SEED,
    Color::from_rgb8(0x00, 0x89, 0x7b),
    Color::from_rgb8(0x43, 0xa0, 0x47),
    Color::from_rgb8(0xf9, 0xa8, 0x25),
    Color::from_rgb8(0xf5, 0x7c, 0x00),
    Color::from_rgb8(0xe5, 0x39, 0x35),
    Color::from_rgb8(0xd8, 0x1b, 0x60),
    Color::from_rgb8(0x8e, 0x24, 0xaa),
    Color::from_rgb8(0x39, 0x49, 0xab),
    Color::from_rgb8(0x6d, 0x4c, 0x41),
    Color::from_rgb8(0x75, 0x75, 0x75),
];

/// The color picked in the settings, or prev's blue.
fn chosen_accent(settings: &Settings) -> Color {
    settings
        .accent_color
        .as_deref()
        .and_then(hex_to_color)
        .unwrap_or(ui::scheme::DEFAULT_SEED)
}

use ui::appearance::{color_to_hex, hex_to_color};

/// A round button that picks `color` for the scheme, ringed when chosen.
fn accent_swatch<'a>(color: Color, selected: bool) -> Element<'a, Message> {
    let dot = container(space().width(24).height(24)).style(move |theme: &Theme| {
        let scheme = ui::Scheme::of(theme);
        iced::widget::container::Style {
            background: Some(color.into()),
            border: iced::Border {
                color: if selected {
                    scheme.on_surface
                } else {
                    scheme.outline_variant
                },
                width: if selected { 3.0 } else { 1.0 },
                radius: ui::shape::FULL.into(),
            },
            ..Default::default()
        }
    });
    let hex = color_to_hex(color);
    component::tip(
        button::custom(Kind::Standard, dot)
            .size(button::Size::ExtraSmall)
            .width(36)
            .on_press(Message::AccentPicked(hex.clone())),
        hex,
    )
}

/// Reads the system's accent color, for the scheme's seed.
fn read_system_accent() -> Task<Message> {
    Task::perform(portal::accent_color(), Message::SystemAccent)
}

/// The seed color and whether the scheme is dark. With the system accent
/// on, the Omarchy theme's accent is the seed, else the system's own, else
/// prev's; in "Follow system" the Omarchy theme's own mode wins over the
/// system's.
fn theme_choice(
    settings: &Settings,
    omarchy: Option<&omarchy::Palette>,
    system_accent: Option<Color>,
    system_dark: bool,
) -> (Color, bool) {
    ui::appearance::choose(ui::appearance::Inputs {
        appearance: match settings.appearance {
            Appearance::System => ui::appearance::Appearance::System,
            Appearance::Light => ui::appearance::Appearance::Light,
            Appearance::Dark => ui::appearance::Appearance::Dark,
        },
        system_accent: settings.system_accent,
        omarchy,
        system_accent_color: system_accent,
        system_dark,
        chosen_accent: chosen_accent(settings),
    })
}

/// `content` with the close button in its top right corner, for a window
/// without a toolbar to end with it, where the window manager draws no
/// title bar.
fn with_close<'a>(id: window::Id, content: Element<'a, Message>) -> Element<'a, Message> {
    match prev::ui::close_window(Message::CloseRequested(id)) {
        Some(close) => stack![content, container(close).align_right(Fill).padding(8)].into(),
        None => content,
    }
}

/// The icon that stands for a kind of file.
fn kind_icon(kind: FileKind) -> Icon {
    match kind {
        FileKind::Pdf => Icon::PictureAsPdf,
        FileKind::Image(_) | FileKind::Svg => Icon::Image,
        FileKind::Markdown | FileKind::Text => Icon::Draft,
    }
}

/// The start page's list of recent files, opened from tab `id`.
fn recent_view(id: TabId, files: &[Recent]) -> Element<'_, Message> {
    let entry = |file: &Recent| {
        let glyph = kind_icon(file.kind);
        let name = file.path.file_name().unwrap_or_default();
        let folder = file.path.parent().unwrap_or(Path::new(""));
        let folder = prev_store::paths::abbreviate_home(folder);
        let line = |line: String, role: Type| ui::styled(line, role).wrapping(text::Wrapping::None);
        let names = column![
            line(name.to_string_lossy().into_owned(), Type::BodyMedium),
            line(folder.display().to_string(), Type::BodySmall).style(style::on_surface_variant),
        ];
        button::custom(
            Kind::Row,
            row![
                icon::icon(glyph, 24),
                container(names).width(Fill).clip(true)
            ]
            .spacing(12)
            .align_y(Center),
        )
        .shape(button::Shape::Square)
        .height(RECENT_ROW_HEIGHT)
        .width(Fill)
        .on_press(Message::OpenRecent(id, file.path.clone()))
        .into()
    };
    let heading = row![
        ui::styled(prev::fl!("app-recent"), Type::TitleSmall),
        space::horizontal(),
        ui::button(Kind::Text, prev::fl!("app-recent-clear")).on_press(Message::ClearRecent),
    ]
    .align_y(Center);
    column![
        heading,
        iced::widget::scrollable(prev::ui::dir::column(files.iter().map(entry))),
    ]
    .max_width(480)
    .into()
}

/// The start page in tab `id`; `window` is the one it closes with its own
/// button, unless the tabs over it have one.
fn start_view(id: TabId, window: Option<window::Id>, recent: &[Recent]) -> Element<'_, Message> {
    let hints = [Action::Open, Action::Settings]
        .into_iter()
        .filter_map(|action| Some((action, shortcuts::label(action)?)))
        .map(|(action, label)| {
            row![
                ui::styled(action_name(action), Type::BodyMedium).style(style::on_surface_variant),
                ui::styled(label, Type::LabelLarge),
            ]
            .spacing(8)
            .into()
        });
    let welcome = if recent.is_empty() {
        column![
            icon::filled(Icon::Draft, 64).style(style::primary_text),
            ui::styled("prev", Type::DisplaySmall),
            ui::styled(prev::fl!("app-start-hint"), Type::BodyLarge)
                .style(style::on_surface_variant),
            ui::with_icon(Kind::Filled, Icon::FolderOpen, prev::fl!("app-start-open"))
                .size(button::Size::Medium)
                .on_press(Message::Perform(id, Action::Open)),
            row(hints).spacing(24),
        ]
    } else {
        column![
            ui::styled("prev", Type::DisplaySmall),
            ui::styled(prev::fl!("app-start-hint"), Type::BodyLarge)
                .style(style::on_surface_variant),
            ui::with_icon(Kind::Filled, Icon::FolderOpen, prev::fl!("app-start-open"))
                .size(button::Size::Medium)
                .on_press(Message::Perform(id, Action::Open)),
            recent_view(id, recent),
        ]
    };
    let content = container(welcome.spacing(16).align_x(Center))
        .center(Fill)
        .padding(24)
        .style(style::surface);
    let settings = component::tool(
        Icon::Settings,
        action_name(Action::Settings),
        Some(Message::Perform(id, Action::Settings)),
    );
    let close = window.and_then(|id| prev::ui::close_window(Message::CloseRequested(id)));
    let corner = std::iter::once(settings).chain(close);
    stack![content, container(row(corner)).align_right(Fill).padding(8)].into()
}

fn document_view(document: &Document) -> Element<'_, Message> {
    let status = match &document.kind {
        Ok(Some(kind)) => prev::fl!("app-viewer-missing", kind = kind_name(*kind)),
        Ok(None) => prev::fl!("app-cannot-open"),
        Err(error) => prev::fl!("app-cannot-read", error = error.to_string()),
    };
    let name = document.path.file_name().map_or_else(
        || document.path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    container(component::empty_state(Icon::BrokenImage, name, status))
        .style(style::surface)
        .into()
}

fn drop_highlight<'a>() -> Element<'a, Message> {
    container(space())
        .width(Fill)
        .height(Fill)
        .style(style::drop_target)
        .into()
}

/// Asks for the monitor's size, to shrink a new window that would not fit
/// it. Linux compositors place and size windows themselves.
#[cfg(not(target_os = "linux"))]
fn fit_to_monitor(id: window::Id) -> Task<Message> {
    window::monitor_size(id).map(move |size| Message::MonitorSize(id, size))
}

#[cfg(target_os = "linux")]
fn fit_to_monitor(_id: window::Id) -> Task<Message> {
    Task::none()
}

/// How prev's windows open.
fn window_settings(size: Size) -> window::Settings {
    window::Settings {
        size,
        platform_specific: platform_settings(),
        // Windows with markup that would be lost ask first.
        exit_on_close_request: false,
        icon: window_icon(),
        ..window::Settings::default()
    }
}

/// On Linux, the app id desktops match windows and launchers by.
#[cfg(target_os = "linux")]
fn platform_settings() -> PlatformSpecific {
    PlatformSpecific {
        application_id: app_id(),
        ..PlatformSpecific::default()
    }
}

/// On Windows, prev's own OLE drop target takes drops instead of winit's.
#[cfg(windows)]
fn platform_settings() -> PlatformSpecific {
    PlatformSpecific {
        drag_and_drop: false,
        ..PlatformSpecific::default()
    }
}

/// On macOS, the title bar is transparent over prev's own chrome, which
/// runs up behind it; see `title_bar`.
#[cfg(target_os = "macos")]
fn platform_settings() -> PlatformSpecific {
    PlatformSpecific {
        titlebar_transparent: true,
        fullsize_content_view: true,
        ..PlatformSpecific::default()
    }
}

#[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
fn platform_settings() -> PlatformSpecific {
    PlatformSpecific::default()
}

/// The window's `wl_surface` pointer on Wayland, or its HWND on Windows:
/// what drag events name the window by.
fn wayland_surface(window: &dyn window::Window) -> Option<usize> {
    match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::Wayland(handle) => Some(handle.surface.as_ptr() as usize),
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get() as usize),
        RawWindowHandle::AppKit(handle) => Some(handle.ns_view.as_ptr() as usize),
        _ => None,
    }
}

fn action_name(action: Action) -> String {
    match action {
        Action::Open => prev::fl!("action-open"),
        Action::Settings => prev::fl!("action-settings"),
        _ => String::new(),
    }
}

fn kind_name(kind: FileKind) -> String {
    match kind {
        FileKind::Pdf => prev::fl!("app-kind-pdf"),
        FileKind::Image(format) => {
            prev::fl!("app-kind-image", format = prev::i18n::format_name(format))
        }
        FileKind::Svg => prev::fl!("app-kind-svg"),
        FileKind::Markdown => prev::fl!("app-kind-markdown"),
        FileKind::Text => prev::fl!("app-kind-text"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn omarchy_dark() -> omarchy::Palette {
        let rgb = |red, green, blue| omarchy::Rgb { red, green, blue };
        omarchy::Palette {
            name: "hackerman".into(),
            mode: omarchy::Mode::Dark,
            background: rgb(0, 0, 0),
            foreground: rgb(255, 255, 255),
            accent: rgb(0x82, 0xfb, 0x9c),
            success: rgb(0, 255, 0),
            warning: rgb(255, 255, 0),
            danger: rgb(255, 0, 0),
        }
    }

    fn choice(
        appearance: Appearance,
        system_accent: bool,
        omarchy: Option<&omarchy::Palette>,
        system_dark: bool,
    ) -> (Color, bool) {
        theme_choice(
            &Settings {
                appearance,
                system_accent,
                ..Settings::default()
            },
            omarchy,
            None,
            system_dark,
        )
    }

    #[test]
    fn follows_system_without_omarchy() {
        assert_eq!(
            choice(Appearance::System, true, None, true),
            (ui::scheme::DEFAULT_SEED, true)
        );
        assert_eq!(
            choice(Appearance::Light, true, None, true),
            (ui::scheme::DEFAULT_SEED, false)
        );
    }

    #[test]
    fn omarchy_accent_seeds_the_scheme() {
        let omarchy = omarchy_dark();
        let accent = Color::from_rgb8(0x82, 0xfb, 0x9c);
        assert_eq!(
            choice(Appearance::System, true, Some(&omarchy), false),
            (accent, true),
            "the Omarchy mode wins when following the system"
        );
        assert_eq!(
            choice(Appearance::Light, true, Some(&omarchy), true),
            (accent, false)
        );
    }

    #[test]
    fn system_accent_seeds_the_scheme_without_omarchy() {
        let accent = Color::from_rgb8(0x00, 0x78, 0xd4);
        let with = |on: bool, omarchy: Option<&omarchy::Palette>| {
            theme_choice(
                &Settings {
                    system_accent: on,
                    ..Settings::default()
                },
                omarchy,
                Some(accent),
                false,
            )
            .0
        };
        assert_eq!(with(true, None), accent);
        assert_eq!(with(false, None), ui::scheme::DEFAULT_SEED);
        assert_eq!(
            with(true, Some(&omarchy_dark())),
            Color::from_rgb8(0x82, 0xfb, 0x9c),
            "the Omarchy accent comes first"
        );
    }

    #[test]
    fn picked_color_seeds_the_scheme_without_the_system_accent() {
        let red = Color::from_rgb8(0xe5, 0x39, 0x35);
        let settings = |system_accent: bool| Settings {
            system_accent,
            accent_color: Some("#E53935".into()),
            ..Settings::default()
        };
        let blue = Color::from_rgb8(0x00, 0x78, 0xd4);
        assert_eq!(
            theme_choice(&settings(false), None, Some(blue), false).0,
            red
        );
        assert_eq!(
            theme_choice(&settings(true), None, None, false).0,
            red,
            "no system accent"
        );
        assert_eq!(
            theme_choice(&settings(true), None, Some(blue), false).0,
            blue
        );
        assert_eq!(hex_to_color("#e53935"), Some(red));
        assert_eq!(color_to_hex(red), "#E53935");
        assert_eq!(hex_to_color("nope"), None);
    }

    #[test]
    fn omarchy_accent_can_be_turned_off() {
        let omarchy = omarchy_dark();
        assert_eq!(
            choice(Appearance::System, false, Some(&omarchy), false),
            (ui::scheme::DEFAULT_SEED, false)
        );
    }
}

#[cfg(test)]
mod storage_tests {
    use super::*;

    #[test]
    fn storage_paths_must_exist_and_be_writable() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("signatures");
        assert!(
            check_storage(Storage::Signatures, &folder).is_err(),
            "missing folder"
        );
        std::fs::create_dir(&folder).unwrap();
        assert!(check_storage(Storage::Signatures, &folder).is_ok());
        assert!(check_storage(Storage::Signatures, std::path::Path::new("relative")).is_err());
        let file = dir.path().join("note.txt");
        std::fs::write(&file, b"").unwrap();
        assert!(check_storage(Storage::Versions, &file).is_err(), "a file");
        // Bookmarks are a file in an existing folder, new or not.
        assert!(check_storage(Storage::Bookmarks, &folder.join("bookmarks.toml")).is_ok());
        assert!(
            check_storage(Storage::Bookmarks, &folder).is_err(),
            "a folder"
        );
        assert!(
            check_storage(
                Storage::Bookmarks,
                &dir.path().join("missing/bookmarks.toml")
            )
            .is_err()
        );
        assert!(
            check_storage(Storage::Signatures, std::path::Path::new("/proc/prev-test")).is_err()
        );
        // Nothing is left behind by the write test.
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0);
    }
}
