//! A window rendering a Markdown file, reloading when it changes; other text files open in its editor.

mod block;
mod code;
mod ends;
mod find;
mod framed;
mod inline;
mod leaf;
mod rule;
mod source;
mod table;
mod touch;

pub use touch::TouchMessage;

pub use source::Editing;

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use iced::futures::channel::{mpsc, oneshot};
use iced::widget::image::Handle;
use iced::widget::text_editor::Position;
use iced::widget::{
    Id, column, container, image, markdown, operation, rich_text, scrollable, text, text_input,
};
use iced::{Center, Element, Fill, Padding, Task, Theme, padding};
use prev_store::versions::{Version, VersionStore};

use crate::filetype::{self, FileKind};
use crate::info;
use crate::shortcuts::Action;
use crate::ui::resize::{Drag, Width};
use crate::ui::source_editor::{self, Syntax};
use crate::ui::{self, Icon, Type, button, component, style};
use crate::{dialog, portal, print};

const POLL_INTERVAL: Duration = Duration::from_millis(700);
/// Widest the text runs at the normal size; it grows with the text.
const MAX_WIDTH: f32 = 860.0;
/// Text sizes to step through; `NORMAL_SIZE` is 100%.
const SIZES: &[f32] = &[10.0, 12.0, 14.0, 16.0, 18.0, 20.0, 24.0, 28.0, 32.0, 40.0];
const NORMAL_SIZE: usize = 3;
const SEARCH_WIDTH: f32 = 240.0;
/// Sizes a document exports at, as (choice id, pixels per point).
const PICTURE_SIZES: &[(&str, f32)] = &[("1", 1.0), ("2", 2.0)];
/// The longest side a picture may have; WebP allows no more.
const PICTURE_SIDE: f32 = 16383.0;
/// The id of the document's pictures, by which a printout finds them,
/// so as not to cut one across two pages.
const PICTURE: Id = Id::new("markdown-picture");
/// The most bytes of a text file drawn as one paragraph.
const RUN: usize = 2048;
/// The largest file only to read, as all of it is laid out at once.
const LARGEST_READ: u64 = 2 * 1024 * 1024;
/// The editor's text size against the document's.
const EDITOR_SCALE: f32 = 0.875;

/// What the window shows: Markdown, drawn, or other text, edited.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Markdown,
    Text,
}

#[derive(Debug, Clone)]
pub enum Message {
    /// The file's text, and how many saves had started before it was read.
    Loaded(u64, Result<String, String>),
    /// The document is scrolled this far down, from 0 to 1.
    Scrolled(f32),
    FileChanged,
    LinkClicked(String),
    ImageLoaded(String, Option<Picture>),
    /// Asks for the folder with the pictures the App Sandbox denies prev.
    AllowPictures,
    PicturesAllowed(Result<Option<PathBuf>, String>),
    UriOpened(Result<(), String>),
    DismissNotice,
    ZoomIn,
    ZoomOut,
    ActualSize,
    /// Lets the text fill the window instead of keeping to its reading
    /// width, or back.
    ToggleFullWidth,
    SearchChanged(String),
    NextMatch,
    PreviousMatch,
    /// How far to scroll to show the current match, if it is out of view.
    Reveal(Option<f32>),
    ToggleInspector,
    InspectorResized(Drag),
    /// The line between the source and the document moved, giving the source this share of the width.
    SourceSplit(f32),
    /// The line between the source and the document was let go.
    SourceSplitDone,
    /// Handled by the app, as in the other windows.
    ToggleFloatingBars,
    OpenSettings,
    /// The toolbar's open button; the app shows the file dialog.
    Open,
    /// The toolbar's full screen and close buttons, where the window
    /// manager draws no title bar; the app handles them.
    ToggleFullscreen,
    CloseWindow,
    /// Open or close the assistant panel, which the app keeps.
    ToggleAssistant,
    Settings,
    /// A message from the app's panel in this window's side, which the
    /// app takes back.
    Side(crate::ui::Outside),
    /// Exporting the document as a picture: the dialog and its choices,
    /// the save dialog, and the result.
    Export,
    ExportFormat(&'static str),
    ExportQuality(&'static str),
    ExportSize(&'static str),
    ExportCancel,
    ExportChoose,
    ExportTarget(Result<Option<PathBuf>, String>),
    Exported(Result<PathBuf, String>),
    /// Opens or closes the export button's menu.
    ExportMenu(bool),
    /// Opens or closes the menu of toolbar buttons that do not fit.
    Overflow(bool),
    /// Gives the file to another app; on a phone, whose app does it.
    Share,
    /// Prints the document, and the result.
    Print,
    PrintFinished(Result<(), String>),
    Source(source_editor::Message),
    /// Shows or hides the Markdown's source beside the document.
    ToggleSource,
    /// A pause after a change has passed: time to save, or to draw the document again.
    Tick,
    /// A save of the editor's revision finished.
    Saved(u64, Result<(), String>),
    /// The versions of the file kept for Revert To.
    Versions(Vec<Version>),
    Revert(Version),
    /// The file's text after a revert, or why it failed.
    Reverted(Result<String, String>),
    /// A drawing finished: its number, the editor's revision it drew, and the document unless it failed.
    Drawn(u64, u64, Arc<Mutex<Option<Drawing>>>),
    /// A press on a paragraph of the document: its place among the paragraphs, and where in its text.
    Press(usize, usize),
    /// A press in the document beside its paragraphs, which ends editing.
    PressOutside,
    /// What the paragraph being edited asks for, in the editing session given.
    Inline(u64, leaf::Edit),
    /// The format bar makes the paragraphs the selection takes in a heading, list, quote or code block, or takes it off.
    Reformat(u64, block::Format),
    /// The format bar's field for the selection's link address.
    Link(u64, LinkEdit),
    /// A drag from the paragraph being edited reached paragraph `index`, at this shown byte.
    Sweep(u64, usize, usize),
    /// A click on a horizontal rule or a picture, by its place among the paragraphs, which selects it.
    PickWhole(usize),
    /// The format bar makes the empty paragraph being edited a horizontal rule.
    Rule(u64),
    /// The format bar puts a table in place of the empty paragraph being edited.
    InsertTable(u64),
    /// A change from the bar of the table the caret is in.
    Table(u64, table::Edit),
    /// The format bar asks for a picture to put in place of the empty paragraph being edited.
    InsertPicture(u64),
    /// The picture bar asks for another file for the selected picture.
    ReplacePicture(u64),
    /// The file chosen for a new picture or, with `true`, for the selected one.
    PictureChosen(u64, bool, Result<Option<PathBuf>, String>),
    /// A change from the bar of the selected picture.
    Picture(u64, PictureEdit),
    /// A click on the box of the nth of the document's task list items, with how many it has.
    ToggleTask(usize, usize),
    /// What fingers do on a phone or tablet.
    Touch(TouchMessage),
}

/// What is done in the format bar's field for a link address.
#[derive(Debug, Clone)]
pub enum LinkEdit {
    Typed(String),
    Apply,
    Remove,
    Cancel,
}

/// What a restyle does to each part of a selection.
enum Restyle {
    Toggle(inline::Toggle),
    Plain,
    Link(Option<String>),
}

/// What the format bar shows for the selection.
#[derive(Debug, Clone)]
struct Formats {
    /// Which styles all of it has, where it can be restyled.
    styles: Option<[bool; 4]>,
    /// The link all of it goes to, where it can be linked.
    link: Option<Option<String>>,
    /// What holds each paragraph it takes in.
    kinds: Vec<block::Kind>,
    /// The address being typed for its link.
    linking: Option<String>,
    /// It offers to make the empty paragraph a horizontal rule.
    rule: bool,
}

/// What the bar of the selected picture does.
#[derive(Debug, Clone)]
pub enum PictureEdit {
    /// The description as typed so far.
    Describe(String),
    /// The description typed is applied.
    Described,
    /// The picture's file opens in a window of its own, to be edited there.
    Open,
}

/// What the bar of the selected picture shows.
#[derive(Debug, Clone)]
struct PictureBar {
    session: u64,
    /// The description, as written or as being typed.
    description: String,
    typing: bool,
    /// The picture is a file here, which can be opened.
    file: bool,
}

/// What the bar of the table the caret is in offers.
#[derive(Debug, Clone, Copy)]
struct TableBar {
    session: u64,
    /// The alignment of the caret's column.
    align: table::Align,
    /// The caret is in the header row, which stays first.
    header: bool,
}

/// A paragraph format on the bar, with its icon and its name.
type Block = (block::Format, Icon, fn() -> String);

/// The paragraph formats the bar offers, in its order.
const BLOCKS: [Block; 5] = [
    (
        block::Format::List(block::List::Bullet),
        Icon::FormatListBulleted,
        || crate::fl!("markdown-format-bullets"),
    ),
    (
        block::Format::List(block::List::Numbered),
        Icon::FormatListNumbered,
        || crate::fl!("markdown-format-numbers"),
    ),
    (
        block::Format::List(block::List::Task),
        Icon::Checklist,
        || crate::fl!("markdown-format-tasks"),
    ),
    (block::Format::Quote, Icon::FormatQuote, || {
        crate::fl!("markdown-format-quote")
    }),
    (block::Format::Code, Icon::CodeBlocks, || {
        crate::fl!("markdown-format-code-block")
    }),
];

/// A paragraph being edited in the document itself.
struct Inline {
    /// Its place among the document's paragraphs, as `inline::leaves` lists them.
    index: usize,
    leaf: inline::Leaf,
    /// The caret and the selection's other end, in the paragraph's text.
    caret: usize,
    anchor: Option<usize>,
    /// Where the caret goes once the paragraph is laid out, coming from the one above or below.
    arrive: Option<leaf::Arrive>,
    session: u64,
    /// The style the next typing takes, after Ctrl+B or the like with nothing selected.
    typing: Option<inline::Style>,
    /// The selection's other end when it reaches into another paragraph: that paragraph's place and the shown byte in it.
    reach: Option<(usize, usize)>,
    /// A press in the paragraph is being dragged, so the others say when the pointer is over them.
    dragging: bool,
    /// The address being typed in the format bar for the selection's link.
    linking: Option<String>,
    /// The description being typed in the bar of the selected picture.
    describing: Option<String>,
    /// A double-click on the empty paragraph asked for the format bar, with nothing selected.
    bar: bool,
}

impl Inline {
    fn selection(&self) -> std::ops::Range<usize> {
        let anchor = self.anchor.unwrap_or(self.caret);
        anchor.min(self.caret)..anchor.max(self.caret)
    }

    /// The first and last ends of a selection that reaches into other paragraphs, as paragraph and shown byte.
    fn ends(&self) -> Option<((usize, usize), (usize, usize))> {
        let (other, offset) = self.reach?;
        let anchor = self.anchor.unwrap_or(self.caret);
        Some(if other > self.index {
            ((self.index, anchor.min(self.caret)), (other, offset))
        } else {
            ((other, offset), (self.index, anchor.max(self.caret)))
        })
    }

    /// The part of paragraph `index`, `length` bytes long, that such a selection takes in, and whether it goes on past its end.
    fn part(&self, index: usize, length: usize) -> Option<(std::ops::Range<usize>, bool)> {
        let ((first, from), (last, to)) = self.ends()?;
        if index < first || index > last {
            return None;
        }
        let start = if index == first { from.min(length) } else { 0 };
        let end = if index == last {
            to.min(length)
        } else {
            length
        };
        Some((start..end.max(start), index != last))
    }
}

/// A text counted and parsed into a document, away from the editor.
#[derive(Debug, Clone)]
pub struct Drawing {
    items: Vec<markdown::Item>,
    counts: (usize, usize),
}

impl Drawing {
    fn of(text: &str, kind: Kind) -> Self {
        Self {
            items: if kind == Kind::Markdown {
                markdown::parse(text).collect()
            } else {
                Vec::new()
            },
            counts: counts(text),
        }
    }
}

/// The export choices, kept for the next export from the window.
#[derive(Debug, Clone)]
struct ExportChoice {
    format: String,
    quality: String,
    size: String,
    open: bool,
}

/// Changes the app applies on the window's behalf.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    OpenPath(PathBuf),
    /// Vim's `:q`: close the window, saving first.
    Close,
    /// The line between the source and the document was let go, leaving the source this share of the width.
    SourceShare(f32),
}

pub struct MarkdownWindow {
    path: PathBuf,
    kind: Kind,
    /// The file's text as last read.
    text: String,
    /// The text being edited: always for text files, for Markdown once its source has shown.
    source: Option<source::Source>,
    /// The source shows; a text file's always does.
    source_shown: bool,
    /// The file is only read: text is drawn rather than edited.
    reading: bool,
    editing: Editing,
    editor_id: Id,
    /// A timer is running for the next save or redraw.
    ticking: bool,
    /// The drawing of the edited text under way, if one is.
    drawing: Option<u64>,
    /// Counts the drawings started and the documents shown, so a stale drawing is dropped.
    drawings: u64,
    /// The editor's revision the document shows.
    drawn: u64,
    /// Versions of the file kept for Revert To, shown in the inspector.
    versions: Vec<Version>,
    items: Vec<markdown::Item>,
    /// Words and lines in the file, for the inspector.
    counts: (usize, usize),
    error: Option<String>,
    images: HashMap<String, Picture>,
    images_requested: std::collections::HashSet<String>,
    /// The pictures the App Sandbox denies prev, as nobody opened them.
    images_denied: std::collections::HashSet<String>,
    notice: Option<String>,
    writes: u64,
    effects: Vec<Effect>,
    watching: Arc<AtomicBool>,
    size: usize,
    query: String,
    current: Option<usize>,
    /// Matches found when the document was last drawn.
    found: Cell<usize>,
    highlights: code::Highlights,
    inspector: bool,
    inspector_width: Width,
    /// The source's share of the width beside the document, within limits that depend on the window's width.
    source_share: f32,
    /// The text fills the window rather than keeping to `MAX_WIDTH`.
    full_width: bool,
    /// Whether the app shows its assistant panel beside this window.
    assistant_shown: bool,
    /// Whether the window is full screen, for the toolbar's button.
    fullscreen: bool,
    window_buttons: bool,
    pointer_inside: bool,
    scroll_id: Id,
    /// How far down the document is scrolled, from 0 to 1.
    scrolled: f32,
    search_id: Id,
    /// The format bar's field for a link address.
    link_id: Id,
    export: Option<ExportChoice>,
    export_menu: bool,
    /// The menu of toolbar buttons that do not fit is open.
    overflow_open: bool,
    /// The toolbar last put the search bar in that menu.
    search_in_more: Cell<bool>,
    /// The document's height at the normal text size, measured when the
    /// export dialog opens, for the size it shows.
    export_height: f32,
    /// The theme the window was last drawn in, which pictures are drawn in.
    theme: RefCell<Option<Theme>>,
    /// Matches counted while drawing a picture, which has none marked.
    picture_found: Cell<usize>,
    /// The paragraph being edited in the document, if one is.
    inline: Option<Inline>,
    /// Counts the paragraphs edited, so what one asks for doesn't reach the next.
    sessions: u64,
    /// Escape just ended editing in the document, so the source doesn't take the keyboard.
    escaped: bool,
    /// On a phone or tablet.
    touch: Option<touch::Touch>,
}

impl Drop for MarkdownWindow {
    fn drop(&mut self) {
        self.watching.store(false, Ordering::Relaxed);
    }
}

/// Reads the file's text, if it is no larger than `largest` bytes.
fn read(path: PathBuf, largest: Option<u64>) -> oneshot::Receiver<Result<String, String>> {
    let (sender, receiver) = oneshot::channel();
    std::thread::spawn(move || {
        let too_large = largest.is_some_and(|largest| {
            std::fs::metadata(&path).is_ok_and(|metadata| metadata.len() > largest)
        });
        let result = if too_large {
            Err(crate::fl!("editor-too-large"))
        } else {
            crate::encoding::read(&path).map_err(|error| error.to_string())
        };
        let _ = sender.send(result);
    });
    receiver
}

/// Words and lines in `text`.
fn counts(text: &str) -> (usize, usize) {
    (text.split_whitespace().count(), text.lines().count())
}

fn file_signature(path: &Path) -> Option<(std::time::SystemTime, u64)> {
    let metadata = std::fs::metadata(path).ok()?;
    Some((metadata.modified().ok()?, metadata.len()))
}

/// Polls the file on a thread and yields when it changes, until `watching`
/// is cleared.
fn watch(path: PathBuf, watching: Arc<AtomicBool>) -> mpsc::UnboundedReceiver<()> {
    let (sender, receiver) = mpsc::unbounded();
    std::thread::Builder::new()
        .name("prev-markdown-watch".into())
        .spawn(move || {
            let mut last = file_signature(&path);
            while watching.load(Ordering::Relaxed) {
                std::thread::sleep(POLL_INTERVAL);
                let current = file_signature(&path);
                if current != last {
                    last = current;
                    if sender.unbounded_send(()).is_err() {
                        break;
                    }
                }
            }
        })
        .expect("spawn markdown watcher");
    receiver
}

/// Image URLs anywhere in the document.
fn image_urls(items: &[markdown::Item], urls: &mut Vec<String>) {
    for item in items {
        match item {
            markdown::Item::Image { url, .. } => urls.push(url.clone()),
            markdown::Item::Quote(children) => image_urls(children, urls),
            markdown::Item::List { bullets, .. } => {
                for bullet in bullets {
                    let (markdown::Bullet::Point { items } | markdown::Bullet::Task { items, .. }) =
                        bullet;
                    image_urls(items, urls);
                }
            }
            _ => {}
        }
    }
}

/// Resolves a link or image reference against the document's folder.
/// Web and other scheme URLs return `None`.
fn local_target(document: &Path, reference: &str) -> Option<PathBuf> {
    let reference = reference.split('#').next()?;
    if reference.is_empty() {
        return None;
    }
    if let Some(path) = reference.strip_prefix("file://") {
        return Some(PathBuf::from(path));
    }
    if reference.contains("://") || reference.starts_with("mailto:") {
        return None;
    }
    let base = document.parent().unwrap_or(Path::new("."));
    Some(base.join(reference))
}

/// Where each horizontal rule, or with `picture` each picture, is written.
fn whole_ranges(markdown: &str, picture: bool) -> Vec<std::ops::Range<usize>> {
    if picture {
        block::pictures(markdown)
    } else {
        block::rules(markdown)
    }
}

/// How a document at `document` writes the address of the picture at `picked`: from the document's folder when the
/// two share one, with `/` between folders.
fn picture_address(document: &Path, picked: &Path) -> String {
    let folder = document.parent().unwrap_or(Path::new(""));
    let from: Vec<_> = folder.components().collect();
    let to: Vec<_> = picked.components().collect();
    let shared = from
        .iter()
        .zip(&to)
        .take_while(|(one, other)| one == other)
        .count();
    let named = |part: &std::path::Component| part.as_os_str().to_string_lossy().into_owned();
    // Only the root, or a drive, in common: the full path says it best.
    let rooted = to
        .iter()
        .take(shared)
        .all(|part| !matches!(part, std::path::Component::Normal(_)));
    if rooted && picked.is_absolute() {
        let mut written = String::new();
        for part in &to {
            match part {
                std::path::Component::RootDir => written.push('/'),
                std::path::Component::Prefix(prefix) => {
                    written.push_str(&prefix.as_os_str().to_string_lossy())
                }
                other => {
                    if !written.is_empty() && !written.ends_with('/') {
                        written.push('/');
                    }
                    written.push_str(&named(other));
                }
            }
        }
        return written;
    }
    let ups = (shared..from.len()).map(|_| "..".to_owned());
    let downs = to[shared..].iter().map(named);
    ups.chain(downs).collect::<Vec<_>>().join("/")
}

/// The web address a link with no scheme means when it starts with a host name, as in `example.com/page`.
pub fn web_address(reference: &str) -> Option<String> {
    if reference.contains("://") || reference.starts_with(['/', '.', '#', '~']) {
        return None;
    }
    let host = reference.split(['/', '?', '#']).next()?;
    let labels: Vec<&str> = host.split('.').collect();
    let named = labels.len() >= 2
        && labels.iter().all(|label| {
            !label.is_empty()
                && label
                    .chars()
                    .all(|letter| letter.is_alphanumeric() || letter == '-')
        })
        && labels.last().is_some_and(|ending| {
            ending.chars().count() >= 2 && ending.chars().all(char::is_alphabetic)
        });
    named.then(|| format!("https://{reference}"))
}

/// A picture in the document and the width it is drawn at, in pixels at
/// the normal text size.
#[derive(Debug, Clone)]
pub struct Picture {
    handle: Handle,
    width: f32,
}

/// Whether prev may not read the file, though it may be there.
fn denied(path: PathBuf) -> bool {
    std::fs::File::open(path)
        .is_err_and(|error| error.kind() == std::io::ErrorKind::PermissionDenied)
}

fn load_image(path: PathBuf) -> Option<Picture> {
    match filetype::detect_path(&path).ok()?? {
        FileKind::Image(format) => {
            let decoded = prev_image::decode::decode_file(&path, format).ok()?;
            let frame = decoded.frames.into_iter().next()?;
            Some(Picture {
                width: frame.width as f32,
                handle: Handle::from_rgba(frame.width, frame.height, frame.pixels),
            })
        }
        FileKind::Svg => {
            // Drawn twice as sharp as its own size, for high density screens.
            let svg = prev_image::svg::Svg::parse_file(&path).ok()?;
            let frame = svg.render(2.0).ok()?;
            Some(Picture {
                width: svg.size().0,
                handle: Handle::from_rgba(frame.width, frame.height, frame.pixels),
            })
        }
        _ => None,
    }
}

impl MarkdownWindow {
    /// The notice showing, if any.
    pub fn notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    /// Clears the notice if it is still `text`.
    pub fn dismiss_notice(&mut self, text: &str) {
        if self.notice.as_deref() == Some(text) {
            self.notice = None;
        }
    }

    /// Shows the assistant button pressed, or not.
    /// Whether the window shows a panel of its own on the right, which the
    /// app's assistant would otherwise share the side with.
    pub fn has_side_panel(&self) -> bool {
        self.inspector
    }

    pub fn set_assistant_shown(&mut self, shown: bool) {
        self.assistant_shown = shown;
        // One panel at a time on the right: the assistant takes the
        // inspector's place.
        if shown {
            self.inspector = false;
        }
    }

    /// Whether the document can scroll along with another: a text file is
    /// in an editor, which scrolls by itself.
    pub fn scrolls(&self) -> bool {
        self.kind == Kind::Markdown && self.error.is_none()
    }

    /// How far down the document is scrolled, from 0 to 1.
    pub fn reading(&self) -> Option<f32> {
        Some(self.scrolled)
    }

    /// Scrolls to `part` of the document, along with one beside it.
    pub fn read_at(&mut self, part: f32) -> Task<Message> {
        operation::snap_to(
            self.scroll_id.clone(),
            scrollable::RelativeOffset {
                x: 0.0,
                y: part.clamp(0.0, 1.0),
            },
        )
    }

    /// Shows the full screen button as the window is.
    pub fn set_fullscreen(&mut self, fullscreen: bool) {
        self.fullscreen = fullscreen;
    }

    /// Whether the toolbar ends with the window's buttons where the
    /// desktop draws none: not while tabs over it have them.
    pub fn set_window_buttons(&mut self, shown: bool) {
        self.window_buttons = shown;
    }

    pub fn inspector_shown(&self) -> bool {
        self.inspector
    }

    /// The words and lines in the file.
    pub fn counts(&self) -> (usize, usize) {
        self.counts
    }

    pub fn open(path: PathBuf, kind: Kind, editing: Editing) -> (Self, Task<Message>) {
        Self::start(path, kind, editing, false)
    }

    /// As `open`, but the file is only read. `reading_view` shows it.
    pub fn open_to_read(path: PathBuf, kind: Kind, editing: Editing) -> (Self, Task<Message>) {
        Self::start(path, kind, editing, true)
    }

    fn start(path: PathBuf, kind: Kind, editing: Editing, reading: bool) -> (Self, Task<Message>) {
        let watching = Arc::new(AtomicBool::new(true));
        let source_share = if editing.share.is_finite() {
            editing.share.clamp(0.0, 1.0)
        } else {
            0.5
        };
        let window = Self {
            path: path.clone(),
            kind,
            text: String::new(),
            source: None,
            source_shown: kind == Kind::Text && !reading,
            reading,
            editing,
            editor_id: Id::unique(),
            ticking: false,
            drawing: None,
            drawings: 0,
            drawn: 0,
            versions: Vec::new(),
            items: Vec::new(),
            counts: (0, 0),
            error: None,
            images: HashMap::new(),
            images_requested: Default::default(),
            images_denied: Default::default(),
            notice: None,
            writes: 0,
            effects: Vec::new(),
            watching: Arc::clone(&watching),
            size: NORMAL_SIZE,
            query: String::new(),
            current: None,
            found: Cell::new(0),
            highlights: code::Highlights::default(),
            inspector: false,
            inspector_width: component::SIDE_SHEET_RESIZE,
            source_share,
            full_width: false,
            assistant_shown: false,
            fullscreen: false,
            window_buttons: true,
            pointer_inside: true,
            scroll_id: Id::unique(),
            scrolled: 0.0,
            search_id: Id::unique(),
            link_id: Id::unique(),
            export: None,
            export_menu: false,
            overflow_open: false,
            search_in_more: Cell::new(false),
            export_height: 0.0,
            theme: RefCell::new(None),
            picture_found: Cell::new(0),
            inline: None,
            sessions: 0,
            escaped: false,
            touch: None,
        };
        let load = window.load();
        let changes = Task::run(watch(path, watching), |()| Message::FileChanged);
        (window, Task::batch([load, changes]))
    }

    /// Edits the text in a window opened to read, or goes back to reading it.
    fn edit_reading(&mut self, edit: bool) -> Task<Message> {
        if edit == self.source_shown || self.error.is_some() {
            return Task::none();
        }
        self.toggle_source()
    }

    pub fn is_editing(&self) -> bool {
        self.source_shown
    }

    /// Whether the file was read, so its text can be edited.
    fn is_readable(&self) -> bool {
        self.error.is_none()
    }

    /// Whether there is an edit to undo, or with `redo` one to do again.
    fn can_undo(&self, redo: bool) -> bool {
        self.source.as_ref().is_some_and(|source| {
            if redo {
                source.editor.can_redo()
            } else {
                source.editor.can_undo()
            }
        })
    }

    /// Shows the text a size larger or smaller, the same part of it in view.
    fn zoom_reading(&mut self, closer: bool) -> Task<Message> {
        let zoom = self.update(if closer {
            Message::ZoomIn
        } else {
            Message::ZoomOut
        });
        let place = scrollable::RelativeOffset {
            x: 0.0,
            y: self.scrolled,
        };
        Task::batch([zoom, operation::snap_to(self.scroll_id.clone(), place)])
    }

    fn load(&self) -> Task<Message> {
        let largest = if self.reading {
            Some(LARGEST_READ)
        } else {
            (self.kind == Kind::Text).then_some(source::LARGEST)
        };
        let saves = self.source.as_ref().map_or(0, source::Source::saves);
        Task::perform(read(self.path.clone(), largest), move |result| {
            let stopped = |_| Err(crate::fl!("markdown-reading-stopped"));
            Message::Loaded(saves, result.unwrap_or_else(stopped))
        })
    }

    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// The editor's font and keys, from Settings.
    pub fn set_editing(&mut self, editing: Editing) {
        if let Some(source) = &mut self.source {
            source.editor.set_vim(editing.vim);
        }
        self.editing = editing;
    }

    /// Starts saving edits not yet in the file, as the window closes.
    pub fn flush(&mut self) -> Option<Task<Message>> {
        self.source
            .as_ref()
            .is_some_and(source::Source::unsaved)
            .then(|| self.save())
    }

    /// Counts the times the file was written, for a file elsewhere that follows it.
    pub fn writes(&self) -> u64 {
        self.writes
    }

    pub fn is_unsaved(&self) -> bool {
        self.source.as_ref().is_some_and(source::Source::unsaved)
    }

    /// Saves edits not yet in the file before returning, as prev quits.
    pub fn flush_now(&mut self) {
        if !self.source.as_ref().is_some_and(source::Source::unsaved) {
            return;
        }
        let Some((text, revision, keep)) = self.start_save() else {
            return;
        };
        let Some(source) = &mut self.source else {
            return;
        };
        let result = source.writer.write(&self.path, &text, revision, keep);
        source.saved(revision, &result);
        self.writes += u64::from(result.is_ok());
    }

    /// Starts a save of the editor's text, without the empty paragraph Enter leaves for the caret.
    fn start_save(&mut self) -> Option<(String, u64, bool)> {
        let empty = self
            .inline
            .as_ref()
            .map(|inline| inline.leaf.clone())
            .filter(inline::Leaf::is_empty);
        let source = self.source.as_mut()?;
        let (mut text, revision, keep) = source.start_save();
        if let Some(change) = empty.and_then(|leaf| leaf.remove_empty(&text)) {
            text.replace_range(change.range, &change.text);
            source.written = Some(text.clone());
        }
        Some((text, revision, keep))
    }

    pub fn take_effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.effects)
    }

    pub fn set_pointer_inside(&mut self, inside: bool) {
        self.pointer_inside = inside;
    }

    fn zoom(&self) -> f32 {
        SIZES[self.size] / SIZES[NORMAL_SIZE]
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Loaded(saves, Ok(text)) => self.loaded(text, saves),
            Message::Loaded(_, Err(error)) => {
                self.error = Some(error);
                Task::none()
            }
            Message::FileChanged => self.load(),
            Message::Source(message) => {
                // Working in the source ends editing in the document.
                let stop = self.stop_inline();
                let Some(source) = &mut self.source else {
                    return stop;
                };
                if matches!(message, source_editor::Message::Vim(_)) {
                    source.said = None;
                }
                let events = source.editor.update(message);
                Task::batch([stop, self.edited(events)])
            }
            Message::Press(index, offset) => {
                let task = self.press(index, offset);
                if let Some(inline) = &mut self.inline {
                    inline.dragging = self.touch.is_none();
                }
                task
            }
            Message::Sweep(session, index, offset) => {
                let reach = self.swept(index, offset);
                if let Some(reach) = reach
                    && let Some(inline) = &mut self.inline
                    && inline.session == session
                    && inline.dragging
                    && index != inline.index
                {
                    inline.reach = Some(reach);
                }
                Task::none()
            }
            Message::PickWhole(index) => Task::batch([self.pick_whole(index), self.show_caret()]),
            Message::ToggleTask(nth, count) => self.toggle_task(nth, count),
            Message::Rule(session) => {
                if self.in_session(session) {
                    Task::batch([self.insert_rule(), self.show_caret()])
                } else {
                    Task::none()
                }
            }
            Message::InsertTable(session) => {
                if self.in_session(session) {
                    Task::batch([self.insert_table(), self.show_caret()])
                } else {
                    Task::none()
                }
            }
            Message::Touch(message) => self.touch_update(message),
            Message::Table(session, edit) => {
                if self.in_session(session) {
                    Task::batch([self.edit_table(edit), self.show_caret()])
                } else {
                    Task::none()
                }
            }
            Message::InsertPicture(session) => self.choose_picture(session, false),
            Message::ReplacePicture(session) => self.choose_picture(session, true),
            Message::PictureChosen(session, replace, chosen) => {
                if !self.in_session(session) {
                    return Task::none();
                }
                match chosen {
                    Ok(Some(path)) if replace => {
                        let address = picture_address(&self.path, &path);
                        self.rewrite_picture(move |picture| picture.address = address)
                    }
                    Ok(Some(path)) => Task::batch([self.insert_picture(&path), self.show_caret()]),
                    Ok(None) => Task::none(),
                    Err(error) => {
                        self.notice = Some(error);
                        Task::none()
                    }
                }
            }
            Message::Picture(session, edit) => {
                if self.in_session(session) {
                    self.picture_edit(edit)
                } else {
                    Task::none()
                }
            }
            Message::Scrolled(part) => {
                self.scrolled = part;
                Task::none()
            }
            Message::PressOutside if self.touch.is_some() => self.touch_beside(),
            Message::PressOutside => self.stop_inline(),
            Message::Inline(session, edit) => {
                if self.in_session(session) {
                    Task::batch([self.inline_edit(edit), self.show_caret()])
                } else {
                    Task::none()
                }
            }
            Message::Reformat(session, format) => {
                if self.in_session(session) {
                    Task::batch([self.reformat(format), self.show_caret()])
                } else {
                    Task::none()
                }
            }
            Message::Link(session, edit) => {
                if self.in_session(session) {
                    self.link_edit(edit)
                } else {
                    Task::none()
                }
            }
            Message::ToggleSource => self.toggle_source(),
            Message::Drawn(drawing, revision, document) => {
                let document = document
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .take();
                self.drawn(drawing, revision, document)
            }
            Message::Tick => {
                self.ticking = false;
                let mut tasks = vec![self.load_pictures_if_due()];
                if self.source.as_ref().is_some_and(source::Source::save_due) {
                    tasks.push(self.save());
                }
                tasks.push(self.schedule());
                Task::batch(tasks)
            }
            Message::Saved(revision, result) => {
                if let Some(source) = &mut self.source {
                    source.saved(revision, &result);
                }
                let saved = result.is_ok();
                match result {
                    Ok(()) => self.writes += 1,
                    Err(error) => self.notice = Some(error),
                }
                let early = saved
                    && self
                        .source
                        .as_mut()
                        .is_some_and(source::Source::take_read_early);
                let again = if early { self.load() } else { Task::none() };
                Task::batch([again, self.load_versions(), self.schedule()])
            }
            Message::Versions(versions) => {
                self.versions = versions;
                Task::none()
            }
            Message::Revert(version) => self.revert(version),
            Message::Reverted(Ok(text)) => {
                if let Some(source) = &mut self.source {
                    source.reload(&text);
                    source.written = Some(text.clone());
                    // The text replaced is kept as a version too.
                    source.kept = true;
                }
                let task = self.show(&text, true);
                self.resync();
                self.text = text;
                Task::batch([task, self.load_versions()])
            }
            Message::Reverted(Err(error)) => {
                self.notice = Some(error);
                Task::none()
            }
            Message::ImageLoaded(url, picture) => {
                match picture {
                    Some(picture) => {
                        self.images_denied.remove(&url);
                        self.images.insert(url, picture);
                    }
                    None => {
                        self.images.remove(&url);
                        if prev_store::sandbox::active()
                            && local_target(&self.path, &url).is_some_and(denied)
                        {
                            self.images_denied.insert(url);
                        }
                    }
                }
                Task::none()
            }
            Message::AllowPictures => Task::perform(
                crate::dialog::choose_folder(
                    crate::fl!("markdown-pictures-allow"),
                    self.path.parent().map(Path::to_path_buf),
                ),
                Message::PicturesAllowed,
            ),
            Message::PicturesAllowed(chosen) => {
                match chosen {
                    Ok(Some(folder)) => {
                        prev_store::sandbox::keep_folder(&folder);
                        for url in self.images_denied.drain() {
                            self.images_requested.remove(&url);
                        }
                        return self.request_pictures();
                    }
                    Ok(None) => {}
                    Err(error) => self.notice = Some(error),
                }
                Task::none()
            }
            Message::LinkClicked(url) => {
                let local = local_target(&self.path, &url);
                // A link such as `example.com` is a file only when there is one.
                let web =
                    web_address(&url).filter(|_| local.as_ref().is_none_or(|path| !path.exists()));
                match (local, web) {
                    (_, Some(web)) => Task::perform(portal::open_uri(web), Message::UriOpened),
                    (Some(path), None) => {
                        self.effects.push(Effect::OpenPath(path));
                        Task::none()
                    }
                    (None, None) if url.starts_with('#') => Task::none(),
                    (None, None) => Task::perform(portal::open_uri(url), Message::UriOpened),
                }
            }
            Message::DismissNotice => {
                self.notice = None;
                Task::none()
            }
            Message::UriOpened(result) => {
                self.notice = result.err();
                Task::none()
            }
            Message::ZoomIn => {
                self.size = (self.size + 1).min(SIZES.len() - 1);
                self.reveal()
            }
            Message::ZoomOut => {
                self.size = self.size.saturating_sub(1);
                self.reveal()
            }
            Message::ToggleFullWidth => {
                self.full_width = !self.full_width;
                Task::none()
            }
            Message::ActualSize => {
                self.size = NORMAL_SIZE;
                self.reveal()
            }
            Message::SearchChanged(query) => {
                if self.source_shown
                    && let Some(source) = &mut self.source
                {
                    self.current = source.match_from_cursor(&query);
                    if let Some(current) = self.current {
                        source.select_match(&query, current);
                    }
                    self.found.set(source.matches(&query).len());
                    self.query = query;
                    return Task::none();
                }
                self.current = (!query.trim().is_empty()).then_some(0);
                self.query = query;
                self.reveal()
            }
            Message::NextMatch => self.step_match(1),
            Message::PreviousMatch => self.step_match(-1),
            Message::Reveal(Some(y)) => operation::scroll_to(
                self.scroll_id.clone(),
                scrollable::AbsoluteOffset { x: 0.0, y },
            ),
            Message::Reveal(None) => Task::none(),
            Message::ToggleInspector => {
                self.inspector = !self.inspector;
                self.load_versions()
            }
            Message::InspectorResized(drag) => {
                self.inspector_width.drag_left_edge(drag);
                Task::none()
            }
            Message::SourceSplit(share) => {
                self.source_share = share;
                Task::none()
            }
            Message::SourceSplitDone => {
                self.effects.push(Effect::SourceShare(self.source_share));
                Task::none()
            }
            Message::ToggleFloatingBars
            | Message::OpenSettings
            | Message::Share
            | Message::Open
            | Message::ToggleFullscreen
            | Message::CloseWindow
            | Message::ToggleAssistant
            | Message::Settings
            | Message::Side(_) => Task::none(),
            Message::Export => {
                if self.items.is_empty() {
                    return Task::none();
                }
                self.export_height = self.measure().unwrap_or(0.0);
                let choice = self.export.get_or_insert_with(|| ExportChoice {
                    format: "png".to_owned(),
                    quality: crate::image::editor::DEFAULT_QUALITY_CHOICE.to_owned(),
                    size: PICTURE_SIZES[1].0.to_owned(),
                    open: false,
                });
                choice.open = true;
                Task::none()
            }
            Message::ExportFormat(format) => {
                if let Some(choice) = &mut self.export {
                    choice.format = format.to_owned();
                }
                Task::none()
            }
            Message::ExportQuality(quality) => {
                if let Some(choice) = &mut self.export {
                    choice.quality = quality.to_owned();
                }
                Task::none()
            }
            Message::ExportSize(size) => {
                if let Some(choice) = &mut self.export {
                    choice.size = size.to_owned();
                }
                Task::none()
            }
            Message::ExportCancel => {
                if let Some(choice) = &mut self.export {
                    choice.open = false;
                }
                Task::none()
            }
            Message::ExportChoose => {
                let Some(choice) = &mut self.export else {
                    return Task::none();
                };
                choice.open = false;
                let name = crate::image::editor::export_name(&self.path, &choice.format);
                Task::perform(
                    dialog::save_file(crate::fl!("export-title"), name, None),
                    Message::ExportTarget,
                )
            }
            Message::ExportTarget(Ok(Some(target))) => self.export_to(target),
            Message::ExportTarget(Ok(None)) => Task::none(),
            Message::ExportTarget(Err(error)) => {
                self.notice = Some(crate::fl!(
                    "export-dialog-failed",
                    error = error.to_string()
                ));
                Task::none()
            }
            Message::Exported(result) => {
                self.notice = Some(match result {
                    Ok(path) if path.as_os_str().is_empty() => return Task::none(),
                    Ok(path) => crate::fl!("export-done", path = path.display().to_string()),
                    Err(error) => error,
                });
                Task::none()
            }
            Message::ExportMenu(open) => {
                self.export_menu = open;
                Task::none()
            }
            Message::Overflow(open) => {
                self.overflow_open = open;
                Task::none()
            }
            Message::Print => self.print(),
            Message::PrintFinished(result) => {
                if let Err(error) = result {
                    self.notice = Some(error);
                }
                Task::none()
            }
        }
    }

    /// Moves to the next or previous match, going round at the ends.
    fn step_match(&mut self, step: isize) -> Task<Message> {
        if self.source_shown
            && let Some(source) = &mut self.source
        {
            let found = source.matches(&self.query).len();
            self.found.set(found);
            if found == 0 {
                return Task::none();
            }
            let current = self.current.unwrap_or(0) as isize;
            let current = (current + step).rem_euclid(found as isize) as usize;
            self.current = Some(current);
            source.select_match(&self.query, current);
            return Task::none();
        }
        let found = self.found.get();
        if found == 0 {
            return Task::none();
        }
        let current = self.current.unwrap_or(0) as isize;
        self.current = Some((current + step).rem_euclid(found as isize) as usize);
        self.reveal()
    }

    /// The file's text, read at first or again after it changed.
    fn loaded(&mut self, text: String, saves: u64) -> Task<Message> {
        let mut focus = Task::none();
        match &mut self.source {
            Some(source) => {
                let own = source.written.as_deref() == Some(text.as_str());
                if own || text == source.editor.text() {
                    self.text = text;
                    return Task::none();
                }
                match source.is_early(saves) {
                    source::Early::No => {}
                    source::Early::ReadAgain => return self.load(),
                    source::Early::UntilSaved => return Task::none(),
                }
                if source.unsaved() {
                    // The edits win over a change made elsewhere, which is kept for Revert To.
                    source.kept = false;
                    self.notice = Some(crate::fl!("editor-changed-elsewhere"));
                    self.text = text;
                    return Task::none();
                }
                source.reload(&text);
                // The next save keeps the file as changed elsewhere.
                source.kept = false;
            }
            None if self.kind == Kind::Text && !self.reading => {
                self.source = Some(source::Source::new(&text, self.editing.vim));
                focus = operation::focus(self.editor_id.clone());
            }
            None => {}
        }
        let task = self.show(&text, true);
        self.resync();
        self.text = text;
        Task::batch([task, focus])
    }

    /// Draws and counts `text` here and now; `reload` loads its pictures again too.
    fn show(&mut self, text: &str, reload: bool) -> Task<Message> {
        self.put(Drawing::of(text, self.kind));
        // A drawing still under way is of an older text.
        self.drawings += 1;
        self.drawn = self
            .source
            .as_ref()
            .map_or(0, |source| source.editor.revision());
        if reload {
            self.highlights.clear();
            self.images_requested.clear();
        }
        self.request_pictures()
    }

    fn put(&mut self, drawing: Drawing) {
        self.items = drawing.items;
        self.counts = drawing.counts;
        self.error = None;
    }

    /// Loads the pictures the document names that were not asked for yet.
    fn request_pictures(&mut self) -> Task<Message> {
        let mut urls = Vec::new();
        image_urls(&self.items, &mut urls);
        Task::batch(urls.into_iter().map(|url| self.request_image(url)))
    }

    /// Brings the document, counts and matches up to the edited text now, and loads its pictures.
    fn catch_up(&mut self) -> Task<Message> {
        let Some(source) = &mut self.source else {
            return Task::none();
        };
        source.behind = false;
        let text = source.editor.text();
        self.show(&text, false)
    }

    /// Draws the edited text away from the editor, unless a drawing is under way or the document shows it.
    fn redraw(&mut self) -> Task<Message> {
        let Some(source) = &self.source else {
            return Task::none();
        };
        let revision = source.editor.revision();
        if self.drawing.is_some() || self.drawn == revision {
            return Task::none();
        }
        self.drawings += 1;
        let drawing = self.drawings;
        self.drawing = Some(drawing);
        let text = source.editor.text();
        let kind = self.kind;
        Task::perform(
            crate::image::editor::spawn(move || Drawing::of(&text, kind)),
            move |document| Message::Drawn(drawing, revision, Arc::new(Mutex::new(document.ok()))),
        )
    }

    /// Takes in a drawing, then redraws if the text changed meanwhile or loads pictures if typing paused.
    fn drawn(&mut self, drawing: u64, revision: u64, document: Option<Drawing>) -> Task<Message> {
        if self.drawing == Some(drawing) {
            self.drawing = None;
        }
        if drawing == self.drawings {
            // A failed drawing leaves the document as it was until the next change.
            if let Some(document) = document {
                self.put(document);
            }
            self.drawn = revision;
            self.resync();
            if let Some(source) = &mut self.source
                && self.source_shown
                && !self.query.is_empty()
            {
                self.found.set(source.matches(&self.query).len());
            }
        }
        Task::batch([self.redraw(), self.load_pictures_if_due()])
    }

    /// Loads the document's new pictures once the typing has paused and it shows the newest text.
    fn load_pictures_if_due(&mut self) -> Task<Message> {
        let due = self
            .source
            .as_ref()
            .is_some_and(|source| source.catch_up_due() && self.drawn == source.editor.revision());
        if !due {
            return Task::none();
        }
        if let Some(source) = &mut self.source {
            source.behind = false;
        }
        self.request_pictures()
    }

    /// Handles what an edit or key in the editor did.
    fn edited(&mut self, events: Vec<source_editor::Event>) -> Task<Message> {
        use source_editor::Event;
        let mut tasks = Vec::new();
        let mut changed = false;
        for event in events {
            match event {
                Event::Changed => {
                    changed = true;
                    if let Some(source) = &mut self.source {
                        source.changed();
                    }
                }
                Event::Write => tasks.push(self.save()),
                Event::Close | Event::WriteClose => self.effects.push(Effect::Close),
                Event::Unknown(command) => {
                    if let Some(source) = &mut self.source {
                        source.said = Some(crate::fl!("editor-vim-unknown", command = command));
                    }
                }
                Event::NotFound(text) => {
                    if let Some(source) = &mut self.source {
                        source.said = Some(crate::fl!("editor-vim-not-found", text = text));
                    }
                }
            }
        }
        if changed {
            tasks.push(self.redraw());
        }
        tasks.push(self.schedule());
        Task::batch(tasks)
    }

    /// Starts the timer for the next save or redraw, unless one runs.
    fn schedule(&mut self) -> Task<Message> {
        if self.ticking {
            return Task::none();
        }
        let Some(wait) = self.source.as_ref().and_then(source::Source::wait) else {
            return Task::none();
        };
        self.ticking = true;
        Task::perform(
            crate::image::editor::spawn(move || std::thread::sleep(wait)),
            |_| Message::Tick,
        )
    }

    /// Writes the edited text to the file, if it has changes.
    fn save(&mut self) -> Task<Message> {
        if !self.source.as_ref().is_some_and(source::Source::unsaved) {
            return Task::none();
        }
        let Some((text, revision, keep)) = self.start_save() else {
            return Task::none();
        };
        let Some(writer) = self.source.as_ref().map(|source| source.writer.clone()) else {
            return Task::none();
        };
        let path = self.path.clone();
        Task::perform(
            crate::image::editor::spawn(move || writer.write(&path, &text, revision, keep)),
            move |result| {
                Message::Saved(
                    revision,
                    result.unwrap_or_else(|_| Err(crate::fl!("editor-saving-stopped"))),
                )
            },
        )
    }

    /// Shows or hides the Markdown's source; hiding it saves and draws the edits at once.
    fn toggle_source(&mut self) -> Task<Message> {
        if self.kind == Kind::Text && !self.reading {
            return Task::none();
        }
        self.source_shown = !self.source_shown;
        // The search moves between the document and the source.
        self.query.clear();
        self.current = None;
        self.found.set(0);
        if self.source_shown {
            if self.source.is_none() {
                self.source = Some(source::Source::new(&self.text, self.editing.vim));
            }
            // A caret in the document keeps the keyboard.
            let focus = if self.inline.is_some() {
                Task::none()
            } else {
                operation::focus(self.editor_id.clone())
            };
            return Task::batch([focus, self.load_versions()]);
        }
        let save = self.save();
        Task::batch([save, self.catch_up()])
    }

    fn undo(&mut self, redo: bool) -> Task<Message> {
        let Some(source) = &mut self.source else {
            return Task::none();
        };
        let changed = if redo {
            source.editor.redo()
        } else {
            source.editor.undo()
        };
        if !changed {
            return Task::none();
        }
        source.changed();
        if self.inline.is_some() {
            // The paragraph being edited follows the editor's cursor.
            let markdown = source.editor.text();
            let at = offset_of(&markdown, source.editor.position());
            let task = self.show(&markdown, false);
            self.follow(&markdown, at, None);
            return Task::batch([task, self.schedule()]);
        }
        Task::batch([self.redraw(), self.schedule()])
    }

    /// Scrolls the caret of the paragraph being edited into view, when it is out of it.
    fn show_caret(&self) -> Task<Message> {
        if self.inline.is_none() {
            return Task::none();
        }
        let covered = match self.touch {
            Some(_) => 0.0,
            None => component::floating_room(true),
        };
        iced::advanced::widget::operate(leaf::ShowCaret::new(self.scroll_id.clone(), covered))
            .map(Message::Reveal)
    }

    /// The Markdown as edited, or else as read.
    fn markdown(&self) -> String {
        self.source
            .as_ref()
            .map_or_else(|| self.text.clone(), |source| source.editor.text())
    }

    /// The document shows an older text than the editor's.
    fn stale(&self) -> bool {
        self.source
            .as_ref()
            .is_some_and(|source| self.drawn != source.editor.revision())
    }

    /// Paragraph `index` of the document shown, or line of code, horizontal rule or picture.
    fn paragraph(&self, markdown: &str, index: usize) -> Option<inline::Leaf> {
        let leaves = inline::leaves(&self.items);
        let (text, place) = leaves.get(index)?;
        if let Some(text) = text {
            return Some(inline::Leaf::new(markdown, &text.sources(), *place));
        }
        let alike = |other: &&(Option<&markdown::Text>, inline::Place)| {
            other.1.whole && other.1.picture == place.picture
        };
        let nth = leaves[..index].iter().filter(alike).count();
        let written = whole_ranges(markdown, place.picture);
        // Where the editor's parse finds others than the drawing has, they can't be told apart.
        if written.len() != leaves.iter().filter(alike).count() {
            return None;
        }
        Some(inline::Leaf::whole(
            written.get(nth)?.clone(),
            place.picture,
        ))
    }

    /// The horizontal rule, or with `picture` the picture, written at Markdown byte `at`, with its place among the
    /// paragraphs.
    fn whole_at(&self, markdown: &str, at: usize, picture: bool) -> Option<(usize, inline::Leaf)> {
        let nth = whole_ranges(markdown, picture)
            .iter()
            .position(|range| range.start == at)?;
        let index = inline::leaves(&self.items)
            .iter()
            .enumerate()
            .filter(|(_, (_, place))| place.whole && place.picture == picture)
            .nth(nth)?
            .0;
        Some((index, self.paragraph(markdown, index)?))
    }

    /// The places among the paragraphs of the lines of the code block, or the cells of the table, that holds paragraph
    /// `index`: a drag from outside takes either whole, and one from inside stays in it.
    fn held(&self, markdown: &str, index: usize) -> Option<std::ops::RangeInclusive<usize>> {
        self.block_run(markdown, index, false)
            .or_else(|| self.block_run(markdown, index, true))
    }

    /// The places among the paragraphs of the code block's lines, or with `table` the table's cells, around `index`.
    fn block_run(
        &self,
        markdown: &str,
        index: usize,
        table: bool,
    ) -> Option<std::ops::RangeInclusive<usize>> {
        let leaves = inline::leaves(&self.items);
        let start = |index: usize| {
            let (text, place) = leaves.get(index)?;
            if (table && !place.table) || (!table && !place.code) {
                return None;
            }
            text.as_ref()?.range()
        };
        let at = start(index)?.start;
        let block = if table {
            block::table_at(markdown, at)?
        } else {
            block::code_block_at(markdown, at)?
        };
        let within = |index: usize| start(index).is_some_and(|line| block.contains(&line.start));
        let mut first = index;
        while first > 0 && within(first - 1) {
            first -= 1;
        }
        let mut last = index;
        while within(last + 1) {
            last += 1;
        }
        Some(first..=last)
    }

    /// Where a drag that reached paragraph `index` at `offset` ends, if it goes there: a code block or a table is taken
    /// whole from outside it, and a drag from inside one stays in it.
    fn swept(&self, index: usize, offset: usize) -> Option<(usize, usize)> {
        let inline = self.inline.as_ref()?;
        let markdown = self.markdown();
        if let Some(lines) = self.held(&markdown, inline.index) {
            return lines.contains(&index).then_some((index, offset));
        }
        let Some(lines) = self.held(&markdown, index) else {
            return Some((index, offset));
        };
        Some(if index > inline.index {
            let last = *lines.end();
            let length = self
                .paragraph(&markdown, last)
                .map_or(0, |leaf| leaf.text.len());
            (last, length)
        } else {
            (*lines.start(), 0)
        })
    }

    /// Where the rule, code block or table at selection end `index` is written, when it goes whole: a code block or a
    /// table only where the other end, `other`, is outside it.
    fn whole(&self, markdown: &str, index: usize, other: usize) -> Option<std::ops::Range<usize>> {
        let leaf = self.paragraph(markdown, index)?;
        if leaf.place.whole {
            return Some(leaf.bounds(markdown));
        }
        if !(leaf.place.code || leaf.place.table) || self.held(markdown, index)?.contains(&other) {
            return None;
        }
        let at = leaf.bounds(markdown).start;
        if leaf.place.table {
            block::table_at(markdown, at)
        } else {
            block::code_block_at(markdown, at)
        }
    }

    /// What replacing the selection from `first` to `last` in one table with `inserted` changes: the cells keep their
    /// places, emptied of what is selected, and `inserted` goes in the first.
    fn replaced_in_table(
        &self,
        markdown: &str,
        (first, from): (usize, usize),
        (last, to): (usize, usize),
        inserted: &str,
        typing: Option<&inline::Style>,
    ) -> Option<inline::Change> {
        let changes: Vec<inline::Change> = (first..=last)
            .filter_map(|index| {
                let leaf = self.paragraph(markdown, index)?;
                let length = if leaf.text == inline::EMPTY {
                    0
                } else {
                    leaf.text.len()
                };
                let start = if index == first { from.min(length) } else { 0 };
                let end = if index == last {
                    to.min(length)
                } else {
                    length
                };
                let (text, style) = if index == first {
                    (inserted, typing)
                } else {
                    ("", None)
                };
                if start >= end && text.is_empty() {
                    return None;
                }
                leaf.edit(markdown, start..end.max(start), text, style)
            })
            .collect();
        block::combine(markdown, &changes, 0)
    }

    /// Selects the horizontal rule or picture at `index` among the paragraphs, whole.
    fn pick_whole(&mut self, index: usize) -> Task<Message> {
        if self.kind != Kind::Markdown {
            return Task::none();
        }
        if self.source.is_none() {
            self.source = Some(source::Source::new(&self.text, self.editing.vim));
        }
        let task = if self
            .inline
            .as_ref()
            .is_some_and(|inline| inline.index == index)
        {
            Task::none()
        } else {
            self.enter(index, |_| 0, None)
        };
        if let Some(inline) = &mut self.inline
            && inline.leaf.place.whole
        {
            inline.reach = Some((inline.index, 0));
        }
        task
    }

    /// Checks or unchecks the `nth` of the document's `count` task list items, keeping the caret where it is.
    fn toggle_task(&mut self, nth: usize, count: usize) -> Task<Message> {
        if self.kind != Kind::Markdown {
            return Task::none();
        }
        if self.source.is_none() {
            self.source = Some(source::Source::new(&self.text, self.editing.vim));
        }
        let markdown = self.markdown();
        let tasks = block::tasks(&markdown);
        let Some((range, done)) = tasks.get(nth).filter(|_| tasks.len() == count).cloned() else {
            return Task::none();
        };
        // The box keeps its length, so the caret's place in the Markdown stays good.
        let (caret, keep) = match &self.inline {
            Some(inline) => (
                inline.leaf.to_source(inline.caret),
                Some((inline.caret, inline.anchor)),
            ),
            None => (range.start, None),
        };
        let text = if done { "[ ]" } else { "[x]" };
        self.apply(
            Some(inline::Change {
                range,
                text: text.to_owned(),
                caret,
                leaf: None,
            }),
            keep,
        )
    }

    /// Makes the empty paragraph being edited a horizontal rule, going on in an empty paragraph after it.
    fn insert_rule(&mut self) -> Task<Message> {
        let markdown = self.markdown();
        let Some(inline) = &mut self.inline else {
            return Task::none();
        };
        let change = inline.leaf.to_rule(&markdown);
        inline.bar = false;
        inline.typing = None;
        self.apply(change, None)
    }

    /// Puts an empty table of three columns and two rows in place of the empty paragraph, with the caret in its
    /// first cell.
    fn insert_table(&mut self) -> Task<Message> {
        let markdown = self.markdown();
        let Some(inline) = &mut self.inline else {
            return Task::none();
        };
        let (written, _) = table::Table::empty(3, 2).write();
        let lines: Vec<&str> = written.lines().collect();
        let change = inline.leaf.to_block(&markdown, &lines, Some(2));
        inline.bar = false;
        inline.typing = None;
        self.apply(change, None)
    }

    /// Asks for a picture file, for a new picture or, with `replace`, for the selected one.
    fn choose_picture(&self, session: u64, replace: bool) -> Task<Message> {
        if !self.in_session(session) {
            return Task::none();
        }
        let folder = self.path.parent().map(Path::to_path_buf);
        Task::perform(crate::dialog::choose_picture(folder), move |chosen| {
            Message::PictureChosen(session, replace, chosen)
        })
    }

    /// Puts the picture at `path` in place of the empty paragraph being edited, going on in an empty paragraph after it.
    fn insert_picture(&mut self, path: &Path) -> Task<Message> {
        let markdown = self.markdown();
        let written = block::Picture {
            description: path
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_default(),
            address: picture_address(&self.path, path),
            title: String::new(),
        }
        .write();
        let Some(inline) = &mut self.inline else {
            return Task::none();
        };
        let change = inline.leaf.to_block(&markdown, &[written.as_str()], None);
        inline.bar = false;
        inline.typing = None;
        self.apply(change, None)
    }

    /// The selected picture as written, and where.
    fn picture_here(&self, markdown: &str) -> Option<(block::Picture, std::ops::Range<usize>)> {
        let inline = self.inline.as_ref()?;
        if !inline.leaf.place.picture {
            return None;
        }
        let range = inline.leaf.bounds(markdown);
        Some((block::Picture::read(markdown, &range)?, range))
    }

    /// What the bar of the selected picture shows.
    fn picture_bar(&self) -> Option<PictureBar> {
        let inline = self.inline.as_ref()?;
        let (picture, _) = self.picture_here(&self.markdown())?;
        Some(PictureBar {
            session: inline.session,
            typing: inline.describing.is_some(),
            description: inline.describing.clone().unwrap_or(picture.description),
            file: local_target(&self.path, &picture.address).is_some_and(|path| path.is_file()),
        })
    }

    /// Writes the selected picture again with `change` made to it, and keeps it selected.
    fn rewrite_picture(&mut self, change: impl FnOnce(&mut block::Picture)) -> Task<Message> {
        let catch_up = self.caught_up();
        let markdown = self.markdown();
        let Some((mut picture, range)) = self.picture_here(&markdown) else {
            return catch_up;
        };
        change(&mut picture);
        let start = range.start;
        let edit = inline::Change {
            range,
            text: picture.write(),
            caret: start,
            leaf: None,
        };
        let Some(markdown) = self.splice(&edit) else {
            return catch_up;
        };
        let shown = self.show(&markdown, false);
        if let Some((index, leaf)) = self.whole_at(&markdown, start, true)
            && let Some(inline) = &mut self.inline
        {
            inline.index = index;
            inline.leaf = leaf;
            inline.caret = 0;
            inline.anchor = None;
            inline.reach = Some((index, 0));
            inline.describing = None;
        }
        Task::batch([catch_up, shown, self.schedule()])
    }

    /// Does what the bar of the selected picture asks.
    fn picture_edit(&mut self, edit: PictureEdit) -> Task<Message> {
        match edit {
            PictureEdit::Describe(typed) => {
                if let Some(inline) = &mut self.inline {
                    inline.describing = Some(typed);
                }
                Task::none()
            }
            PictureEdit::Described => {
                let Some(typed) = self
                    .inline
                    .as_mut()
                    .and_then(|inline| inline.describing.take())
                else {
                    return Task::none();
                };
                self.rewrite_picture(move |picture| picture.description = typed)
            }
            PictureEdit::Open => {
                let file = self
                    .picture_here(&self.markdown())
                    .and_then(|(picture, _)| local_target(&self.path, &picture.address))
                    .filter(|path| path.is_file());
                if let Some(path) = file {
                    self.effects.push(Effect::OpenPath(path));
                }
                Task::none()
            }
        }
    }

    /// Brings the document up to the newest text, for the paragraphs to be found in it.
    fn caught_up(&mut self) -> Task<Message> {
        if self.stale() {
            self.catch_up()
        } else {
            Task::none()
        }
    }

    /// What the bar of the table the caret is in offers there.
    fn table_bar(&self) -> Option<TableBar> {
        let inline = self.inline.as_ref()?;
        let (found, (row, column)) = self.table_here(&self.markdown())?;
        Some(TableBar {
            session: inline.session,
            align: found.aligns.get(column).copied().unwrap_or_default(),
            header: row == 0,
        })
    }

    /// The table the caret is in, and its cell there.
    fn table_here(&self, markdown: &str) -> Option<(table::Table, table::Spot)> {
        let inline = self.inline.as_ref()?;
        if !inline.leaf.place.table {
            return None;
        }
        let at = inline.leaf.to_source(inline.caret);
        let found = table::Table::find(markdown, at)?;
        let spot = found.spot(at)?;
        Some((found, spot))
    }

    /// Changes the table the caret is in.
    fn edit_table(&mut self, edit: table::Edit) -> Task<Message> {
        let catch_up = self.caught_up();
        let markdown = self.markdown();
        let Some((found, spot)) = self.table_here(&markdown) else {
            return catch_up;
        };
        let change = found.edit(&markdown, edit, spot);
        if let Some(inline) = &mut self.inline {
            inline.bar = false;
            inline.typing = None;
        }
        Task::batch([catch_up, self.apply(change, None)])
    }

    /// Edits cell `spot` of table `found` next, with the caret at the end of its text.
    fn go_to_cell(
        &mut self,
        markdown: &str,
        found: &table::Table,
        spot: table::Spot,
        arrive: Option<leaf::Arrive>,
    ) -> Task<Message> {
        // A row that leaves cells out has no paragraphs for them, until it's written out whole.
        if found.ragged {
            return self.apply(Some(found.rewrite(spot)), None);
        }
        let Some(cell) = found.cells.get(spot.0).and_then(|row| row.get(spot.1)) else {
            return Task::none();
        };
        let Some((index, _)) = self.locate(markdown, cell.end) else {
            return Task::none();
        };
        self.enter(index, |leaf| leaf.text.len(), arrive)
    }

    /// Tab goes on to the next cell, adding a row after the last, and Shift+Tab back to the one before.
    fn tab(&mut self, back: bool) -> Task<Message> {
        let catch_up = self.caught_up();
        let markdown = self.markdown();
        let Some((found, (row, column))) = self.table_here(&markdown) else {
            return catch_up;
        };
        let last = found.columns().saturating_sub(1);
        let to = if back {
            match (row, column) {
                (0, 0) => return catch_up,
                (row, 0) => (row - 1, last),
                (row, column) => (row, column - 1),
            }
        } else if column < last {
            (row, column + 1)
        } else if row + 1 < found.rows.len() {
            (row + 1, 0)
        } else {
            return Task::batch([catch_up, self.apply(Some(found.add_row(0)), None)]);
        };
        Task::batch([catch_up, self.go_to_cell(&markdown, &found, to, None)])
    }

    /// Enter in a table goes down to the cell below, adding a row under the last.
    fn table_enter(&mut self) -> Task<Message> {
        let catch_up = self.caught_up();
        let markdown = self.markdown();
        let Some((found, (row, column))) = self.table_here(&markdown) else {
            return catch_up;
        };
        if row + 1 < found.rows.len() {
            return Task::batch([
                catch_up,
                self.go_to_cell(&markdown, &found, (row + 1, column), None),
            ]);
        }
        Task::batch([catch_up, self.apply(Some(found.add_row(column)), None)])
    }

    /// Up and Down in a table go along the column, and past its first or last row out of the table.
    fn table_leave(&mut self, up: bool, left: f32) -> Task<Message> {
        use leaf::Arrive;
        let catch_up = self.caught_up();
        let markdown = self.markdown();
        let Some((found, (row, column))) = self.table_here(&markdown) else {
            return catch_up;
        };
        let arrive = if up {
            Arrive::Bottom(left)
        } else {
            Arrive::Top(left)
        };
        let to = if up {
            row.checked_sub(1)
        } else {
            Some(row + 1).filter(|below| *below < found.rows.len())
        };
        if let Some(to) = to {
            return Task::batch([
                catch_up,
                self.go_to_cell(&markdown, &found, (to, column), Some(arrive)),
            ]);
        }
        let Some(index) = self.inline.as_ref().map(|inline| inline.index) else {
            return catch_up;
        };
        let leaves = inline::leaves(&self.items);
        let inside = |at: &usize| {
            leaves.get(*at).is_some_and(|(text, place)| {
                place.table
                    && text
                        .and_then(markdown::Text::range)
                        .is_some_and(|range| found.range.contains(&range.start))
            })
        };
        let text = |at: &usize| leaves.get(*at).is_some_and(|(_, place)| !place.whole);
        let next = if up {
            let first = (0..=index).rev().take_while(inside).last().unwrap_or(index);
            (0..first).rev().find(text)
        } else {
            let last = (index..leaves.len())
                .take_while(inside)
                .last()
                .unwrap_or(index);
            (last + 1..leaves.len()).find(text)
        };
        let task = match next {
            Some(next) => self.enter(
                next,
                |leaf| if up { leaf.text.len() } else { 0 },
                Some(arrive),
            ),
            // Below a table that ends the document, an empty paragraph is made for the caret.
            None if !up => self.apply(Some(found.paragraph_after()), None),
            None => Task::none(),
        };
        Task::batch([catch_up, task])
    }

    /// The paragraph that holds Markdown byte `at`, or else the one after it.
    fn locate(&self, markdown: &str, at: usize) -> Option<(usize, inline::Leaf)> {
        let leaves: Vec<_> = inline::leaves(&self.items)
            .into_iter()
            .enumerate()
            .filter_map(|(index, (text, place))| {
                let text = text?;
                Some((index, text, place, text.range()?))
            })
            .collect();
        let mut chosen = leaves
            .iter()
            .rposition(|(.., range)| range.start <= at)
            .unwrap_or(0);
        if let Some((.., range)) = leaves.get(chosen)
            && chosen + 1 < leaves.len()
            && range.end < at
            && markdown
                .get(range.end..at)
                .is_some_and(|between| between.contains('\n'))
        {
            chosen += 1;
        }
        let (index, text, place, _) = leaves.get(chosen)?;
        Some((*index, inline::Leaf::new(markdown, &text.sources(), *place)))
    }

    /// Makes `change` in the editor, returning the Markdown after it.
    fn splice(&mut self, change: &inline::Change) -> Option<String> {
        let source = self.source.as_mut()?;
        let markdown = source.editor.text();
        if change.range.end > markdown.len() {
            return None;
        }
        let start = position_of(&markdown, change.range.start);
        let end = position_of(&markdown, change.range.end);
        source.editor.replace(start, end, &change.text);
        source.changed();
        Some(source.editor.text())
    }

    /// Makes an edit of the paragraph being edited, keeping the caret and selection at `keep` if given.
    fn apply(
        &mut self,
        change: Option<inline::Change>,
        keep: Option<(usize, Option<usize>)>,
    ) -> Task<Message> {
        let Some(change) = change else {
            return Task::none();
        };
        let Some(markdown) = self.splice(&change) else {
            return Task::none();
        };
        let mut tasks = Vec::new();
        match change.leaf {
            Some(leaf) => {
                if let Some(inline) = &mut self.inline {
                    inline.caret = leaf.to_shown(change.caret);
                    inline.anchor = None;
                    inline.leaf = leaf;
                }
                tasks.push(self.redraw());
            }
            // The paragraphs changed, so the document is drawn again now.
            None => {
                tasks.push(self.show(&markdown, false));
                self.follow(&markdown, change.caret, keep);
            }
        }
        tasks.push(self.schedule());
        Task::batch(tasks)
    }

    /// Moves editing to the paragraph holding Markdown byte `at`, with the caret there or at `keep`.
    fn follow(&mut self, markdown: &str, at: usize, keep: Option<(usize, Option<usize>)>) {
        let Some((index, mut leaf)) = self.locate(markdown, at) else {
            self.inline = None;
            return;
        };
        leaf.extend_to(markdown, at);
        let Some(inline) = &mut self.inline else {
            return;
        };
        let length = leaf.text.len();
        let (caret, anchor) = keep.unwrap_or((leaf.to_shown(at), None));
        inline.caret = caret.min(length);
        inline.anchor = anchor.map(|anchor| anchor.min(length));
        inline.index = index;
        inline.leaf = leaf;
    }

    /// Takes the paragraph being edited from a new drawing of the newest text.
    fn resync(&mut self) {
        if self.stale() {
            return;
        }
        let Some(inline) = &self.inline else {
            return;
        };
        let markdown = self.markdown();
        let at = inline.leaf.to_source(inline.caret);
        match self
            .paragraph(&markdown, inline.index)
            .filter(|leaf| leaf.text == inline.leaf.text)
        {
            Some(leaf) => {
                if let Some(inline) = &mut self.inline {
                    inline.leaf = leaf;
                }
            }
            None => self.follow(&markdown, at, None),
        }
    }

    /// Starts editing paragraph `index` of the document where it was pressed.
    fn press(&mut self, index: usize, offset: usize) -> Task<Message> {
        if self.kind != Kind::Markdown
            || self
                .inline
                .as_ref()
                .is_some_and(|inline| inline.index == index)
        {
            return Task::none();
        }
        if self.source.is_none() {
            self.source = Some(source::Source::new(&self.text, self.editing.vim));
        }
        self.enter(index, |leaf| offset.min(leaf.text.len()), None)
    }

    /// Edits paragraph `index` next, after taking out the empty paragraph the last one may have left.
    fn enter(
        &mut self,
        index: usize,
        caret: impl FnOnce(&inline::Leaf) -> usize,
        arrive: Option<leaf::Arrive>,
    ) -> Task<Message> {
        self.escaped = false;
        let mut tasks = Vec::new();
        if self.stale() {
            tasks.push(self.catch_up());
        }
        let markdown = self.markdown();
        let Some(mut leaf) = self.paragraph(&markdown, index) else {
            return Task::batch(tasks);
        };
        let mut index = index;
        let mut caret = caret(&leaf);
        let left = self.inline.take();
        if let Some(removal) = left.and_then(|left| left.leaf.remove_empty(&markdown))
            && let Some(markdown) = self.splice(&removal)
        {
            let mut at = leaf.to_source(caret);
            if removal.range.end <= at {
                at -= removal.range.len() - removal.text.len();
            }
            tasks.push(self.show(&markdown, false));
            tasks.push(self.schedule());
            let found = if leaf.place.whole {
                self.whole_at(&markdown, at, leaf.place.picture)
            } else {
                self.locate(&markdown, at)
            };
            let Some(found) = found else {
                return Task::batch(tasks);
            };
            (index, leaf) = found;
            caret = leaf.to_shown(at);
        }
        self.sessions += 1;
        self.inline = Some(Inline {
            index,
            leaf,
            caret,
            anchor: None,
            arrive,
            session: self.sessions,
            typing: None,
            reach: None,
            dragging: false,
            linking: None,
            describing: None,
            bar: false,
        });
        Task::batch(tasks)
    }

    /// Ends editing in the document, taking out the empty paragraph Enter may have left.
    fn stop_inline(&mut self) -> Task<Message> {
        let Some(left) = self.inline.take() else {
            return Task::none();
        };
        let markdown = self.markdown();
        let Some(removal) = left.leaf.remove_empty(&markdown) else {
            return Task::none();
        };
        match self.splice(&removal) {
            Some(markdown) => Task::batch([self.show(&markdown, false), self.schedule()]),
            None => Task::none(),
        }
    }

    /// Goes on to the paragraph above or below, or before or after, the one being edited.
    fn leave(&mut self, leave: leaf::Leave) -> Task<Message> {
        use leaf::{Arrive, Leave};
        let Some(inline) = &mut self.inline else {
            return Task::none();
        };
        if inline.leaf.place.table
            && let Leave::Up(left) | Leave::Down(left) = leave
        {
            return self.table_leave(matches!(leave, Leave::Up(_)), left);
        }
        let forward = matches!(leave, Leave::Down(_) | Leave::Forward);
        let leaves = inline::leaves(&self.items);
        // The caret passes over horizontal rules.
        let text = |index: &usize| leaves.get(*index).is_some_and(|(_, place)| !place.whole);
        let next = if forward {
            (inline.index + 1..leaves.len()).find(text)
        } else {
            (0..inline.index).rev().find(text)
        };
        let Some(next) = next else {
            if inline.leaf.place.whole {
                return Task::none();
            }
            inline.caret = if forward { inline.leaf.text.len() } else { 0 };
            inline.anchor = None;
            return Task::none();
        };
        let arrive = match leave {
            Leave::Up(left) => Some(Arrive::Bottom(left)),
            Leave::Down(left) => Some(Arrive::Top(left)),
            Leave::Back | Leave::Forward => None,
        };
        self.enter(
            next,
            |leaf| if forward { 0 } else { leaf.text.len() },
            arrive,
        )
    }

    /// Does what the paragraph being edited asks for.
    fn inline_edit(&mut self, edit: leaf::Edit) -> Task<Message> {
        use leaf::Edit;
        let markdown = self.markdown();
        let Some(inline) = &mut self.inline else {
            return Task::none();
        };
        if !matches!(edit, Edit::Link) {
            inline.linking = None;
        }
        if !matches!(
            edit,
            Edit::Style(_) | Edit::Plain | Edit::Bar | Edit::Drag(_)
        ) {
            inline.bar = false;
        }
        if inline.reach.is_some() {
            match edit {
                Edit::Insert(typed) => return self.replace_across(&typed),
                Edit::Delete(_) | Edit::Erase { .. } | Edit::Join { .. } => {
                    return self.replace_across("");
                }
                Edit::Split { hard } => {
                    // The selection goes, then the paragraph breaks where it was.
                    let session = inline.session;
                    return Task::batch([
                        self.replace_across(""),
                        Task::done(Message::Inline(session, Edit::Split { hard })),
                    ]);
                }
                Edit::Style(toggle) => return self.restyle_across(Restyle::Toggle(toggle)),
                Edit::Plain => return self.restyle_across(Restyle::Plain),
                Edit::Copy { cut } => return self.copy_across(cut),
                Edit::Collapse { forward } => {
                    let Some((start, end)) = inline.ends() else {
                        return Task::none();
                    };
                    let (index, offset) = if forward { end } else { start };
                    inline.reach = None;
                    inline.anchor = None;
                    if index == inline.index {
                        inline.caret = offset.min(inline.leaf.text.len());
                        return Task::none();
                    }
                    return self.enter(index, |leaf| offset.min(leaf.text.len()), None);
                }
                _ => {}
            }
        }
        match edit {
            Edit::Select { caret, anchor } => {
                inline.caret = caret.min(inline.leaf.text.len());
                inline.anchor = anchor.filter(|anchor| *anchor != caret);
                inline.arrive = None;
                inline.typing = None;
                inline.reach = None;
                Task::none()
            }
            Edit::Past {
                caret,
                anchor,
                down,
            } => {
                inline.caret = caret.min(inline.leaf.text.len());
                inline.anchor = anchor.filter(|anchor| *anchor != caret);
                inline.arrive = None;
                inline.typing = None;
                // Past the other side, the paragraph that was reached into no longer is.
                if inline
                    .reach
                    .is_some_and(|(other, _)| (other > inline.index) != down)
                {
                    inline.reach = None;
                }
                Task::none()
            }
            Edit::Drag(dragging) => {
                inline.dragging = dragging;
                Task::none()
            }
            Edit::Bar => {
                inline.bar = true;
                inline.anchor = None;
                Task::none()
            }
            Edit::Copy { .. } | Edit::Collapse { .. } => Task::none(),
            // A style picked with nothing selected stays on for the typing, until the caret is moved.
            Edit::Insert(typed) => {
                let change = inline.leaf.edit(
                    &markdown,
                    inline.selection(),
                    &typed,
                    inline.typing.as_ref(),
                );
                self.apply(change, None)
            }
            Edit::Delete(range) => {
                let change = inline.leaf.edit(&markdown, range, "", None);
                self.apply(change, None)
            }
            Edit::Erase { forward, word } => {
                let text = &inline.leaf.text;
                let (selected, caret) = (inline.selection(), inline.caret);
                let edge = if forward { text.len() } else { 0 };
                let edit = if !selected.is_empty() {
                    Edit::Delete(selected)
                } else if text == inline::EMPTY || caret == edge {
                    Edit::Join { forward }
                } else if forward {
                    Edit::Delete(caret..leaf::next(text, caret, word))
                } else {
                    Edit::Delete(leaf::previous(text, caret, word)..caret)
                };
                self.inline_edit(edit)
            }
            Edit::Split { .. } if inline.leaf.place.table => self.table_enter(),
            Edit::Split { hard } => {
                if inline.leaf.is_empty()
                    && let Some(list) = self.list_here()
                {
                    return self.reformat(block::Format::List(list));
                }
                let Some(inline) = &self.inline else {
                    return Task::none();
                };
                let change = inline.leaf.split(&markdown, inline.caret, hard);
                self.apply(change, None)
            }
            Edit::Join { forward } => {
                // The paragraph after is read from the document, which must show the newest text.
                let catch_up = if self.stale() {
                    self.catch_up()
                } else {
                    Task::none()
                };
                let Some(inline) = &self.inline else {
                    return catch_up;
                };
                let other = if forward {
                    inline.index.checked_add(1)
                } else {
                    inline.index.checked_sub(1)
                };
                // Backspace after a horizontal rule, or Delete before one, selects it, for the next to take out.
                if let Some(other) = other
                    && self
                        .paragraph(&markdown, other)
                        .is_some_and(|leaf| leaf.place.whole)
                {
                    return Task::batch([catch_up, self.pick_whole(other)]);
                }
                let Some(inline) = &self.inline else {
                    return catch_up;
                };
                let empty = inline.leaf.text == inline::EMPTY;
                let change = other
                    .and_then(|other| self.paragraph(&markdown, other))
                    .and_then(|other| {
                        if forward {
                            inline.leaf.join(&markdown, &other)
                        } else {
                            other.join(&markdown, &inline.leaf)
                        }
                    });
                // An empty paragraph that can't be joined is taken out on the way to the next one.
                if change.is_none() && empty {
                    let leave = if forward {
                        leaf::Leave::Forward
                    } else {
                        leaf::Leave::Back
                    };
                    return Task::batch([catch_up, self.leave(leave)]);
                }
                Task::batch([catch_up, self.apply(change, None)])
            }
            Edit::Style(toggle) => {
                let range = inline.selection();
                if range.is_empty() {
                    let style = inline
                        .typing
                        .clone()
                        .unwrap_or_else(|| inline.leaf.style_at(inline.caret));
                    inline.typing = Some(toggle.flipped(&style));
                    return Task::none();
                }
                let keep = (inline.caret, inline.anchor);
                let change = inline.leaf.restyle(&markdown, range, toggle);
                self.apply(change, Some(keep))
            }
            Edit::Plain => {
                let range = inline.selection();
                if range.is_empty() {
                    let style = inline
                        .typing
                        .clone()
                        .unwrap_or_else(|| inline.leaf.style_at(inline.caret));
                    inline.typing = Some(style.plain());
                    return Task::none();
                }
                let keep = (inline.caret, inline.anchor);
                let change = inline.leaf.plain(&markdown, range);
                self.apply(change, Some(keep))
            }
            Edit::Link => self.open_link(),
            Edit::Leave(leave) => self.leave(leave),
            Edit::Tab { back } => self.tab(back),
            Edit::Exit => {
                self.escaped = self.source_shown;
                self.stop_inline()
            }
        }
    }

    /// The list the caret is in.
    fn list_here(&self) -> Option<block::List> {
        let index = self.inline.as_ref()?.index;
        block::kinds(&self.items).get(index)?.list
    }

    /// Replaces a selection that reaches into other paragraphs with `inserted`, joining what is left of its first and last.
    fn replace_across(&mut self, inserted: &str) -> Task<Message> {
        let catch_up = if self.stale() {
            self.catch_up()
        } else {
            Task::none()
        };
        let markdown = self.markdown();
        let Some(inline) = &mut self.inline else {
            return catch_up;
        };
        let Some(((first, from), (last, to))) = inline.ends() else {
            return catch_up;
        };
        let typing = inline.typing.take();
        inline.reach = None;
        inline.anchor = None;
        let change = self.replaced(
            &markdown,
            (first, from),
            (last, to),
            inserted,
            typing.as_ref(),
        );
        Task::batch([catch_up, self.apply(change, None)])
    }

    /// What replacing the selection from `first` to `last`, each a paragraph's place and a shown byte in it, with
    /// `inserted` changes. A rule or a code block at either end goes whole, and what is left of the paragraph past it
    /// stays as it is.
    fn replaced(
        &self,
        markdown: &str,
        (first, from): (usize, usize),
        (last, to): (usize, usize),
        inserted: &str,
        typing: Option<&inline::Style>,
    ) -> Option<inline::Change> {
        let start = self.paragraph(markdown, first)?;
        let end = self.paragraph(markdown, last)?;
        let text = |index: &usize| {
            self.paragraph(markdown, *index)
                .filter(|leaf| !leaf.place.whole && !leaf.place.code)
        };
        match (
            self.whole(markdown, first, last),
            self.whole(markdown, last, first),
        ) {
            (None, None) if start.place.table => {
                self.replaced_in_table(markdown, (first, from), (last, to), inserted, typing)
            }
            (None, None) => start.edit_through(markdown, from, &end, to, inserted, typing),
            (Some(head), Some(_)) if first == last && start.place.picture => {
                block::replace_picture(markdown, head, inserted)
            }
            (Some(head), Some(tail)) => {
                block::replace_lines(markdown, head.start..tail.end, inserted)
            }
            (Some(head), None) => {
                let (next, after) = (first + 1..=last)
                    .filter_map(|index| Some((index, text(&index)?)))
                    .find(|(_, leaf)| leaf.bounds(markdown).start >= head.end)?;
                let typed = if next == last {
                    end.edit(markdown, 0..to, inserted, typing)?
                } else {
                    after.edit_through(markdown, 0, &end, to, inserted, typing)?
                };
                let gone = block::replace_lines(
                    markdown,
                    head.start..block::line_start(markdown, after.bounds(markdown).start),
                    "",
                )?;
                block::combine(markdown, &[gone, typed], 1)
            }
            (None, Some(tail)) => {
                let (before, kept) = (first..last)
                    .rev()
                    .filter_map(|index| Some((index, text(&index)?)))
                    .find(|(_, leaf)| leaf.bounds(markdown).end <= tail.start)?;
                let typed = if before == first {
                    start.edit(markdown, from..start.text.len(), inserted, typing)?
                } else {
                    start.edit_through(markdown, from, &kept, kept.text.len(), inserted, typing)?
                };
                let after = block::line_end(markdown, kept.bounds(markdown).end) + 1;
                let gone = block::replace_lines(markdown, after.min(tail.start)..tail.end, "")?;
                block::combine(markdown, &[typed, gone], 0)
            }
        }
    }

    /// The paragraphs a selection that reaches into other paragraphs restyles, with the part of each it takes in.
    fn restyled_parts(&self, markdown: &str) -> Vec<(inline::Leaf, std::ops::Range<usize>)> {
        let Some(inline) = &self.inline else {
            return Vec::new();
        };
        let Some(((first, _), (last, _))) = inline.ends() else {
            return Vec::new();
        };
        (first..=last)
            .filter_map(|index| {
                let leaf = self.paragraph(markdown, index)?;
                let (range, _) = inline.part(index, leaf.text.len())?;
                (!range.is_empty() && !leaf.place.code).then_some((leaf, range))
            })
            .collect()
    }

    /// Whether `session` is the editing under way, so what it asks for is still meant.
    fn in_session(&self, session: u64) -> bool {
        self.inline
            .as_ref()
            .is_some_and(|inline| inline.session == session)
    }

    /// The first and last paragraphs the selection takes in, as `inline::leaves` lists them.
    fn selected(&self) -> Option<(usize, usize)> {
        let inline = self.inline.as_ref()?;
        Some(match inline.ends() {
            Some(((first, _), (last, _))) => (first, last),
            None => (inline.index, inline.index),
        })
    }

    /// The parts of the selection a style or link changes, each paragraph's with the part it takes in.
    fn style_parts(&self, markdown: &str) -> Vec<(inline::Leaf, std::ops::Range<usize>)> {
        let Some(inline) = &self.inline else {
            return Vec::new();
        };
        if inline.reach.is_some() {
            self.restyled_parts(markdown)
        } else if inline.leaf.place.code || inline.selection().is_empty() {
            Vec::new()
        } else {
            vec![(inline.leaf.clone(), inline.selection())]
        }
    }

    /// What the format bar shows for the selection, while there is one and the pointer has let go.
    fn formats(&self) -> Option<Formats> {
        let inline = self.inline.as_ref()?;
        let markdown = self.markdown();
        if inline.bar && inline.reach.is_none() && inline.leaf.is_empty() && !inline.leaf.place.code
        {
            // Nothing is selected, so the styles are those typing takes next.
            let typing = inline.typing.clone().unwrap_or_default();
            return Some(Formats {
                styles: Some(inline::Toggle::ALL.map(|toggle| toggle.get(&typing))),
                link: None,
                kinds: block::kinds(&self.items)
                    .get(inline.index)
                    .copied()
                    .into_iter()
                    .collect(),
                linking: None,
                rule: inline.leaf.to_rule(&markdown).is_some(),
            });
        }
        if inline.dragging || (inline.reach.is_none() && inline.selection().is_empty()) {
            return None;
        }
        self.selected_formats(&markdown)
    }

    fn selected_formats(&self, markdown: &str) -> Option<Formats> {
        let inline = self.inline.as_ref()?;
        let parts = self.style_parts(markdown);
        let restylable = !parts.is_empty()
            && parts.iter().all(|(leaf, range)| {
                leaf.styled(markdown, range.clone(), inline::Toggle::Strong)
                    .is_some()
            });
        let styles = restylable.then(|| {
            inline::Toggle::ALL.map(|toggle| {
                parts
                    .iter()
                    .all(|(leaf, range)| leaf.styled(markdown, range.clone(), toggle) == Some(true))
            })
        });
        // One address for all of it, or none yet.
        let link = restylable.then(|| {
            let mut links = parts
                .iter()
                .map(|(leaf, range)| leaf.link_of(markdown, range.clone()));
            let first = links.next().flatten();
            first.filter(|first| links.all(|link| link.as_ref() == Some(first)))
        });
        let (first, last) = self.selected()?;
        let kinds = block::kinds(&self.items)
            .get(first..=last)
            .map(<[block::Kind]>::to_vec)
            .unwrap_or_default();
        let blocks = BLOCKS
            .iter()
            .any(|(format, ..)| block::allowed(&kinds, *format));
        if styles.is_none() && !blocks {
            return None;
        }
        Some(Formats {
            styles,
            link,
            kinds,
            linking: inline.linking.clone(),
            rule: false,
        })
    }

    /// Makes the paragraphs the selection takes in `format`, or takes it off if all of them are.
    fn reformat(&mut self, format: block::Format) -> Task<Message> {
        let catch_up = if self.stale() {
            self.catch_up()
        } else {
            Task::none()
        };
        let markdown = self.markdown();
        let Some((first, last)) = self.selected() else {
            return catch_up;
        };
        let kinds = block::kinds(&self.items);
        let parts: Option<Vec<block::Part>> = (first..=last)
            .map(|index| {
                let leaf = self.paragraph(&markdown, index)?;
                Some(block::Part {
                    bounds: leaf.bounds(&markdown),
                    kind: *kinds.get(index)?,
                    text: leaf.text,
                })
            })
            .collect();
        let Some(parts) = parts else {
            return catch_up;
        };
        let kinds: Vec<block::Kind> = parts.iter().map(|part| part.kind).collect();
        if !block::allowed(&kinds, format) {
            return catch_up;
        }
        let on = !block::all(&kinds, format);
        // Rules, and code blocks selected with text, stay as they are between the runs of paragraphs changed.
        let runs: Vec<&[block::Part]> = parts
            .split(|part| block::passes(part.kind, format))
            .filter(|run| !run.is_empty())
            .collect();
        let mut changed = markdown.clone();
        let mut caret = None;
        for run in runs.iter().rev() {
            let Some(change) = block::change(&changed, run, format, on) else {
                continue;
            };
            let length = changed.len();
            changed.replace_range(change.range.clone(), &change.text);
            caret = Some(caret.map_or(change.caret, |caret: usize| caret + changed.len() - length));
        }
        let Some(change) = caret.and_then(|caret| block::diff(&markdown, &changed, caret)) else {
            return catch_up;
        };
        let count = inline::leaves(&self.items).len();
        let Some(markdown) = self.splice(&change) else {
            return catch_up;
        };
        let show = self.show(&markdown, false);
        // With no paragraph come or gone, each shows the text it did, so the selection stays on it.
        let kept = self.inline.as_ref().and_then(|inline| {
            let leaf = self.paragraph(&markdown, inline.index)?;
            (inline::leaves(&self.items).len() == count && leaf.text == inline.leaf.text)
                .then_some(leaf)
        });
        match kept {
            Some(leaf) => {
                if let Some(inline) = &mut self.inline {
                    inline.leaf = leaf;
                }
            }
            None => {
                if let Some(inline) = &mut self.inline {
                    inline.reach = None;
                    inline.anchor = None;
                }
                self.follow(&markdown, change.caret, None);
            }
        }
        Task::batch([catch_up, show, self.schedule()])
    }

    /// Opens the format bar's field for the selection's link, with the address it has.
    fn open_link(&mut self) -> Task<Message> {
        let Some(link) = self.formats().and_then(|formats| formats.link) else {
            return Task::none();
        };
        let Some(inline) = &mut self.inline else {
            return Task::none();
        };
        inline.linking = Some(link.unwrap_or_default());
        Task::batch([
            operation::focus(self.link_id.clone()),
            operation::select_all(self.link_id.clone()),
        ])
    }

    /// Does what the format bar's link field asks.
    fn link_edit(&mut self, edit: LinkEdit) -> Task<Message> {
        let markdown = self.markdown();
        let Some(inline) = &mut self.inline else {
            return Task::none();
        };
        if let LinkEdit::Typed(address) = edit {
            inline.linking = Some(address);
            return Task::none();
        }
        let typed = inline.linking.take().unwrap_or_default();
        // A new editing session gives the paragraph the keys back from the field.
        self.sessions += 1;
        inline.session = self.sessions;
        inline.arrive = None;
        let address = typed.trim();
        let link = match edit {
            LinkEdit::Apply if !address.is_empty() => Some(address.to_owned()),
            LinkEdit::Apply | LinkEdit::Remove => None,
            LinkEdit::Typed(_) | LinkEdit::Cancel => return Task::none(),
        };
        if inline.reach.is_some() {
            return self.restyle_across(Restyle::Link(link));
        }
        let keep = (inline.caret, inline.anchor);
        let change = inline
            .leaf
            .relink(&markdown, inline.selection(), link.as_deref());
        self.apply(change, Some(keep))
    }

    /// Restyles a selection that reaches into other paragraphs: a style goes on, or off if all of it has it.
    fn restyle_across(&mut self, restyle: Restyle) -> Task<Message> {
        let catch_up = if self.stale() {
            self.catch_up()
        } else {
            Task::none()
        };
        let markdown = self.markdown();
        let Some(index) = self.inline.as_ref().map(|inline| inline.index) else {
            return catch_up;
        };
        let parts = self.restyled_parts(&markdown);
        let changes: Vec<_> = match restyle {
            Restyle::Toggle(toggle) => {
                let all = parts.iter().all(|(leaf, range)| {
                    leaf.styled(&markdown, range.clone(), toggle) == Some(true)
                });
                parts
                    .iter()
                    .filter_map(|(leaf, range)| {
                        leaf.restyle_as(&markdown, range.clone(), toggle, !all)
                    })
                    .collect()
            }
            Restyle::Plain => parts
                .iter()
                .filter_map(|(leaf, range)| leaf.plain(&markdown, range.clone()))
                .collect(),
            Restyle::Link(link) => parts
                .iter()
                .filter_map(|(leaf, range)| leaf.relink(&markdown, range.clone(), link.as_deref()))
                .collect(),
        };
        // One change from the first paragraph's to the last's, so one undo takes it back.
        let (Some(start), Some(end)) = (
            changes.first().map(|change| change.range.start),
            changes.last().map(|change| change.range.end),
        ) else {
            return catch_up;
        };
        let mut written = String::new();
        let mut at = start;
        for change in &changes {
            written.push_str(&markdown[at..change.range.start]);
            written.push_str(&change.text);
            at = change.range.end;
        }
        let change = inline::Change {
            range: start..end,
            text: written,
            caret: start,
            leaf: None,
        };
        let Some(markdown) = self.splice(&change) else {
            return catch_up;
        };
        // Only marks changed, so the paragraphs and their shown text, and the selection in them, stay.
        let show = self.show(&markdown, false);
        if let Some(leaf) = self.paragraph(&markdown, index)
            && let Some(inline) = &mut self.inline
        {
            inline.leaf = leaf;
        }
        Task::batch([catch_up, show, self.schedule()])
    }

    /// Copies, or with `cut` cuts, a selection that reaches into other paragraphs, each on a line of its own, but for
    /// the cells of a table's row, which go on one line with tabs between them.
    fn copy_across(&mut self, cut: bool) -> Task<Message> {
        let markdown = self.markdown();
        let Some(inline) = &self.inline else {
            return Task::none();
        };
        let Some(((first, _), (last, _))) = inline.ends() else {
            return Task::none();
        };
        let leaves = inline::leaves(&self.items);
        // Each part with the line a table cell is written on.
        let parts: Vec<(String, Option<usize>)> = (first..=last)
            .filter_map(|index| {
                let (text, place) = leaves.get(index)?;
                let Some(text) = text else {
                    return inline.part(index, 0).map(|_| ("---".to_owned(), None));
                };
                let leaf = inline::Leaf::new(&markdown, &text.sources(), *place);
                let shown = if leaf.text == inline::EMPTY {
                    ""
                } else {
                    leaf.text.as_str()
                };
                let (range, _) = inline.part(index, shown.len())?;
                let row = place
                    .table
                    .then(|| block::line_start(&markdown, leaf.bounds(&markdown).start));
                Some((shown.get(range).unwrap_or_default().to_owned(), row))
            })
            .collect();
        let mut copied = String::new();
        for (at, (part, row)) in parts.iter().enumerate() {
            if at > 0 {
                let same_row = row.is_some() && *row == parts[at - 1].1;
                copied.push(if same_row { '\t' } else { '\n' });
            }
            copied.push_str(part);
        }
        let copy = iced::clipboard::write(copied);
        if cut {
            Task::batch([copy, self.replace_across("")])
        } else {
            copy
        }
    }

    /// Lists the versions kept, while the inspector shows them.
    fn load_versions(&self) -> Task<Message> {
        if !self.inspector || self.source.is_none() {
            return Task::none();
        }
        let path = self.path.clone();
        Task::perform(
            crate::image::editor::spawn(move || {
                VersionStore::default_location()
                    .map(|store| store.list(&path))
                    .unwrap_or_default()
            }),
            |versions| Message::Versions(versions.unwrap_or_default()),
        )
    }

    /// Puts back `version` of the file, after saving the edits, which are kept as a version too.
    fn revert(&mut self, version: Version) -> Task<Message> {
        let Some(source) = &mut self.source else {
            return Task::none();
        };
        let path = self.path.clone();
        let revision = source.editor.revision();
        let unsaved = source.unsaved().then(|| source.editor.text());
        let keep = !source.kept;
        let writer = source.writer.clone();
        Task::perform(
            crate::image::editor::spawn(move || {
                writer.restoring(revision, || {
                    if let Some(text) = unsaved {
                        source::write_text(&path, &text, keep)?;
                    }
                    let store = VersionStore::default_location()
                        .ok_or_else(|| crate::fl!("editor-no-versions"))?;
                    let failed = |error: std::io::Error| {
                        crate::fl!("editor-revert-failed", error = error.to_string())
                    };
                    store.restore(&path, &version).map_err(failed)?;
                    crate::encoding::read(&path).map_err(failed)
                })
            }),
            |result| {
                Message::Reverted(
                    result.unwrap_or_else(|_| Err(crate::fl!("editor-reverting-stopped"))),
                )
            },
        )
    }

    /// Scrolls the current match into view, once the document is laid out
    /// with it marked.
    fn reveal(&self) -> Task<Message> {
        if self.current.is_none() {
            return Task::none();
        }
        iced::advanced::widget::operate(find::Reveal::new(self.scroll_id.clone()))
            .map(Message::Reveal)
    }

    /// A field let go of the keyboard on Escape; the editor takes it back while it shows.
    pub fn escape_taken(&mut self) -> Task<Message> {
        if std::mem::take(&mut self.escaped) {
            return Task::none();
        }
        if self.source_shown {
            operation::focus(self.editor_id.clone())
        } else {
            Task::none()
        }
    }

    pub fn shortcut(&mut self, action: Action) -> Option<Task<Message>> {
        if action == Action::Escape && self.overflow_open {
            return Some(self.update(Message::Overflow(false)));
        }
        if self.inline.is_some() && matches!(action, Action::Undo | Action::Redo) {
            return Some(self.undo(action == Action::Redo));
        }
        if self.source_shown {
            match action {
                Action::Undo => return Some(self.undo(false)),
                Action::Redo => return Some(self.undo(true)),
                Action::Escape if !self.query.is_empty() => {
                    let clear = self.update(Message::SearchChanged(String::new()));
                    return Some(Task::batch([
                        clear,
                        operation::focus(self.editor_id.clone()),
                    ]));
                }
                _ => {}
            }
        }
        let task = match action {
            Action::ZoomIn => self.update(Message::ZoomIn),
            Action::ZoomOut => self.update(Message::ZoomOut),
            Action::ActualSize | Action::ZoomToFit => self.update(Message::ActualSize),
            Action::Find => {
                if self.search_in_more.get() {
                    self.overflow_open = true;
                }
                operation::focus(self.search_id.clone())
            }
            Action::FindNext => self.update(Message::NextMatch),
            Action::FindPrevious => self.update(Message::PreviousMatch),
            Action::Inspector => self.update(Message::ToggleInspector),
            Action::Export => self.update(Message::Export),
            Action::Print => self.update(Message::Print),
            Action::Escape if self.export_open() => self.update(Message::ExportCancel),
            Action::Escape if self.inspector => {
                self.inspector = false;
                Task::none()
            }
            Action::Escape if !self.query.is_empty() => {
                self.update(Message::SearchChanged(String::new()))
            }
            _ => return None,
        };
        Some(task)
    }

    fn request_image(&mut self, url: String) -> Task<Message> {
        if !self.images_requested.insert(url.clone()) {
            return Task::none();
        }
        let Some(path) = local_target(&self.path, &url) else {
            return Task::none();
        };
        let (sender, receiver) = oneshot::channel();
        std::thread::spawn(move || {
            let _ = sender.send(load_image(path));
        });
        Task::perform(receiver, move |picture| {
            Message::ImageLoaded(url, picture.ok().flatten())
        })
    }

    pub fn view(&self, theme: &Theme) -> Element<'_, Message> {
        self.view_with(theme, None)
    }

    /// The window, with `side` in the place of a panel on the right: the
    /// window's whole height, beside the bars, as the inspector is.
    pub fn view_with<'a>(
        &'a self,
        theme: &Theme,
        side: Option<Element<'a, Message>>,
    ) -> Element<'a, Message> {
        if let Some(body) = self.touch_view(theme) {
            return body;
        }
        let body: Element<'_, Message> = match &self.error {
            Some(error) => container(component::empty_state(
                Icon::Error,
                crate::fl!("markdown-read-failed"),
                error.as_str(),
            ))
            .width(Fill)
            .height(Fill)
            .style(style::surface)
            .into(),
            None => match &self.source {
                Some(source) if self.source_shown => self.source_view(theme, source),
                // A text file not read yet.
                _ if self.kind == Kind::Text => container(iced::widget::space())
                    .width(Fill)
                    .height(Fill)
                    .style(style::surface)
                    .into(),
                _ => self.document(theme),
            },
        };
        // The toolbar is made after the document, which counts the matches.
        let bars = component::window_bars(
            self.toolbar(),
            None,
            body,
            self.pointer_inside || self.export_open() || self.export_menu || self.overflow_open,
        );
        // The panels on the right run the window's whole height, and the
        // bars end where they begin. They keep their side in every language.
        let mut window = iced::widget::row![bars].height(Fill);
        if self.inspector {
            window = window.push(component::side_sheet_resizable(
                crate::fl!("markdown-inspector"),
                Message::ToggleInspector,
                self.inspector_view(),
                self.inspector_width.value,
                Message::InspectorResized,
            ));
        }
        if let Some(side) = side {
            window = window.push(side);
        }
        let page = container(window)
            .width(Fill)
            .height(Fill)
            .style(style::surface);
        let page = ui::noticed(page, self.notice.as_deref(), Message::DismissNotice);
        match self.export.as_ref().filter(|choice| choice.open) {
            Some(choice) => self.export_dialog(page, choice),
            None => page,
        }
    }

    fn export_open(&self) -> bool {
        self.export.as_ref().is_some_and(|choice| choice.open)
    }

    fn export_dialog<'a>(
        &'a self,
        page: Element<'a, Message>,
        choice: &'a ExportChoice,
    ) -> Element<'a, Message> {
        let (width, height) = self.picture_size(picture_scale(&choice.size));
        ui::export::dialog(
            page,
            ui::export::Dialog {
                format: &choice.format,
                quality: &choice.quality,
                sizes: Some(ui::export::Sizes {
                    options: PICTURE_SIZES,
                    chosen: &choice.size,
                    note: crate::fl!(
                        "markdown-export-size",
                        width = (width as u32),
                        height = (height as u32)
                    ),
                }),
                on_format: Message::ExportFormat,
                on_quality: Message::ExportQuality,
                on_size: Message::ExportSize,
                on_cancel: Message::ExportCancel,
                on_choose: Message::ExportChoose,
                screen: self.touch.as_ref().map(touch::Touch::screen),
            },
        )
    }

    /// The picture's size in pixels at `scale`, scaled down to the longest
    /// side a picture may have.
    fn picture_size(&self, scale: f32) -> (f32, f32) {
        let scale = fitting_scale(self.export_height, scale);
        (
            (MAX_WIDTH * self.zoom() * scale).round(),
            (self.export_height * scale).round(),
        )
    }

    /// The document as the picture draws it: the page at its full width
    /// on the page color, without matches marked.
    fn picture_page(&self, theme: &Theme) -> Element<'_, Message> {
        container(self.rendered(theme, "", &self.picture_found, false))
            .width(MAX_WIDTH * self.zoom())
            .padding([32, 40])
            .style(style::surface)
            .into()
    }

    /// How tall the picture is, in points.
    fn measure(&self) -> Option<f32> {
        let theme = self.theme.borrow().clone()?;
        let renderer = picture_renderer()?;
        let mut page = self.picture_page(&theme);
        Some(laid_out_height(
            &mut page,
            &renderer,
            MAX_WIDTH * self.zoom(),
        ))
    }

    /// Prints the document, drawn on pages of paper.
    fn print(&mut self) -> Task<Message> {
        if self.items.is_empty() {
            return Task::none();
        }
        match self.printout() {
            Ok((printout, title)) => Task::perform(printout.print(title), Message::PrintFinished),
            Err(error) => {
                self.notice = Some(error);
                Task::none()
            }
        }
    }

    /// The document drawn on pages of paper, with the name the print
    /// queue shows.
    pub fn printout(&self) -> Result<(print::Printout, String), String> {
        let title = self
            .path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        Ok((self.draw_printout()?, title))
    }

    /// The document as printed: `width` pixels wide on the paper's white,
    /// without matches marked.
    fn print_page(&self, theme: &Theme, width: f32) -> Element<'_, Message> {
        container(self.rendered(theme, "", &self.picture_found, false))
            .width(width)
            .into()
    }

    /// The document drawn on pages within the paper's margins, a page at
    /// a time, each ending between lines. It is drawn light, in the
    /// window's accent, whatever the window's theme.
    fn draw_printout(&self) -> Result<print::Printout, String> {
        use iced::advanced::Renderer as _;
        use iced::advanced::renderer::Headless;
        let failed = || crate::fl!("markdown-draw-failed");
        let theme = self.theme.borrow().clone().ok_or_else(failed)?;
        let scheme = ui::Scheme::of(&theme);
        let theme = if scheme.dark {
            ui::scheme::theme("prev".to_owned(), scheme.seed, false)
        } else {
            theme
        };
        let scheme = ui::Scheme::of(&theme);
        let mut renderer = picture_renderer().ok_or_else(failed)?;
        let paper = print::paper();
        let width = (paper.width - 2.0 * print::MARGIN) / print::POINTS_PER_PIXEL;
        let height = laid_out_height(&mut self.print_page(&theme, width), &renderer, width);
        let scale = print::DOTS_PER_PIXEL;
        let dots_wide = (width * scale).round() as u32;
        let row_bytes = dots_wide as usize * 4;
        let total = (height * scale).ceil() as usize;
        let page_rows = ((paper.height - 2.0 * print::MARGIN) / print::POINTS_PER_PIXEL * scale)
            .floor() as usize;
        // How far down a page's top may start, past blank rows.
        let lead_room = page_rows / 8;
        // Pages end at gaps two pixels tall or more, as between lines.
        let gap = (2.0 * scale).round() as usize;
        let mut ui = iced_runtime::UserInterface::build(
            self.print_page(&theme, width),
            iced::Size::new(width, height),
            iced_runtime::user_interface::Cache::default(),
            &mut renderer,
        );
        let style = iced::advanced::renderer::Style {
            text_color: scheme.on_surface,
        };
        let mut found = Pictures(Vec::new());
        ui.operate(&renderer, &mut found);
        // In rows of dots; one taller than a page is cut wherever it must.
        let pictures: Vec<std::ops::Range<usize>> = found
            .0
            .iter()
            .map(|&(above, below)| {
                (above * scale).floor() as usize..(below * scale).ceil() as usize
            })
            .filter(|picture| picture.len() <= page_rows)
            .collect();
        let printout = print::Printout::new();
        let mut top = 0;
        while top < total {
            let rows = (page_rows + lead_room).min(total - top);
            // A page starts past blank rows, up to a picture's top.
            let to_picture = pictures
                .iter()
                .filter(|picture| picture.end > top)
                .map(|picture| picture.start.saturating_sub(top))
                .min()
                .unwrap_or(rows);
            renderer.with_translation(iced::Vector::new(0.0, -(top as f32) / scale), |renderer| {
                ui.draw(renderer, &theme, &style, iced::mouse::Cursor::Unavailable);
            });
            let pixels = renderer.screenshot(
                iced::Size::new(dots_wide, rows as u32),
                scale,
                iced::Color::WHITE,
            );
            let lead = print::plain_rows(
                &pixels,
                dots_wide as usize,
                lead_room.min(rows).min(to_picture),
            );
            let left = total - top - lead;
            if left == 0 {
                break;
            }
            let end = if left <= page_rows {
                left
            } else {
                let start = top + lead;
                let on_page: Vec<std::ops::Range<usize>> = pictures
                    .iter()
                    .filter(|picture| picture.end > start && picture.start < start + page_rows)
                    .map(|picture| picture.start.saturating_sub(start)..picture.end - start)
                    .collect();
                print::page_end(
                    &pixels[lead * row_bytes..],
                    dots_wide as usize,
                    page_rows,
                    gap,
                    &on_page,
                )
            };
            let picture = prev_pdf::engine::Bitmap {
                width: dots_wide,
                height: end as u32,
                pixels: pixels[lead * row_bytes..(lead + end) * row_bytes].to_vec(),
            };
            let page_top = paper.height - print::MARGIN;
            let tall = end as f32 / scale * print::POINTS_PER_PIXEL;
            printout.add(print::Page {
                picture,
                size: paper,
                place: prev_pdf::geometry::Rect::new(
                    print::MARGIN,
                    page_top - tall,
                    paper.width - print::MARGIN,
                    page_top,
                ),
            });
            top += lead + end;
        }
        // Text is drawn from paragraphs the interface owns, so it lives
        // until the last page is taken.
        drop(ui);
        Ok(printout)
    }

    /// Draws the document into a picture and saves it at `target`.
    fn export_to(&mut self, target: PathBuf) -> Task<Message> {
        let Some(choice) = self.export.clone() else {
            return Task::none();
        };
        let Some(format) = crate::image::editor::format_for_choice(&choice.format, &choice.quality)
        else {
            return Task::none();
        };
        let frame = match self.draw_picture(picture_scale(&choice.size)) {
            Ok(frame) => frame,
            Err(error) => {
                self.notice = Some(error);
                return Task::none();
            }
        };
        let original = self.path.clone();
        Task::perform(
            dialog::handed_over(crate::image::editor::spawn(move || {
                crate::image::editor::export(&original, &frame, &target, format).map(|()| target)
            })),
            Message::Exported,
        )
    }

    fn draw_picture(&self, scale: f32) -> Result<prev_image::decode::Frame, String> {
        use iced::advanced::renderer::Headless;
        let failed = || crate::fl!("markdown-draw-failed");
        let theme = self.theme.borrow().clone().ok_or_else(failed)?;
        let mut renderer = picture_renderer().ok_or_else(failed)?;
        let height = self.measure().ok_or_else(failed)?;
        let width = MAX_WIDTH * self.zoom();
        let scale = fitting_scale(height, scale);
        let bounds = iced::Size::new(width, height);
        let mut ui = iced_runtime::UserInterface::build(
            self.picture_page(&theme),
            bounds,
            iced_runtime::user_interface::Cache::default(),
            &mut renderer,
        );
        let scheme = ui::Scheme::of(&theme);
        ui.draw(
            &mut renderer,
            &theme,
            &iced::advanced::renderer::Style {
                text_color: scheme.on_surface,
            },
            iced::mouse::Cursor::Unavailable,
        );
        let size = iced::Size::new(
            (width * scale).round() as u32,
            (height * scale).round() as u32,
        );
        // Text is drawn from paragraphs the interface owns, so it must still
        // be alive when the picture is taken.
        let pixels = renderer.screenshot(size, scale, scheme.surface);
        drop(ui);
        Ok(prev_image::decode::Frame {
            width: size.width,
            height: size.height,
            pixels,
            delay: Duration::ZERO,
        })
    }

    /// The rendered document, with the matches of `query` marked.
    fn rendered<'a>(
        &'a self,
        theme: &Theme,
        query: &'a str,
        found: &'a Cell<usize>,
        editable: bool,
    ) -> Element<'a, Message> {
        let scheme = ui::Scheme::of(theme);
        // A finger ticks a task off while reading.
        let tickable = self.touch.is_some() && std::ptr::eq(found, &self.found);
        let editable = editable && self.kind == Kind::Markdown;
        let bars = editable && self.touch.is_none();
        let leaves = if editable {
            inline::leaves(&self.items)
        } else {
            Vec::new()
        };
        let order = leaves
            .iter()
            .enumerate()
            .filter_map(|(index, (text, place))| {
                Some((
                    std::ptr::from_ref::<markdown::Text>((*text)?).addr(),
                    (index, *place),
                ))
            })
            .collect();
        let rules = leaves
            .iter()
            .enumerate()
            .filter_map(|(index, (_, place))| (place.whole && !place.picture).then_some(index))
            .collect();
        let pictures = if editable {
            inline::pictures(&self.items)
                .into_iter()
                .map(|url| std::ptr::from_ref(url).addr())
                .zip(
                    leaves
                        .iter()
                        .enumerate()
                        .filter_map(|(index, (_, place))| place.picture.then_some(index)),
                )
                .collect()
        } else {
            HashMap::new()
        };
        let viewer = Viewer {
            order,
            inline: self.inline.as_ref().filter(|_| editable),
            caret: scheme.primary,
            selection: ui::faded(scheme.primary, 0.3),
            images: &self.images,
            images_denied: &self.images_denied,
            finder: find::Finder::new(
                query,
                self.current,
                found,
                ui::faded(scheme.tertiary, 0.35),
                ui::faded(scheme.primary, 0.6),
            ),
            highlights: &self.highlights,
            dark: scheme.dark,
            zoom: self.zoom(),
            formats: if bars { self.formats() } else { None },
            link_id: self.link_id.clone(),
            rules,
            ruled: Cell::new(0),
            tasks: (editable || tickable).then(|| task_count(&self.items)),
            tasked: Cell::new(0),
            editable,
            table: if bars { self.table_bar() } else { None },
            lonely: RefCell::new(HashSet::new()),
            font: self.editing.document,
            pictures,
            picture: if bars { self.picture_bar() } else { None },
            fingers: self.touch.is_some(),
        };
        if self.kind == Kind::Text {
            return viewer.plain(&self.text, self.editing.font, SIZES[self.size]);
        }
        markdown::view_with(
            &self.items,
            settings(theme, SIZES[self.size], &self.editing),
            &viewer,
        )
    }

    /// The document alone, only to read, with `room` around it.
    fn reading_view(&self, theme: &Theme, room: Padding) -> Element<'_, Message> {
        if let Some(error) = &self.error {
            return component::empty_state(
                Icon::Error,
                crate::fl!("markdown-read-failed"),
                error.as_str(),
            );
        }
        let editable = self.touch.is_some();
        let page = container(self.rendered(theme, &self.query, &self.found, editable))
            .width(Fill)
            .max_width(MAX_WIDTH * self.zoom());
        let page = self.scrolling(container(page).center_x(Fill).padding(room));
        let mut page = iced::widget::mouse_area(page);
        if self.inline.is_some() {
            page = page.on_press(Message::PressOutside);
        }
        page.into()
    }

    /// The text alone, to edit, with `room` around it.
    fn editing_view(&self, room: Padding) -> Element<'_, Message> {
        let Some(source) = &self.source else {
            return iced::widget::space().into();
        };
        source.editor.view(self.look(room)).map(Message::Source)
    }

    fn look(&self, padding: Padding) -> source_editor::Look {
        source_editor::Look {
            font: self.editing.font,
            size: SIZES[self.size] * EDITOR_SCALE,
            syntax: match self.kind {
                Kind::Markdown => Syntax::Markdown,
                Kind::Text => Syntax::Plain,
            },
            padding,
            id: Some(self.editor_id.clone()),
        }
    }

    fn scrolling<'a>(&self, page: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
        container(
            component::scroll(page)
                .id(self.scroll_id.clone())
                .on_scroll(|viewport| {
                    let part = viewport.relative_offset().y;
                    // Nothing to scroll divides by nothing.
                    Message::Scrolled(if part.is_finite() { part } else { 0.0 })
                })
                .width(Fill)
                .height(Fill),
        )
        .style(style::surface)
        .into()
    }

    fn document(&self, theme: &Theme) -> Element<'_, Message> {
        *self.theme.borrow_mut() = Some(theme.clone());
        let zoom = self.zoom();
        // Beside the source, the search is the editor's.
        let document = if self.source_shown {
            self.rendered(theme, "", &self.picture_found, true)
        } else {
            self.rendered(theme, &self.query, &self.found, true)
        };
        let top = 32.0 + component::floating_room(true);
        let width = if self.full_width {
            f32::INFINITY
        } else {
            MAX_WIDTH * zoom
        };
        // The page keeps its width as the text changes.
        let page = container(document)
            .width(Fill)
            .max_width(width)
            .padding(Padding {
                top,
                right: 40.0,
                bottom: 32.0,
                left: 40.0,
            });
        // The page is always in a mouse area, so starting to edit keeps what each paragraph remembers.
        let mut page = iced::widget::mouse_area(container(page).center_x(Fill));
        if self.inline.is_some() {
            page = page.on_press(Message::PressOutside);
        }
        self.scrolling(page)
    }

    /// The editor with its status line under it, beside the document for Markdown.
    fn source_view<'a>(
        &'a self,
        theme: &Theme,
        source: &'a source::Source,
    ) -> Element<'a, Message> {
        let look = self.look(Padding {
            top: 12.0 + component::floating_room(true),
            right: 16.0,
            bottom: 12.0,
            left: 16.0,
        });
        let editor = column![
            source.editor.view(look).map(Message::Source),
            source.status_line(),
        ]
        .width(Fill)
        .height(Fill);
        match self.kind {
            Kind::Text => editor.into(),
            // Side by side as the text runs, in every language.
            Kind::Markdown => ui::resize::split(
                editor,
                container(self.document(theme)).width(Fill),
                self.source_share,
                Message::SourceSplit,
            )
            .on_release(|| Message::SourceSplitDone)
            .into(),
        }
    }

    /// The toolbar, with buttons that do not fit in a "More" menu before the window's own buttons.
    fn toolbar(&self) -> Element<'_, Message> {
        component::toolbar(iced::widget::responsive(move |size| {
            self.toolbar_at(size.width)
        }))
    }

    fn toolbar_at(&self, width: f32) -> Element<'_, Message> {
        let _fixed = crate::ui::dir::fixed();
        let found = self.found.get();
        let matches = if self.query.trim().is_empty() {
            String::new()
        } else if found == 0 {
            crate::fl!("markdown-not-found")
        } else {
            crate::fl!(
                "markdown-match",
                current = (self.current.map_or(0, |current| current.min(found - 1) + 1)),
                total = found
            )
        };
        let has_matches = found > 0;
        let search = component::search_bar(
            text_input(&crate::fl!("markdown-search"), &self.query)
                .align_x(crate::ui::dir::input_align(&self.query))
                .id(self.search_id.clone())
                .on_input(Message::SearchChanged)
                .on_submit(Message::NextMatch),
            vec![
                ui::styled(matches, Type::LabelMedium)
                    .style(style::on_surface_variant)
                    .wrapping(text::Wrapping::None)
                    .into(),
                ui::icon_button(Icon::KeyboardArrowUp)
                    .size(button::Size::ExtraSmall)
                    .on_press_maybe(has_matches.then_some(Message::PreviousMatch))
                    .into(),
                ui::icon_button(Icon::KeyboardArrowDown)
                    .size(button::Size::ExtraSmall)
                    .on_press_maybe(has_matches.then_some(Message::NextMatch))
                    .into(),
            ],
            SEARCH_WIDTH,
        );
        use component::{DIVIDER_WIDTH, TOOL_WIDTH};
        let tools = |count: f32| count * TOOL_WIDTH + (count - 1.0) * 4.0;
        let zoom = self.zoom();
        // Each slot: its content, its width, and when it moves into "More", lowest first.
        let mut slots: Vec<(Element<'_, Message>, f32, Option<u8>)> = vec![
            // Open, with room for the divider after it.
            (
                ui::open_file(Message::Open),
                TOOL_WIDTH + DIVIDER_WIDTH + 8.0,
                Some(6),
            ),
            (
                component::group([
                    component::tool(
                        Icon::ZoomOut,
                        crate::fl!("markdown-smaller-text"),
                        (self.size > 0).then_some(Message::ZoomOut),
                    ),
                    ui::styled(
                        crate::fl!("markdown-zoom", percent = ((zoom * 100.0).round() as i64)),
                        Type::LabelLarge,
                    )
                    .width(48)
                    .align_x(Center)
                    .into(),
                    component::tool(
                        Icon::ZoomIn,
                        crate::fl!("markdown-larger-text"),
                        (self.size + 1 < SIZES.len()).then_some(Message::ZoomIn),
                    ),
                ]),
                TOOL_WIDTH * 2.0 + 48.0 + 8.0,
                Some(0),
            ),
        ];
        let actual_size = component::toggle_tool(
            Icon::OneToOne,
            crate::fl!("markdown-actual-size"),
            self.size == NORMAL_SIZE,
            Message::ActualSize,
        );
        slots.push(match self.kind {
            Kind::Markdown => (
                component::group([
                    // Lit while the text keeps to its reading width, as it
                    // does at first. The icon stays filled, a column with
                    // margins; its outline reads as three columns.
                    component::tip(
                        ui::icon_button(Icon::WidthNormal)
                            .always_filled()
                            .selected(!self.full_width)
                            .on_press(Message::ToggleFullWidth),
                        crate::fl!("markdown-limit-width"),
                    ),
                    actual_size,
                    component::toggle_tool(
                        Icon::EditDocument,
                        crate::fl!("markdown-edit-source"),
                        self.source_shown,
                        Message::ToggleSource,
                    ),
                ]),
                tools(3.0),
                Some(2),
            ),
            Kind::Text => (actual_size, TOOL_WIDTH, Some(2)),
        });
        // Search and what follows sit on the right.
        let right = slots.len();
        slots.push((search, SEARCH_WIDTH, Some(1)));
        let panels = slots.len();
        slots.push((
            // The assistant sits beside the inspector, as in PDF and image
            // windows, where it comes before the markup button.
            component::group([
                component::toggle_tool(
                    Icon::Info,
                    crate::fl!("markdown-inspector"),
                    self.inspector,
                    Message::ToggleInspector,
                ),
                component::toggle_tool(
                    Icon::SmartToy,
                    crate::fl!("assistant-title"),
                    self.assistant_shown,
                    Message::ToggleAssistant,
                ),
            ]),
            DIVIDER_WIDTH + tools(2.0) + 8.0,
            Some(3),
        ));
        if self.kind == Kind::Markdown {
            slots.push((
                ui::export::menu(
                    crate::fl!("markdown-export"),
                    (!self.items.is_empty()).then_some(Message::Export),
                    (!self.items.is_empty()).then_some(Message::Print),
                    self.export_menu,
                    Message::ExportMenu,
                ),
                TOOL_WIDTH,
                Some(4),
            ));
        }
        slots.push((
            component::group([
                component::floating_bars_toggle(Message::ToggleFloatingBars),
                component::tool(
                    Icon::Settings,
                    crate::fl!("markdown-settings"),
                    Some(Message::OpenSettings),
                ),
            ]),
            tools(2.0),
            Some(5),
        ));
        // The window's own buttons end the bar, after More.
        let window_buttons = ui::window_buttons(
            self.fullscreen,
            Message::ToggleFullscreen,
            Message::CloseWindow,
        )
        .filter(|_| self.window_buttons);
        let width = width
            - window_buttons
                .as_ref()
                .map_or(0.0, |_| ui::WINDOW_BUTTONS_WIDTH + component::TOOLBAR_GAP);
        let widths: Vec<(f32, Option<u8>)> = slots
            .iter()
            .map(|(_, width, order)| (*width, *order))
            .collect();
        let shown = component::fitting_slots(width, &widths);
        self.search_in_more.set(!shown[right]);
        // A divider sets the panels apart from the search bar beside them.
        let divided = shown[panels] && shown[right];
        let mut bar = crate::line![].spacing(8).align_y(Center);
        let mut hidden = Vec::new();
        for (index, ((element, _, _), shown)) in slots.into_iter().zip(shown).enumerate() {
            if index == right {
                bar = bar.push(iced::widget::space::horizontal());
            }
            if !shown {
                hidden.push(element);
                continue;
            }
            if index == panels && divided {
                bar = bar.push(component::toolbar_divider());
            }
            bar = bar.push(element);
            if index == 0 {
                bar = bar.push(component::toolbar_divider());
            }
        }
        if !hidden.is_empty() {
            bar = bar.push(component::overflow(
                hidden,
                self.overflow_open,
                Message::Overflow(!self.overflow_open),
                Message::Overflow(false),
            ));
        }
        if let Some(buttons) = window_buttons {
            bar = bar.push(buttons);
        }
        container(bar).height(Fill).align_y(Center).into()
    }

    fn inspector_view(&self) -> Element<'_, Message> {
        let (words, lines) = self.counts;
        let mut document = vec![
            (crate::fl!("markdown-words"), words.to_string()),
            (crate::fl!("markdown-lines"), lines.to_string()),
        ];
        let heading = match self.kind {
            Kind::Markdown => {
                document.push((
                    crate::fl!("markdown-pictures"),
                    self.images_requested.len().to_string(),
                ));
                crate::fl!("markdown-document")
            }
            Kind::Text => crate::fl!("editor-text"),
        };
        let facts = info::sections_view(vec![
            (crate::fl!("markdown-file"), info::file_facts(&self.path)),
            (heading, document),
        ]);
        if self.source.is_none() {
            return facts;
        }
        crate::column![
            facts,
            info::versions_view(&self.versions, Some(Message::Revert))
        ]
        .spacing(6)
        .into()
    }
}

/// The bar over a selection in the document: styles lit while all of it has them, plain text, a link, and paragraph formats.
fn format_bar<'a>(session: u64, formats: &Formats, link_id: Id) -> Element<'a, Message> {
    let edit = move |edit| Message::Inline(session, edit);
    // Tooltips go above, as the bar may sit below the selection.
    let tool = |glyph, label, selected, message| {
        component::tip_above(
            ui::icon_button(glyph).selected(selected).on_press(message),
            label,
        )
    };
    let mut bar = crate::line![].spacing(2).align_y(Center);
    if let Some(address) = &formats.linking {
        let link = move |edit| Message::Link(session, edit);
        let field = text_input(&crate::fl!("markdown-format-link-address"), address)
            .id(link_id)
            .align_x(crate::ui::dir::input_align(address))
            .on_input(move |typed| link(LinkEdit::Typed(typed)))
            .on_submit(link(LinkEdit::Apply))
            .style(style::bare_field)
            .padding([0, 4])
            .width(280)
            .size(Type::BodyLarge.size())
            .font(Type::BodyLarge.font(false));
        bar = bar
            .push(ui::icon(Icon::Link, 20).style(style::on_surface_variant))
            .push(field)
            .push(tool(
                Icon::Check,
                crate::fl!("markup-apply"),
                false,
                link(LinkEdit::Apply),
            ));
        if matches!(formats.link, Some(Some(_))) {
            bar = bar.push(tool(
                Icon::LinkOff,
                crate::fl!("markdown-format-unlink"),
                false,
                link(LinkEdit::Remove),
            ));
        }
        bar = bar.push(tool(
            Icon::Close,
            crate::fl!("common-cancel"),
            false,
            link(LinkEdit::Cancel),
        ));
        return bar_box(bar.padding(crate::ui::dir::padding(0.0, 0.0, 0.0, 8.0)));
    }
    if let Some(styles) = formats.styles {
        let labels = [
            (Icon::FormatBold, crate::fl!("markup-text-bold")),
            (Icon::FormatItalic, crate::fl!("markup-text-italic")),
            (
                Icon::FormatStrikethrough,
                crate::fl!("markup-style-strikethrough"),
            ),
            (Icon::Code, crate::fl!("markdown-format-code")),
        ];
        for (((glyph, label), toggle), on) in
            labels.into_iter().zip(inline::Toggle::ALL).zip(styles)
        {
            bar = bar.push(tool(glyph, label, on, edit(leaf::Edit::Style(toggle))));
        }
        bar = bar.push(tool(
            Icon::FormatClear,
            crate::fl!("markdown-format-plain"),
            false,
            edit(leaf::Edit::Plain),
        ));
    }
    if let Some(link) = &formats.link {
        bar = bar.push(tool(
            Icon::Link,
            crate::fl!("markdown-format-link"),
            link.is_some(),
            edit(leaf::Edit::Link),
        ));
    }
    let kinds = &formats.kinds;
    let reformat = move |format| Message::Reformat(session, format);
    let mut blocks: Vec<Element<'a, Message>> = Vec::new();
    if block::allowed(kinds, block::Format::Heading(None)) {
        let levels = [None, Some(1), Some(2), Some(3)];
        let name = |level: Option<u8>| match level {
            Some(level) => crate::fl!("markdown-format-heading", level = level),
            None => crate::fl!("markdown-format-body"),
        };
        let current = levels
            .into_iter()
            .find(|level| block::all(kinds, block::Format::Heading(*level)));
        let entries = levels
            .into_iter()
            .map(|level| {
                ui::dropdown::Entry::item(name(level), reformat(block::Format::Heading(level)))
                    .checked(current == Some(level))
            })
            .collect();
        let label = current.map_or_else(|| crate::fl!("markup-text-style"), name);
        blocks.push(
            ui::dropdown::menu(label, entries)
                .tip(crate::fl!("markup-text-style"))
                .into(),
        );
    }
    for (format, glyph, label) in BLOCKS {
        if block::allowed(kinds, format) {
            blocks.push(tool(
                glyph,
                label(),
                block::all(kinds, format),
                reformat(format),
            ));
        }
    }
    if formats.rule {
        blocks.push(tool(
            Icon::HorizontalRule,
            crate::fl!("markdown-format-rule"),
            false,
            Message::Rule(session),
        ));
        blocks.push(tool(
            Icon::GridOn,
            crate::fl!("markdown-table-insert"),
            false,
            Message::InsertTable(session),
        ));
        blocks.push(tool(
            Icon::Image,
            crate::fl!("markdown-image-insert"),
            false,
            Message::InsertPicture(session),
        ));
    }
    if !blocks.is_empty() {
        if formats.styles.is_some() {
            bar = bar.push(component::toolbar_divider());
        }
        for element in blocks {
            bar = bar.push(element);
        }
    }
    bar_box(bar)
}

/// The bar over the table the caret is in, for its rows, columns and alignment.
fn table_bar<'a>(here: TableBar) -> Element<'a, Message> {
    bar_box(table_tools(here, move |edit| {
        Message::Table(here.session, edit)
    }))
}

fn table_tools<'a>(here: TableBar, edit: impl Fn(table::Edit) -> Message) -> Element<'a, Message> {
    use ui::dropdown::Entry;
    let tool = |glyph, label, selected, message| {
        component::tip_above(
            ui::icon_button(glyph).selected(selected).on_press(message),
            label,
        )
    };
    let mut rows = Vec::new();
    if !here.header {
        rows.push(Entry::item(
            crate::fl!("markdown-table-row-above"),
            edit(table::Edit::RowAbove),
        ));
    }
    rows.push(Entry::item(
        crate::fl!("markdown-table-row-below"),
        edit(table::Edit::RowBelow),
    ));
    if !here.header {
        rows.push(Entry::item(
            crate::fl!("markdown-table-row-delete"),
            edit(table::Edit::DeleteRow),
        ));
    }
    let columns = vec![
        Entry::item(
            crate::fl!("markdown-table-column-left"),
            edit(table::Edit::ColumnLeft),
        ),
        Entry::item(
            crate::fl!("markdown-table-column-right"),
            edit(table::Edit::ColumnRight),
        ),
        Entry::item(
            crate::fl!("markdown-table-column-delete"),
            edit(table::Edit::DeleteColumn),
        ),
    ];
    let mut bar = crate::line![]
        .spacing(2)
        .align_y(Center)
        .push(ui::dropdown::menu(crate::fl!("markdown-table-row"), rows))
        .push(ui::dropdown::menu(
            crate::fl!("markdown-table-column"),
            columns,
        ))
        .push(component::toolbar_divider());
    let aligns = [
        (
            table::Align::Left,
            Icon::FormatAlignLeft,
            crate::fl!("markdown-table-align-left"),
        ),
        (
            table::Align::Center,
            Icon::FormatAlignCenter,
            crate::fl!("markdown-table-align-center"),
        ),
        (
            table::Align::Right,
            Icon::FormatAlignRight,
            crate::fl!("markdown-table-align-right"),
        ),
    ];
    for (align, glyph, label) in aligns {
        let on = here.align == align;
        // Picked again, an alignment goes back to the default.
        let to = if on { table::Align::None } else { align };
        bar = bar.push(tool(glyph, label, on, edit(table::Edit::Align(to))));
    }
    bar = bar.push(component::toolbar_divider()).push(tool(
        Icon::Delete,
        crate::fl!("markdown-table-delete"),
        false,
        edit(table::Edit::Delete),
    ));
    bar.into()
}

/// The format bar's raised box.
fn bar_box<'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(content)
        .height(40)
        .padding([0, 4])
        .align_y(Center)
        .style(|theme: &Theme| {
            let scheme = ui::Scheme::of(theme);
            container::Style {
                background: Some(scheme.chrome.into()),
                border: iced::border::rounded(ui::shape::LARGE),
                shadow: ui::elevation::shadow(&scheme, 2),
                ..Default::default()
            }
        })
        .into()
}

/// The parsed spans of the paragraph being edited, each with its text as edited.
fn edited_spans(
    parsed: &[text::Span<'static, markdown::Uri>],
    leaf: &inline::Leaf,
) -> Vec<text::Span<'static, markdown::Uri>> {
    let mut texts = vec![String::new(); parsed.len()];
    let mut trailing = String::new();
    for piece in &leaf.pieces {
        let shown = &leaf.text[piece.shown.clone()];
        match texts.get_mut(piece.span) {
            Some(text) => text.push_str(shown),
            None => trailing.push_str(shown),
        }
    }
    let mut spans: Vec<_> = parsed
        .iter()
        .zip(texts)
        .map(|(span, text)| text::Span {
            text: text.into(),
            ..span.clone()
        })
        .collect();
    if !trailing.is_empty() {
        spans.push(text::Span::new(trailing));
    }
    spans
}

/// Where byte `at` of `text` is as the editor counts: by line, and bytes into it.
fn position_of(text: &str, at: usize) -> Position {
    let at = at.min(text.len());
    let start = text[..at].rfind('\n').map_or(0, |index| index + 1);
    Position {
        line: text[..at].matches('\n').count(),
        column: text[start..at].trim_end_matches('\r').len(),
    }
}

/// The byte of `text` at the editor's `position`.
fn offset_of(text: &str, position: Position) -> usize {
    let start: usize = text
        .split_inclusive('\n')
        .take(position.line)
        .map(str::len)
        .sum();
    (start + position.column).min(text.len())
}

/// Markdown in the M3 type and color roles, at `size`.
fn settings(theme: &Theme, size: f32, editing: &source::Editing) -> markdown::Settings {
    let scheme = ui::Scheme::of(theme);
    let style = markdown::Style {
        font: editing.document,
        inline_code_font: editing.font,
        code_block_font: editing.font,
        inline_code_highlight: iced::advanced::text::Highlight {
            background: scheme.surface_container_highest.into(),
            border: iced::border::rounded(ui::shape::EXTRA_SMALL),
        },
        inline_code_color: scheme.on_surface,
        link_color: link_color(&scheme),
        ..markdown::Style::from(theme)
    };
    markdown::Settings::with_text_size(size, style)
}

/// The accent for link text, taken toward the text color only as far as it needs to read on the page.
fn link_color(scheme: &ui::Scheme) -> iced::Color {
    let luminance = |color: iced::Color| {
        let linear = |channel: f32| {
            if channel <= 0.04045 {
                channel / 12.92
            } else {
                ((channel + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(color.r) + 0.7152 * linear(color.g) + 0.0722 * linear(color.b)
    };
    let page = luminance(scheme.surface);
    let contrast = |color: iced::Color| {
        let text = luminance(color);
        (text.max(page) + 0.05) / (text.min(page) + 0.05)
    };
    (0..=10)
        .map(|step| ui::blend(scheme.seed, scheme.on_surface, step as f32 / 10.0))
        .find(|color| contrast(*color) >= 4.5)
        .unwrap_or(scheme.on_surface)
}

fn picture_scale(choice: &str) -> f32 {
    PICTURE_SIZES
        .iter()
        .find(|(id, ..)| *id == choice)
        .map_or(1.0, |(.., scale)| *scale)
}

/// `scale`, or less, so a picture `height` points tall fits the longest
/// side a picture may have.
fn fitting_scale(height: f32, scale: f32) -> f32 {
    if height * scale > PICTURE_SIDE {
        PICTURE_SIDE / height
    } else {
        scale
    }
}

/// Where the document's pictures are, as their tops and bottoms.
struct Pictures(Vec<(f32, f32)>);

impl iced::advanced::widget::Operation for Pictures {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn iced::advanced::widget::Operation)) {
        operate(self);
    }

    fn container(&mut self, id: Option<&Id>, bounds: iced::Rectangle) {
        if id == Some(&PICTURE) {
            self.0.push((bounds.y, bounds.y + bounds.height));
        }
    }
}

/// How tall `page` is, laid out `width` wide.
fn laid_out_height(page: &mut Element<'_, Message>, renderer: &iced::Renderer, width: f32) -> f32 {
    let mut tree = iced::advanced::widget::Tree::new(&*page);
    let node = page.as_widget_mut().layout(
        &mut tree,
        renderer,
        &iced::advanced::layout::Limits::new(
            iced::Size::ZERO,
            iced::Size::new(width, f32::INFINITY),
        ),
    );
    node.size().height.ceil()
}

/// A renderer that draws on the CPU, into pictures rather than a window.
fn picture_renderer() -> Option<iced::Renderer> {
    use iced::advanced::renderer::Headless;
    iced::futures::executor::block_on(iced::Renderer::new(
        ui::font::TEXT,
        iced::Pixels(16.0),
        Some("tiny-skia"),
    ))
}

/// Whether the text of `items` starts in a right to left script.
fn reads_right_to_left(items: &[markdown::Item]) -> bool {
    inline::leaves(items)
        .iter()
        .find_map(|(text, _)| *text)
        .is_some_and(|text| {
            let shown: String = text
                .sources()
                .into_iter()
                .map(|source| source.text)
                .collect();
            ui::dir::text_direction(&shown) == Some(true)
        })
}

struct Viewer<'a> {
    /// Each editable paragraph's place among the paragraphs, and where it sits, by its address.
    order: HashMap<usize, (usize, inline::Place)>,
    inline: Option<&'a Inline>,
    caret: iced::Color,
    selection: iced::Color,
    images: &'a HashMap<String, Picture>,
    images_denied: &'a std::collections::HashSet<String>,
    finder: find::Finder<'a>,
    highlights: &'a code::Highlights,
    dark: bool,
    zoom: f32,
    /// What the format bar shows over the selection, while it does.
    formats: Option<Formats>,
    link_id: Id,
    /// The place among the paragraphs of each horizontal rule, in order, where the document can be edited.
    rules: Vec<usize>,
    /// The rules drawn so far, as iced draws them in order.
    ruled: Cell<usize>,
    /// How many task list items the document has, where their boxes can be clicked.
    tasks: Option<usize>,
    /// The task list items drawn so far, in order.
    tasked: Cell<usize>,
    editable: bool,
    /// The bar of the table the caret is in.
    table: Option<TableBar>,
    /// The addresses of the cells of table columns that are empty all the way down, which keep some width.
    lonely: RefCell<HashSet<usize>>,
    /// The font of the document's text.
    font: iced::Font,
    /// The pictures' places among the paragraphs, by the address of their URL in the drawing.
    pictures: HashMap<usize, usize>,
    /// The bar of the selected picture.
    picture: Option<PictureBar>,
    /// On a phone or tablet, where links are followed until the text is edited.
    fingers: bool,
}

/// `text` in runs of whole lines, short enough that only those in view are drawn; a line that is too long is cut.
fn runs(mut text: &str) -> impl Iterator<Item = &str> {
    std::iter::from_fn(move || {
        if text.is_empty() {
            return None;
        }
        let most = text.floor_char_boundary(RUN);
        let (run, rest) = match text[..most].rfind('\n') {
            _ if most == text.len() => (text.strip_suffix('\n').unwrap_or(text), ""),
            Some(end) => (&text[..end], &text[end + 1..]),
            None => text.split_at(most),
        };
        text = rest;
        Some(run.strip_suffix('\r').unwrap_or(run))
    })
}

impl<'a> Viewer<'a> {
    /// A text file as it is written.
    fn plain(&self, written: &'a str, font: iced::Font, size: f32) -> Element<'a, Message> {
        let size = size * EDITOR_SCALE;
        column(runs(written).map(|run| {
            if self.finder.idle() {
                return text(run)
                    .font(font)
                    .size(size)
                    .width(Fill)
                    .wrapping(text::Wrapping::WordOrGlyph)
                    .into();
            }
            let (spans, current) = self.finder.mark(&[text::Span::new(run.to_owned())]);
            let run = rich_text(spans)
                .font(font)
                .size(size)
                .width(Fill)
                .wrapping(text::Wrapping::WordOrGlyph)
                .on_link_click(Message::LinkClicked);
            if current {
                find::current(run)
            } else {
                run.into()
            }
        }))
        .into()
    }

    /// A list item, with its marker on the side its text starts from.
    fn list_item(
        &self,
        settings: markdown::Settings,
        bullet: &'a markdown::Bullet,
        marker: Element<'a, Message>,
    ) -> Element<'a, Message> {
        let (markdown::Bullet::Point { items } | markdown::Bullet::Task { items, .. }) = bullet;
        let content = markdown::view_with(
            items,
            markdown::Settings {
                spacing: settings.spacing * 0.6,
                ..settings
            },
            self,
        );
        if reads_right_to_left(items) {
            iced::widget::row![container(content).width(Fill), marker]
                .spacing(settings.spacing)
                .into()
        } else {
            iced::widget::row![marker, content]
                .spacing(settings.spacing)
                .into()
        }
    }
}

impl Viewer<'_> {
    /// Whether a press selects a horizontal rule or a picture.
    fn picks(&self) -> bool {
        !self.fingers || self.inline.is_some()
    }

    /// Notes the cells of the table's columns that have no text, which would have no width to click.
    fn find_lonely(
        &self,
        settings: markdown::Settings,
        columns: &[markdown::Column],
        rows: &[markdown::Row],
    ) {
        let blank = |text: &markdown::Text| {
            let address = std::ptr::from_ref(text).addr();
            let edited = self.inline.filter(|inline| {
                self.order
                    .get(&address)
                    .is_some_and(|(index, _)| *index == inline.index)
            });
            match edited {
                Some(inline) => inline.leaf.text.is_empty(),
                None => text
                    .spans(settings.style)
                    .iter()
                    .all(|span| span.text.is_empty()),
            }
        };
        let mut lonely = self.lonely.borrow_mut();
        for (at, column) in columns.iter().enumerate() {
            let texts: Vec<&markdown::Text> = inline::leaves(&column.header)
                .into_iter()
                .chain(
                    rows.iter()
                        .filter_map(|row| row.cells().get(at))
                        .flat_map(|cell| inline::leaves(cell)),
                )
                .filter_map(|(text, _)| text)
                .collect();
            if texts.iter().all(|text| blank(text)) {
                lonely.extend(texts.iter().map(|text| std::ptr::from_ref(*text).addr()));
            }
        }
    }

    /// Text with its matches marked, wrapped so the current match can be
    /// scrolled to.
    fn text<'b>(
        &self,
        paragraph: &markdown::Text,
        spans: &[text::Span<'static, markdown::Uri>],
        size: iced::Pixels,
    ) -> Element<'b, Message> {
        self.text_in(paragraph, spans, size, None)
    }

    /// Text as `text` makes it, or with `code` a line of code in that font.
    fn text_in<'b>(
        &self,
        paragraph: &markdown::Text,
        spans: &[text::Span<'static, markdown::Uri>],
        size: iced::Pixels,
        code: Option<iced::Font>,
    ) -> Element<'b, Message> {
        let address = std::ptr::from_ref(paragraph).addr();
        let found = self.order.get(&address).copied();
        let index = found.map(|(index, _)| index);
        let editing = self.inline.filter(|inline| Some(inline.index) == index);
        let spans = match (editing, code) {
            // A line of code keeps its colors while it reads as they were worked out for.
            (Some(inline), Some(_)) => {
                let shown: String = spans.iter().map(|span| span.text.as_ref()).collect();
                if shown == inline.leaf.text {
                    spans.to_vec()
                } else {
                    vec![text::Span::new(inline.leaf.text.clone())]
                }
            }
            (Some(inline), None) => edited_spans(spans, &inline.leaf),
            (None, _) => spans.to_vec(),
        };
        let length = spans.iter().map(|span| span.text.len()).sum();
        let (spans, current) = self.finder.mark(&spans);
        let linked = spans.iter().any(|span| span.link.is_some());
        let mut text = leaf::leaf(spans, size, Message::LinkClicked);
        // A press in a paragraph edits it, so its links are followed with a button.
        if linked && !self.fingers && (index.is_some() || editing.is_some()) {
            text = text.go(go_button());
        }
        if self.fingers
            && let Some(index) = index
        {
            text = text.place(index);
            if self.inline.is_none() {
                text = text.follows();
            }
        }
        match code {
            Some(font) => text = text.font(font).wide(),
            None => text = text.font(self.font),
        }
        // An empty cell is as wide as its column, so it can be clicked without widening it.
        if length == 0 && found.is_some_and(|(_, place)| place.table) {
            text = if self.lonely.borrow().contains(&address) {
                text.min_width(size.0 * 3.0)
            } else {
                text.fill()
            };
        }
        match (index, editing) {
            (_, Some(inline)) => {
                let session = inline.session;
                text = text.editing(leaf::Editing {
                    caret: inline.caret,
                    anchor: inline.anchor,
                    arrive: inline.arrive,
                    session,
                    caret_color: self.caret,
                    selection_color: self.selection,
                    reach: inline.reach.map(|(other, _)| other > inline.index),
                    on_edit: Box::new(move |edit| Message::Inline(session, edit)),
                });
                if let Some(formats) = &self.formats {
                    text = text.bar(format_bar(session, formats, self.link_id.clone()));
                    if formats.linking.is_some() {
                        text = text.bar_keys(move || Message::Link(session, LinkEdit::Cancel));
                    }
                }
            }
            (Some(index), None) => {
                text = text.on_press(move |offset| Message::Press(index, offset));
                if let Some(inline) = self.inline {
                    if let Some((range, through)) = inline.part(index, length) {
                        text = text.selected(range, through, self.selection);
                    }
                    if inline.dragging {
                        let session = inline.session;
                        text = text.sweeping(index > inline.index, move |offset| {
                            Message::Sweep(session, index, offset)
                        });
                    }
                }
            }
            (None, None) => {}
        }
        if current {
            find::current(text)
        } else {
            text.into()
        }
    }
}

/// How many task list items `items` hold, nested ones too.
fn task_count(items: &[markdown::Item]) -> usize {
    items
        .iter()
        .map(|item| match item {
            markdown::Item::List { bullets, .. } => bullets
                .iter()
                .map(|bullet| match bullet {
                    markdown::Bullet::Task { items, .. } => 1 + task_count(items),
                    markdown::Bullet::Point { items } => task_count(items),
                })
                .sum(),
            markdown::Item::Quote(items) => task_count(items),
            _ => 0,
        })
        .sum()
}

/// The button beside a link under the pointer, which follows it.
/// A table with lines between its cells, a border, and a tinted header.
fn lined_table<'a>(
    viewer: &Viewer<'a>,
    settings: markdown::Settings,
    columns: &'a [markdown::Column],
    rows: &'a [markdown::Row],
) -> Element<'a, Message> {
    use iced::widget::table;
    // Text whose letters sit high in its lines goes down by as much, to look centered in its cell.
    let room = settings.spacing.0 / 2.0;
    let lift = -ui::source_editor::fonts::letters_middle(viewer.font) * settings.text_size.0;
    let cell = move |content: Element<'a, Message>| -> Element<'a, Message> {
        container(content)
            .padding(Padding {
                top: (room + lift).max(0.0),
                bottom: (room - lift).max(0.0),
                ..Padding::ZERO
            })
            .into()
    };
    let lined = table::table(
        columns.iter().enumerate().map(move |(index, column)| {
            table::column(
                cell(markdown::items(viewer, settings, &column.header)),
                move |row: &markdown::Row| {
                    cell(match row.cells().get(index) {
                        Some(content) => markdown::items(viewer, settings, content),
                        None => text("").into(),
                    })
                },
            )
            .align_x(match column.alignment {
                pulldown_cmark::Alignment::None | pulldown_cmark::Alignment::Left => {
                    iced::alignment::Horizontal::Left
                }
                pulldown_cmark::Alignment::Center => iced::alignment::Horizontal::Center,
                pulldown_cmark::Alignment::Right => iced::alignment::Horizontal::Right,
            })
            .align_y(iced::alignment::Vertical::Center)
        }),
        rows,
    )
    // In a horizontal scrollable, a first column that fills would be endless.
    .shrink_columns()
    .padding_x(settings.spacing.0)
    .padding_y(0)
    .separator(1)
    .style(|theme: &Theme| {
        let scheme = ui::Scheme::of(theme);
        let line = ui::faded(scheme.outline_variant, 0.5);
        table::Style {
            separator_x: line.into(),
            separator_y: line.into(),
            header: Some(scheme.surface_container_high.into()),
            border: iced::Border {
                color: line,
                width: 1.0,
                radius: ui::shape::SMALL.into(),
            },
        }
    });
    scrollable(lined)
        .direction(scrollable::Direction::Horizontal(
            scrollable::Scrollbar::default(),
        ))
        .spacing(settings.spacing.0 / 2.0)
        .into()
}

/// The bar over the selected picture: its description, and buttons to edit its file, choose another, and delete it.
fn picture_bar<'a>(here: PictureBar) -> Element<'a, Message> {
    let session = here.session;
    let edit = move |edit| Message::Picture(session, edit);
    let tool = |glyph, label, message| {
        component::tip_above(ui::icon_button(glyph).on_press(message), label)
    };
    let field = text_input(&crate::fl!("markdown-image-description"), &here.description)
        .align_x(crate::ui::dir::input_align(&here.description))
        .on_input(move |typed| edit(PictureEdit::Describe(typed)))
        .on_submit(edit(PictureEdit::Described))
        .style(style::bare_field)
        .padding([0, 4])
        .width(220)
        .size(Type::BodyLarge.size())
        .font(Type::BodyLarge.font(false));
    let mut bar = crate::line![].spacing(2).align_y(Center).push(field);
    if here.typing {
        bar = bar.push(tool(
            Icon::Check,
            crate::fl!("markup-apply"),
            edit(PictureEdit::Described),
        ));
    }
    bar = bar.push(component::toolbar_divider());
    if here.file {
        bar = bar.push(tool(
            Icon::Edit,
            crate::fl!("markdown-image-edit"),
            edit(PictureEdit::Open),
        ));
    }
    bar = bar
        .push(tool(
            Icon::PhotoLibrary,
            crate::fl!("markdown-image-replace"),
            Message::ReplacePicture(session),
        ))
        .push(tool(
            Icon::Delete,
            crate::fl!("markdown-image-delete"),
            Message::Inline(session, leaf::Edit::Delete(0..0)),
        ));
    bar_box(bar.padding(crate::ui::dir::padding(0.0, 0.0, 0.0, 8.0)))
}

fn go_button<'b>() -> Element<'b, ()> {
    ui::button(button::Kind::Filled, crate::fl!("markdown-link-go"))
        .size(button::Size::ExtraSmall)
        .height(24.0)
        .on_press(())
        .into()
}

impl<'a> markdown::Viewer<'a, Message> for Viewer<'a> {
    fn on_link_click(url: markdown::Uri) -> Message {
        Message::LinkClicked(url)
    }

    fn table(
        &self,
        settings: markdown::Settings,
        columns: &'a [markdown::Column],
        rows: &'a [markdown::Row],
    ) -> Element<'a, Message> {
        if self.editable {
            self.find_lonely(settings, columns, rows);
        }
        let drawn = lined_table(self, settings, columns, rows);
        if !self.editable {
            return drawn;
        }
        // Framed even without its bar, so the cells keep their state as the caret comes and goes.
        let holds = self.inline.is_some_and(|inline| {
            columns
                .iter()
                .flat_map(|column| inline::leaves(&column.header))
                .chain(
                    rows.iter()
                        .flat_map(|row| row.cells().iter().flat_map(|cell| inline::leaves(cell))),
                )
                .filter_map(|(text, _)| self.order.get(&std::ptr::from_ref(text?).addr()))
                .any(|(index, _)| *index == inline.index)
        });
        let bar = self
            .table
            .filter(|_| holds && self.formats.is_none())
            .map(table_bar);
        framed::Framed::new(drawn, bar).into()
    }

    fn rule(&self, settings: markdown::Settings) -> Element<'a, Message> {
        let nth = self.ruled.get();
        self.ruled.set(nth + 1);
        let Some(&index) = self.rules.get(nth) else {
            return markdown::rule();
        };
        let mut line = rule::Rule::new(markdown::rule(), settings.spacing.0 / 2.0);
        if self.picks() {
            line = line.on_pick(move || Message::PickWhole(index));
        }
        if let Some(inline) = self.inline {
            let session = inline.session;
            if inline.part(index, 0).is_some() {
                line = line.selected(self.selection);
            }
            if inline.index == index {
                line = line.editing(session, move |edit| Message::Inline(session, edit));
            } else if inline.dragging && !inline.leaf.place.table {
                line = line.sweeping(move || Message::Sweep(session, index, 0));
            }
        }
        line.into()
    }

    fn heading(
        &self,
        settings: markdown::Settings,
        level: &'a markdown::HeadingLevel,
        text: &'a markdown::Text,
        index: usize,
    ) -> Element<'a, Message> {
        use markdown::HeadingLevel::{H1, H2, H3, H4, H5, H6};
        let size = match level {
            H1 => settings.h1_size,
            H2 => settings.h2_size,
            H3 => settings.h3_size,
            H4 => settings.h4_size,
            H5 => settings.h5_size,
            H6 => settings.h6_size,
        };
        let top = if index > 0 {
            settings.text_size.0 / 2.0
        } else {
            0.0
        };
        container(self.text(text, &text.spans(settings.style), size))
            .padding(padding::top(top))
            .into()
    }

    fn paragraph(
        &self,
        settings: markdown::Settings,
        text: &markdown::Text,
    ) -> Element<'a, Message> {
        self.text(text, &text.spans(settings.style), settings.text_size)
    }

    fn quote(
        &self,
        settings: markdown::Settings,
        contents: &'a [markdown::Item],
    ) -> Element<'a, Message> {
        let body = column(
            contents
                .iter()
                .enumerate()
                .map(|(index, content)| markdown::item(self, settings, content, index)),
        )
        .spacing(settings.spacing.0);
        let bar = iced::widget::rule::vertical(4);
        // A quote that reads right to left has its bar on the right.
        let quote = if reads_right_to_left(contents) {
            iced::widget::row![container(body).width(Fill), bar]
        } else {
            iced::widget::row![bar, body]
        };
        quote
            .height(iced::Length::Shrink)
            .spacing(settings.spacing.0)
            .into()
    }

    fn unordered_list(
        &self,
        settings: markdown::Settings,
        bullets: &'a [markdown::Bullet],
    ) -> Element<'a, Message> {
        column(bullets.iter().map(|bullet| {
            let marker: Element<'a, Message> = match bullet {
                markdown::Bullet::Point { .. } => {
                    let diameter = (settings.text_size.0 * 0.3).round().max(4.0);
                    let dot = container(iced::widget::space())
                        .width(diameter)
                        .height(diameter)
                        .style(move |theme: &Theme| container::Style {
                            background: Some(ui::Scheme::of(theme).on_surface.into()),
                            border: iced::border::rounded(diameter / 2.0),
                            ..container::Style::default()
                        });
                    self.on_first_line(settings, container(dot).center_x(settings.text_size * 0.5))
                }
                markdown::Bullet::Task { done, .. } => {
                    let nth = self.tasked.get();
                    self.tasked.set(nth + 1);
                    // A box that can't be ticked still looks like one that can.
                    let mut check = iced::widget::checkbox(*done)
                        .size(settings.text_size)
                        .style(|theme, status| {
                            style::checkbox(
                                theme,
                                match status {
                                    iced::widget::checkbox::Status::Disabled { is_checked } => {
                                        iced::widget::checkbox::Status::Active { is_checked }
                                    }
                                    other => other,
                                },
                            )
                        });
                    if let Some(count) = self.tasks {
                        check = check.on_toggle(move |_| Message::ToggleTask(nth, count));
                    }
                    self.on_first_line(settings, check)
                }
            };
            self.list_item(settings, bullet, marker)
        }))
        .spacing(settings.spacing * 0.75)
        .padding([0.0, settings.spacing.0])
        .into()
    }

    fn ordered_list(
        &self,
        settings: markdown::Settings,
        start: u64,
        bullets: &'a [markdown::Bullet],
    ) -> Element<'a, Message> {
        let digits = ((start + bullets.len() as u64).max(1) as f32)
            .log10()
            .ceil();
        column(bullets.iter().enumerate().map(|(index, bullet)| {
            let number = index as u64 + start;
            // A numbered task has no box, but counts among the tasks.
            if let markdown::Bullet::Task { .. } = bullet {
                self.tasked.set(self.tasked.get() + 1);
            }
            // A number before right to left text shows its full stop on its left.
            let (markdown::Bullet::Point { items } | markdown::Bullet::Task { items, .. }) = bullet;
            let (label, align) = if reads_right_to_left(items) {
                (format!(".{number}"), iced::alignment::Horizontal::Left)
            } else {
                (format!("{number}."), iced::alignment::Horizontal::Right)
            };
            // In the text's font, or one standing in where it has no digits, a number sits on the text's baseline.
            let marker = text(label)
                .size(settings.text_size)
                .font(self.font)
                .shaping(iced::widget::text::Shaping::Advanced)
                .align_x(align)
                .width(settings.text_size * ((digits / 2.0).ceil() + 1.0));
            self.list_item(settings, bullet, marker.into())
        }))
        .spacing(settings.spacing * 0.75)
        .into()
    }

    fn code_block(
        &self,
        settings: markdown::Settings,
        language: Option<&'a str>,
        code: &'a str,
        parsed: &'a [markdown::Text],
    ) -> Element<'a, Message> {
        let font = settings.style.code_block_font;
        let highlighted = self.highlights.lines(language, code, self.dark);
        // The document's own lines, never mirrored, each edited as a paragraph is.
        let lines = column((0..highlighted.len().max(parsed.len())).map(|number| {
            let spans = highlighted.get(number).cloned();
            match parsed.get(number) {
                Some(line) => {
                    let spans = spans.unwrap_or_else(|| line.spans(settings.style).to_vec());
                    self.text_in(line, &spans, settings.code_size, Some(font))
                }
                None => {
                    let (spans, current) = self.finder.mark(&spans.unwrap_or_default());
                    let text = rich_text(spans)
                        .font(font)
                        .size(settings.code_size)
                        .on_link_click(Message::LinkClicked);
                    if current {
                        find::current(text)
                    } else {
                        text.into()
                    }
                }
            }
        }));
        container(
            // As wide as the block, so a press beside a short line reaches it.
            scrollable(container(lines).padding(settings.code_size))
                .direction(scrollable::Direction::Horizontal(
                    scrollable::Scrollbar::default()
                        .width(settings.code_size / 2)
                        .scroller_width(settings.code_size / 2),
                ))
                .width(Fill),
        )
        .width(Fill)
        .padding(settings.code_size / 4)
        .style(style::code_block)
        .into()
    }

    fn image(
        &self,
        settings: markdown::Settings,
        url: &'a markdown::Uri,
        _title: &'a str,
        alt: &markdown::Text,
    ) -> Element<'a, Message> {
        let drawn = self.picture_drawn(settings, url, alt);
        let Some(&index) = self.pictures.get(&std::ptr::from_ref(url).addr()) else {
            return drawn;
        };
        let mut whole = rule::Rule::new(drawn, 0.0).over();
        if self.picks() {
            whole = whole.on_pick(move || Message::PickWhole(index));
        }
        let mut bar = None;
        if let Some(inline) = self.inline {
            let session = inline.session;
            if inline.part(index, 0).is_some() {
                whole = whole.selected(self.selection);
            }
            if inline.index == index {
                whole = whole.editing(session, move |edit| Message::Inline(session, edit));
                bar = self.picture.clone().map(picture_bar);
            } else if inline.dragging && !inline.leaf.place.table {
                whole = whole.sweeping(move || Message::Sweep(session, index, 0));
            }
        }
        framed::Framed::new(whole, bar).into()
    }
}

impl<'a> Viewer<'a> {
    /// `marker` beside the first line of a list item, its middle level with the middle of the line's letters.
    fn on_first_line(
        &self,
        settings: markdown::Settings,
        marker: impl Into<Element<'a, Message>>,
    ) -> Element<'a, Message> {
        let line = iced::widget::text::LineHeight::default().to_absolute(settings.text_size);
        let shift =
            2.0 * ui::source_editor::fonts::letters_middle(self.font) * settings.text_size.0;
        container(marker)
            .center_y(line)
            .padding(Padding {
                top: shift.max(0.0),
                bottom: (-shift).max(0.0),
                ..Padding::ZERO
            })
            .into()
    }

    /// A picture as it is drawn, or its description while it isn't loaded.
    fn picture_drawn(
        &self,
        settings: markdown::Settings,
        url: &'a markdown::Uri,
        alt: &markdown::Text,
    ) -> Element<'a, Message> {
        match self.images.get(url) {
            // At its own size, grown with the text, and no wider than the
            // page.
            Some(picture) => container(
                image(picture.handle.clone())
                    .content_fit(iced::ContentFit::ScaleDown)
                    .width(Fill),
            )
            .id(PICTURE)
            .max_width(picture.width * self.zoom)
            .into(),
            None => {
                let text = rich_text(alt.spans(settings.style)).on_link_click(Message::LinkClicked);
                let shown: Element<'a, Message> = if self.images_denied.contains(url) {
                    column![
                        text,
                        ui::button(
                            ui::button::Kind::Text,
                            crate::fl!("markdown-pictures-allow")
                        )
                        .on_press(Message::AllowPictures),
                    ]
                    .spacing(settings.spacing.0 / 2.0)
                    .into()
                } else {
                    text.into()
                };
                container(shown).padding(settings.spacing.0).into()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_file_is_drawn_whole_in_short_runs() {
        let written = "One line of the file.\n\n".repeat(500) + "The end";
        let drawn: Vec<&str> = runs(&written).collect();
        assert!(drawn.len() > 1 && drawn.iter().all(|run| run.len() <= RUN));
        assert_eq!(drawn.join("\n"), written);
        let long = "é".repeat(RUN);
        assert_eq!(runs(&long).collect::<String>(), long);
        assert_eq!(runs("").count(), 0);
    }

    #[test]
    fn local_targets_resolve_against_the_document() {
        let document = Path::new("/notes/readme.md");
        assert_eq!(
            local_target(document, "images/a.png"),
            Some(PathBuf::from("/notes/images/a.png"))
        );
        assert_eq!(
            local_target(document, "other.md#section"),
            Some(PathBuf::from("/notes/other.md"))
        );
        assert_eq!(
            local_target(document, "file:///tmp/x.md"),
            Some(PathBuf::from("/tmp/x.md"))
        );
        assert_eq!(local_target(document, "https://example.org/a.png"), None);
        assert_eq!(local_target(document, "mailto:someone@example.org"), None);
        assert_eq!(local_target(document, "#heading"), None);
    }

    #[test]
    fn pictures_are_written_from_the_document() {
        // An absolute path starts with a drive on Windows.
        let drive = if cfg!(windows) { "C:" } else { "" };
        let path = |path: &str| PathBuf::from(format!("{drive}{path}"));
        let document = path("/notes/trip/readme.md");
        assert_eq!(
            picture_address(&document, &path("/notes/trip/cat.png")),
            "cat.png"
        );
        assert_eq!(
            picture_address(&document, &path("/notes/trip/images/cat.png")),
            "images/cat.png"
        );
        assert_eq!(
            picture_address(&document, &path("/notes/cat.png")),
            "../cat.png"
        );
        assert_eq!(
            picture_address(&document, &path("/srv/cat.png")),
            format!("{drive}/srv/cat.png")
        );
    }

    #[test]
    fn host_names_are_web_addresses() {
        assert_eq!(web_address("prev.run"), Some("https://prev.run".into()));
        assert_eq!(
            web_address("www.example.org/a?b#c"),
            Some("https://www.example.org/a?b#c".into())
        );
        assert_eq!(web_address("images/a.png"), None);
        assert_eq!(web_address("./prev.run"), None);
        assert_eq!(web_address("https://prev.run"), None);
        assert_eq!(web_address("#heading"), None);
        assert_eq!(web_address("v1.2"), None);
    }

    #[test]
    fn tall_pictures_scale_down_to_fit() {
        assert_eq!(fitting_scale(1000.0, 2.0), 2.0);
        assert_eq!(fitting_scale(16383.0, 2.0), 1.0);
        assert!(fitting_scale(40000.0, 1.0) * 40000.0 <= PICTURE_SIDE);
    }

    #[test]
    fn finds_nested_images() {
        let source = "![one](a.png)\n\n> ![two](b.png)\n\n- item\n\n  ![three](c.svg)\n";
        let items: Vec<markdown::Item> = markdown::parse(source).collect();
        let mut urls = Vec::new();
        image_urls(&items, &mut urls);
        assert_eq!(urls, ["a.png", "b.png", "c.svg"]);
    }

    #[test]
    fn edits_are_drawn_away_from_the_editor_one_at_a_time() {
        use iced::widget::text_editor::{Action, Edit};
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("notes.md");
        let (mut window, _) = MarkdownWindow::open(path, Kind::Markdown, Editing::default());
        let _ = window.update(Message::Loaded(0, Ok("one\n".to_owned())));
        let _ = window.update(Message::ToggleSource);
        let typed = |window: &mut MarkdownWindow, character| {
            let _ = window.update(Message::Source(source_editor::Message::Action(
                Action::Edit(Edit::Insert(character)),
            )));
        };
        let drawing = |text: &str| Some(Drawing::of(text, Kind::Markdown));

        typed(&mut window, 'a');
        let first = window.drawing.expect("an edit starts a drawing");
        // Typing on while it runs starts no other.
        typed(&mut window, 'b');
        assert_eq!(window.drawing, Some(first));
        // Its end shows it, and starts a drawing of the newest text.
        let _ = window.drawn(first, 1, drawing("aone\n"));
        assert_eq!(window.drawn, 1);
        let second = window.drawing.expect("the newest text is drawn next");
        assert_ne!(second, first);
        let _ = window.drawn(second, 2, drawing("abone\n"));
        assert_eq!((window.drawn, window.drawing), (2, None));
        assert_eq!(window.counts, (1, 1));

        // A drawing that ends after the source is hidden is of an older text and dropped.
        typed(&mut window, 'c');
        let third = window.drawing.expect("a drawing starts");
        let _ = window.update(Message::ToggleSource);
        let _ = window.drawn(third, 3, drawing("stale words here\n"));
        assert_eq!(window.counts, (1, 1));
        assert_eq!(window.drawing, None);
    }

    #[test]
    fn a_text_read_before_the_last_save_is_no_change_made_elsewhere() {
        use iced::widget::text_editor::{Action, Edit};
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("notes.txt");
        let (mut window, _) = MarkdownWindow::open(path, Kind::Text, Editing::default());
        let _ = window.update(Message::Loaded(0, Ok("one".to_owned())));
        let typed = |window: &mut MarkdownWindow, character| {
            let _ = window.update(Message::Source(source_editor::Message::Action(
                Action::Edit(Edit::Insert(character)),
            )));
            let source = window.source.as_mut().unwrap();
            let (_, revision, _) = source.start_save();
            revision
        };
        let first = typed(&mut window, 'a');
        let _ = window.update(Message::Saved(first, Ok(())));
        let second = typed(&mut window, 'b');
        let text = |window: &MarkdownWindow| window.source.as_ref().unwrap().editor.text();

        let _ = window.update(Message::Loaded(2, Ok("aone".to_owned())));
        assert_eq!((window.notice(), text(&window).as_str()), (None, "abone"));
        let _ = window.update(Message::Saved(second, Ok(())));
        let _ = window.update(Message::Loaded(1, Ok("aone".to_owned())));
        assert_eq!((window.notice(), text(&window).as_str()), (None, "abone"));

        let _ = window.update(Message::Loaded(2, Ok("other".to_owned())));
        assert_eq!(text(&window), "other");
    }
}
