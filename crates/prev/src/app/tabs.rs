//! Tabs: what each window shows. A window has one tab or more; while it
//! has one, nothing of tabs shows and the window is that document's, as
//! before there were tabs. Every message about a document names its tab,
//! so work goes on in tabs behind others, and in ones that move to
//! another window.

use std::path::PathBuf;

use iced::keyboard::Modifiers;
use iced::widget::{container, space};
use iced::window;
use iced::{Center, Element, Fill, Size, Task};
use prev::filetype::FileKind;
use prev::recents;
use prev::shortcuts::{self, Action};
use prev::ui::{self, Icon, Type, component, popover, style};

use super::split::{Link, Split};
use super::tab_strip::{self, Entry, Gesture};
use prev::tools::TabId;

use super::{Content, Document, Message, Prev, keep, load_recent};

/// A document, or the start page, in a window.
pub(super) struct Tab {
    pub(super) window: window::Id,
    pub(super) content: Content,
    pub(super) notice: Option<String>,
    /// The assistant panel, when open, with the tab's chat.
    pub(super) assistant: Option<ui::assistant::Panel>,
    /// How often the document was written when its copy was last saved on.
    pub(super) writes: u64,
}

/// A window on the desktop.
pub(super) struct Window {
    /// In the order the strip shows them. Never empty, but for a window
    /// about to close whose tabs went elsewhere.
    pub(super) tabs: Vec<TabId>,
    /// The tab in front.
    pub(super) front: TabId,
    /// The tab in front with another beside it, in Split View.
    pub(super) split: Option<Split>,
    pub(super) fullscreen: bool,
    /// The `wl_surface`, window or content view pointer, used to match
    /// drag events to windows.
    pub(super) surface: Option<usize>,
    /// The tab something is dragged over.
    pub(super) drag_hover: Option<TabId>,
    /// The settings dialog, shown over this window.
    pub(super) settings_open: bool,
    /// The menu at the end of the tab strip.
    pub(super) menu_open: bool,
    /// The user closed the window, and a tab asked about markup that
    /// would be lost: the rest closes once they answer to let it go.
    pub(super) closing: bool,
    /// The window's size, for telling when the pointer leaves it.
    pub(super) size: Size,
    pub(super) scale: f32,
    /// Whether the pointer is over the window, for floating toolbars.
    pub(super) pointer_inside: bool,
    /// The height of the system title bar over the window's content, which
    /// prev leaves room for in its chrome color: on macOS, where the bar is
    /// transparent; zero elsewhere and in full screen.
    pub(super) title_bar: f32,
}

impl Window {
    fn new(front: TabId, size: Size) -> Self {
        Self {
            tabs: vec![front],
            front,
            fullscreen: false,
            surface: None,
            split: None,
            drag_hover: None,
            settings_open: false,
            menu_open: false,
            closing: false,
            size,
            scale: 1.0,
            pointer_inside: true,
            title_bar: 0.0,
        }
    }

    /// Whether the window shows its tabs.
    pub(super) fn has_strip(&self) -> bool {
        self.tabs.len() > 1
    }

    /// The tabs that show, from the left.
    pub(super) fn shown(&self) -> Vec<TabId> {
        match &self.split {
            Some(split) => split.panes.to_vec(),
            None => vec![self.front],
        }
    }

    /// The tab beside the one in front.
    pub(super) fn beside(&self) -> Option<TabId> {
        self.split.as_ref()?.beside(self.front)
    }

    /// The tab at `x` in the window.
    pub(super) fn tab_at(&self, x: f32) -> TabId {
        let over = |tab: &TabId| {
            keep::bounds(*tab).is_some_and(|bounds| x >= bounds.x && x < bounds.x + bounds.width)
        };
        self.beside().filter(over).unwrap_or(self.front)
    }

    /// The tab that comes to the front when `tab` leaves: the one beside
    /// it, the next one, or the one before the last.
    fn after(&self, tab: TabId) -> Option<TabId> {
        if let Some(beside) = self.split.as_ref().and_then(|split| split.beside(tab)) {
            return Some(beside);
        }
        let place = self.tabs.iter().position(|other| *other == tab)?;
        self.tabs
            .get(place + 1)
            .or_else(|| self.tabs.get(place.checked_sub(1)?))
            .copied()
    }
}

/// Moves the item at `from` to `to`, those between closing up.
fn shift<T>(items: &mut Vec<T>, from: usize, to: usize) {
    if from < items.len() {
        let item = items.remove(from);
        items.insert(to.min(items.len()), item);
    }
}

/// Where files being opened go.
pub(super) struct Spot {
    /// The window they get tabs in; without one, each gets its own.
    window: Option<window::Id>,
    /// A start page the first of them takes the place of.
    start: Option<TabId>,
    /// Whether the files after the first join its window.
    together: bool,
}

/// Runs `act` on the PDF, images or text a tab shows.
macro_rules! each_document {
    ($content:expr, $document:ident => $act:expr) => {
        if let Content::Document(document) = $content {
            if let Some($document) = document.pdf.as_deref_mut() {
                $act;
            }
            if let Some($document) = document.images.as_deref_mut() {
                $act;
            }
            if let Some($document) = document.markdown.as_deref_mut() {
                $act;
            }
        }
    };
}

impl Tab {
    pub(super) fn show_fullscreen(&mut self, fullscreen: bool) {
        each_document!(&mut self.content, document => document.set_fullscreen(fullscreen));
    }

    /// Whether the document's toolbar ends with the window's buttons,
    /// where the desktop draws none.
    fn show_window_buttons(&mut self, shown: bool) {
        each_document!(&mut self.content, document => document.set_window_buttons(shown));
    }

    pub(super) fn show_assistant(&mut self, shown: bool) {
        each_document!(&mut self.content, document => document.set_assistant_shown(shown));
    }

    fn set_pointer_inside(&mut self, inside: bool) {
        each_document!(&mut self.content, document => document.set_pointer_inside(inside));
    }

    pub(super) fn set_modifiers(&mut self, modifiers: Modifiers) {
        if let Content::Document(document) = &mut self.content {
            if let Some(pdf) = document.pdf.as_mut() {
                pdf.set_modifiers(modifiers);
            }
            if let Some(images) = document.images.as_mut() {
                images.set_modifiers(modifiers);
            }
        }
    }

    /// Something is dragged over the tab at this point of the window, or
    /// has left it.
    pub(super) fn drag_over(&mut self, at: Option<(f32, f32)>) {
        if let Content::Document(Document { pdf: Some(pdf), .. }) = &mut self.content {
            pdf.drag_over(at);
        }
    }

    /// Where the tab's left edge is in its window, for what lands on the
    /// sidebar.
    pub(super) fn set_left(&mut self, left: f32) {
        if let Content::Document(document) = &mut self.content {
            if let Some(pdf) = document.pdf.as_deref_mut() {
                pdf.set_left(left);
            }
            if let Some(images) = document.images.as_deref_mut() {
                images.set_left(left);
            }
        }
    }

    pub(super) fn in_slideshow(&self) -> bool {
        matches!(
            &self.content,
            Content::Document(Document { pdf: Some(pdf), .. }) if pdf.in_slideshow()
        )
    }

    fn glyph(&self) -> Icon {
        match &self.content {
            Content::Start => Icon::Add,
            Content::Document(document) if document.images.is_some() => Icon::Image,
            Content::Document(document) => super::kind_icon(match document.kind {
                Ok(Some(kind)) => kind,
                _ => FileKind::Text,
            }),
        }
    }
}

impl Spot {
    /// A window for each file.
    pub(super) fn own_window() -> Self {
        Self {
            window: None,
            start: None,
            together: false,
        }
    }
}

impl Prev {
    /// The window `tab` is in.
    pub(super) fn window_of(&self, tab: TabId) -> Option<window::Id> {
        Some(self.tabs.get(&tab)?.window)
    }

    /// The tab in front in window `id`.
    pub(super) fn front(&self, id: window::Id) -> Option<TabId> {
        let front = self.windows.get(&id)?.front;
        self.tabs.contains_key(&front).then_some(front)
    }

    /// The window that has the focus or had it last, else the first.
    pub(super) fn focused_window(&self) -> Option<window::Id> {
        self.focused
            .filter(|id| self.windows.contains_key(id))
            .or_else(|| self.windows.keys().next().copied())
    }

    /// The tab the user is at.
    pub(super) fn focused_tab(&self) -> Option<TabId> {
        self.front(self.focused_window()?)
    }

    /// The tab at `x` in window `id`.
    pub(super) fn tab_at(&self, id: window::Id, x: f32) -> Option<TabId> {
        Some(self.windows.get(&id)?.tab_at(x))
    }

    /// Whether `tab` is in front in the window with the focus.
    pub(super) fn has_focus(&self, tab: TabId) -> bool {
        self.focused.and_then(|id| self.front(id)) == Some(tab)
    }

    /// Whether `tab` is among others in its window.
    pub(super) fn has_company(&self, tab: TabId) -> bool {
        self.window_of(tab)
            .and_then(|id| self.windows.get(&id))
            .is_some_and(Window::has_strip)
    }

    /// Whether `y` in window `id` is over its tabs.
    pub(super) fn is_over_strip(&self, id: window::Id, y: f32) -> bool {
        self.windows.get(&id).is_some_and(|window| {
            window.has_strip() && y >= 0.0 && y < window.title_bar + tab_strip::HEIGHT
        })
    }

    // Opening.

    /// Where files opened from `tab`, or from outside prev without one,
    /// go: with the tabs where the user has some, or wants them; else into
    /// windows of their own.
    pub(super) fn spot(&self, tab: Option<TabId>) -> Spot {
        let from = tab.filter(|tab| self.has_company(*tab));
        let window = match from {
            Some(tab) => self.window_of(tab),
            None if self.settings.open_in_tabs => tab
                .and_then(|tab| self.window_of(tab))
                .or_else(|| self.focused_window())
                // A start window is small, and closes as files open.
                .filter(|id| !self.is_start_window(*id)),
            None => None,
        };
        let start = window.and_then(|id| self.start_page(id, from.or_else(|| self.front(id))));
        Spot {
            window,
            start,
            together: window.is_some() || self.settings.open_in_tabs,
        }
    }

    /// The spot for files let go over window `id`'s tabs.
    pub(super) fn spot_among_tabs(&self, id: window::Id) -> Spot {
        Spot {
            window: Some(id),
            start: self.start_page(id, self.front(id)),
            together: true,
        }
    }

    /// The start page that a file opened from `tab` in window `id` takes the
    /// place of: its own, or one beside it.
    fn start_page(&self, id: window::Id, tab: Option<TabId>) -> Option<TabId> {
        let split = self.windows.get(&id)?.split.as_ref();
        let beside = split.zip(tab).and_then(|(split, tab)| split.beside(tab));
        [tab, beside]
            .into_iter()
            .flatten()
            .find(|tab| self.shows_start(*tab))
    }

    pub(super) fn shows_start(&self, tab: TabId) -> bool {
        self.tabs
            .get(&tab)
            .is_some_and(|tab| matches!(tab.content, Content::Start))
    }

    /// Whether window `id` shows the start page and nothing else.
    pub(super) fn is_start_window(&self, id: window::Id) -> bool {
        self.windows
            .get(&id)
            .is_some_and(|window| !window.has_strip() && self.shows_start(window.front))
    }

    /// Shows `content` at `spot`, returning the tab it is in.
    pub(super) fn place(&mut self, content: Content, spot: &mut Spot) -> (TabId, Task<Message>) {
        if let Some(tab) = spot.start.take()
            && let Some(start) = self.tabs.get_mut(&tab)
        {
            start.content = content;
            let assistant = start.assistant.as_ref().is_some_and(|panel| panel.open);
            start.show_assistant(assistant);
            return (tab, self.show(tab));
        }
        let tab = TabId::new();
        keep::opened(tab);
        let (window, opened) = match spot.window.filter(|id| self.windows.contains_key(id)) {
            Some(id) => (id, Task::none()),
            None => {
                let size = match content {
                    Content::Start => Size::new(640.0, 480.0),
                    Content::Document(_) => Size::new(900.0, 700.0),
                };
                let (id, opened) = self.open_window(tab, size);
                if spot.together {
                    spot.window = Some(id);
                }
                (id, opened)
            }
        };
        self.tabs.insert(
            tab,
            Tab {
                window,
                content,
                notice: None,
                assistant: None,
                writes: 0,
            },
        );
        (tab, Task::batch([opened, self.join(tab, window)]))
    }

    /// Opens a window for `tab`.
    fn open_window(&mut self, tab: TabId, size: Size) -> (window::Id, Task<Message>) {
        let (id, opened) = window::open(super::window_settings(size));
        self.windows.insert(id, Window::new(tab, size));
        (id, opened.map(Message::WindowOpened))
    }

    /// Puts `tab` in window `id`, after the tab in front, and in front.
    fn join(&mut self, tab: TabId, id: window::Id) -> Task<Message> {
        if let Some(window) = self.windows.get_mut(&id)
            && !window.tabs.contains(&tab)
        {
            let place = window
                .tabs
                .iter()
                .position(|other| *other == window.front)
                .map_or(window.tabs.len(), |place| place + 1);
            window.tabs.insert(place, tab);
        }
        if let Some(tab) = self.tabs.get_mut(&tab) {
            tab.window = id;
        }
        let scale = self.windows.get(&id).map_or(1.0, |window| window.scale);
        let scaled = self.scale_tab(tab, scale);
        Task::batch([scaled, self.show(tab)])
    }

    /// Draws `tab` for a screen with `scale` device pixels per pixel.
    pub(super) fn scale_tab(&mut self, tab: TabId, scale: f32) -> Task<Message> {
        Task::batch([
            self.with_pdf(tab, |pdf| pdf.set_device_scale(scale)),
            self.with_images(tab, |images| images.set_device_scale(scale)),
        ])
    }

    /// Where files go with one window: in it, or in windows of other processes.
    pub(super) fn keep_to_window(
        &mut self,
        paths: Vec<PathBuf>,
        spot: Spot,
    ) -> (Vec<PathBuf>, Spot) {
        let Some(id) = self.windows.keys().next().copied() else {
            return (paths, spot);
        };
        if spot.window.is_some() {
            return (paths, spot);
        }
        let start = self.is_start_window(id);
        let paths = if spot.together {
            paths
        } else {
            self.open_elsewhere(paths, start)
        };
        (paths, self.spot_among_tabs(id))
    }

    // Moving about.

    /// Brings `tab` to the front in its window.
    pub(super) fn show(&mut self, tab: TabId) -> Task<Message> {
        let Some(id) = self.window_of(tab) else {
            return Task::none();
        };
        let Some(window) = self.windows.get_mut(&id) else {
            return Task::none();
        };
        let before = std::mem::replace(&mut window.front, tab);
        // In Split View it takes the side of the one that was in front.
        if let Some(split) = window.split.as_mut().filter(|split| !split.has(tab)) {
            split.replace(before, tab);
        }
        let stays = window.shown().contains(&before);
        window.menu_open = false;
        keep::lead(tab);
        self.tell_tabs(id);
        let hidden = self.with_pdf(before, |pdf| pdf.set_shown(stays));
        let shown = self.with_pdf(tab, |pdf| pdf.set_shown(true));
        Task::batch([hidden, shown])
    }

    // Split View.

    /// Shows the tab after `tab` beside it, or a new one when it is the
    /// only one; or goes back to `tab` alone.
    pub(super) fn toggle_split(&mut self, tab: TabId) -> Task<Message> {
        let Some(id) = self.window_of(tab) else {
            return Task::none();
        };
        let Some(window) = self.windows.get_mut(&id) else {
            return Task::none();
        };
        window.menu_open = false;
        if let Some(split) = window.split.take() {
            let hidden = split.beside(window.front);
            return match hidden {
                Some(hidden) => self.with_pdf(hidden, |pdf| pdf.set_shown(false)),
                None => Task::none(),
            };
        }
        let other = window.after(tab);
        let place = |tabs: &[TabId], tab| tabs.iter().position(|other| *other == tab);
        let (other, opened) = match other {
            Some(other) => (other, Task::none()),
            None if self.shows_start(tab) => return Task::none(),
            None => {
                let mut spot = Spot {
                    window: Some(id),
                    start: None,
                    together: true,
                };
                self.place(Content::Start, &mut spot)
            }
        };
        if let Some(window) = self.windows.get_mut(&id) {
            let [left, right] = if place(&window.tabs, other) < place(&window.tabs, tab) {
                [other, tab]
            } else {
                [tab, other]
            };
            window.split = Some(Split::new(left, right));
        }
        self.tell_tabs(id);
        let shown = [tab, other].map(|tab| self.with_pdf(tab, |pdf| pdf.set_shown(true)));
        Task::batch([opened, Task::batch(shown)])
    }

    /// Goes to the tab beside `tab`.
    pub(super) fn other_side(&mut self, tab: TabId) -> Task<Message> {
        let beside = self
            .window_of(tab)
            .and_then(|id| self.windows.get(&id)?.beside());
        match beside {
            Some(beside) => self.show(beside),
            None => Task::none(),
        }
    }

    pub(super) fn split_moved(&mut self, id: window::Id, share: f32) {
        if let Some(split) = self
            .windows
            .get_mut(&id)
            .and_then(|window| window.split.as_mut())
        {
            split.share = share;
        }
    }

    pub(super) fn toggle_link_scrolling(&mut self) {
        self.settings.link_scrolling = !self.settings.link_scrolling;
        for window in self.windows.values_mut() {
            window.menu_open = false;
            if let Some(split) = &mut window.split {
                split.link = Link::default();
            }
        }
        self.save_settings();
    }

    /// Where the sides of `split` are scrolled to, in pages or parts of the
    /// document, if the two can scroll together.
    fn readings(&self, split: &Split) -> Option<[Option<f32>; 2]> {
        let document = |tab: TabId| match &self.tabs.get(&tab)?.content {
            Content::Document(document) => Some(document),
            Content::Start => None,
        };
        let [left, right] = split.panes.map(document);
        let (left, right) = (left?, right?);
        match (&left.pdf, &right.pdf, &left.markdown, &right.markdown) {
            (Some(left), Some(right), ..) => Some([left.reading(), right.reading()]),
            (_, _, Some(left), Some(right)) if left.scrolls() && right.scrolls() => {
                Some([left.reading(), right.reading()])
            }
            _ => None,
        }
    }

    /// Scrolls the other side of split windows along with the one the user
    /// scrolls.
    pub(super) fn follow(&mut self) -> Task<Message> {
        if !self.settings.link_scrolling {
            return Task::none();
        }
        let mut moves = Vec::new();
        for id in self.windows.keys().copied().collect::<Vec<_>>() {
            let Some(places) = self
                .windows
                .get(&id)
                .and_then(|window| self.readings(window.split.as_ref()?))
            else {
                continue;
            };
            let Some(window) = self.windows.get_mut(&id) else {
                continue;
            };
            let front = window.front;
            let Some(split) = &mut window.split else {
                continue;
            };
            let leader = keep::leader()
                .filter(|tab| split.has(*tab))
                .unwrap_or(front);
            let lead = usize::from(split.panes[1] == leader);
            if let Some(place) = split.link.follow(places, lead) {
                moves.push((split.panes[1 - lead], place));
            }
        }
        let moves = moves.into_iter().map(|(tab, place)| {
            let pdf = self.with_pdf(tab, |pdf| pdf.read_at(place));
            let markdown = self.markdown_mut(tab).map_or_else(Task::none, |document| {
                document
                    .read_at(place)
                    .map(move |message| Message::Markdown(tab, message))
            });
            Task::batch([pdf, markdown])
        });
        Task::batch(moves)
    }

    /// Brings `tab`, and the window it is in, to the front.
    pub(super) fn bring_forward(&mut self, tab: TabId) -> Task<Message> {
        let Some(id) = self.window_of(tab) else {
            return Task::none();
        };
        Task::batch([self.show(tab), bring_forward(id)])
    }

    /// Tells what window `id` shows how the window is.
    pub(super) fn tell_tabs(&mut self, id: window::Id) {
        let Some(window) = self.windows.get(&id) else {
            return;
        };
        for tab in &window.tabs {
            if let Some(tab) = self.tabs.get_mut(tab) {
                tab.show_fullscreen(window.fullscreen);
                // The strip has them.
                tab.show_window_buttons(!window.has_strip());
                tab.set_modifiers(self.modifiers);
                tab.set_pointer_inside(window.pointer_inside);
            }
        }
    }

    /// Shows the tab `step` places from the one in front of `tab`'s
    /// window, around the ends.
    pub(super) fn step_tab(&mut self, tab: TabId, step: isize) -> Task<Message> {
        let Some(window) = self
            .window_of(tab)
            .and_then(|id| self.windows.get(&id))
            .filter(|window| window.has_strip())
        else {
            return Task::none();
        };
        let Some(place) = window.tabs.iter().position(|other| *other == window.front) else {
            return Task::none();
        };
        let next = (place as isize + step).rem_euclid(window.tabs.len() as isize);
        self.show(window.tabs[next as usize])
    }

    /// A tab with the start page, to open a file in.
    pub(super) fn new_tab(&mut self, id: window::Id) -> Task<Message> {
        let mut spot = Spot {
            window: Some(id),
            start: None,
            together: true,
        };
        let (_, task) = self.place(Content::Start, &mut spot);
        Task::batch([task, load_recent()])
    }

    /// Takes `tab` out of its window, which closes when that was its last.
    fn leave(&mut self, tab: TabId) -> Task<Message> {
        let Some(id) = self.window_of(tab) else {
            return Task::none();
        };
        let Some(window) = self.windows.get_mut(&id) else {
            return Task::none();
        };
        let next = window.after(tab);
        if window.split.as_ref().is_some_and(|split| split.has(tab)) {
            window.split = None;
        }
        window.tabs.retain(|other| *other != tab);
        match next {
            Some(next) if window.front == tab => self.show(next),
            Some(_) => {
                self.tell_tabs(id);
                Task::none()
            }
            None => window::close(id),
        }
    }

    /// Gives `tab` a window of its own.
    pub(super) fn tear_off(&mut self, tab: TabId) -> Task<Message> {
        if !self.has_company(tab) {
            return Task::none();
        }
        if self.one_window {
            return self.move_to_window(tab);
        }
        let size = self
            .window_of(tab)
            .and_then(|id| self.windows.get(&id))
            .filter(|window| !window.fullscreen)
            .map_or(Size::new(900.0, 700.0), |window| window.size);
        let left = self.leave(tab);
        let (id, opened) = self.open_window(tab, size);
        Task::batch([left, opened, self.join(tab, id)])
    }

    /// Opens the files of `tab` in another window, and closes it here once its edits are in them.
    fn move_to_window(&mut self, tab: TabId) -> Task<Message> {
        if self
            .images_mut(tab)
            .is_some_and(|images| !images.request_close())
        {
            return self.show(tab);
        }
        let (task, settled) = self.settle(tab);
        if let Some((path, place)) = self.place_to_keep(tab) {
            recents::left_at(&path, place);
        }
        let paths = self.copied_in(tab);
        if !settled || paths.is_empty() || !super::copies::open_in_window(&paths) {
            return Task::batch([task, self.show(tab)]);
        }
        Task::batch([task, self.drop_tab(tab)])
    }

    /// Brings every window's tabs into the window of `tab`, which stays in
    /// front.
    pub(super) fn merge_windows(&mut self, tab: TabId) -> Task<Message> {
        let Some(id) = self.window_of(tab) else {
            return Task::none();
        };
        let others: Vec<window::Id> = self
            .windows
            .keys()
            .copied()
            .filter(|other| *other != id)
            .collect();
        let scale = self.windows.get(&id).map_or(1.0, |window| window.scale);
        let mut tasks = Vec::new();
        for other in others {
            let Some(window) = self.windows.get_mut(&other) else {
                continue;
            };
            for moved in std::mem::take(&mut window.tabs) {
                // A start page among documents is of no use.
                if self.shows_start(moved) {
                    tasks.push(self.forget(moved));
                    continue;
                }
                if let Some(tab) = self.tabs.get_mut(&moved) {
                    tab.window = id;
                }
                if let Some(window) = self.windows.get_mut(&id) {
                    window.tabs.push(moved);
                }
                tasks.push(self.scale_tab(moved, scale));
                tasks.push(self.with_pdf(moved, |pdf| pdf.set_shown(false)));
            }
            tasks.push(window::close(other));
        }
        self.tell_tabs(id);
        Task::batch(tasks)
    }

    /// The user did something with the tabs of window `id`.
    pub(super) fn tab_gesture(&mut self, id: window::Id, gesture: Gesture) -> Task<Message> {
        match gesture {
            Gesture::Show(tab) => self.show(tab),
            Gesture::Close(tab) => self.close_tab(tab),
            Gesture::TearOff(tab) => self.tear_off(tab),
            Gesture::Move(tab, place) => {
                if let Some(window) = self.windows.get_mut(&id)
                    && let Some(from) = window.tabs.iter().position(|other| *other == tab)
                {
                    shift(&mut window.tabs, from, place);
                }
                Task::none()
            }
        }
    }

    // Closing.

    /// Closes `tab`, and its window when it is the last there, unless
    /// markup would be lost: then the tab asks first.
    pub(super) fn close_tab(&mut self, tab: TabId) -> Task<Message> {
        if self
            .images_mut(tab)
            .is_some_and(|images| !images.request_close())
        {
            return self.show(tab);
        }
        self.drop_tab(tab)
    }

    /// Closes `tab` without asking.
    pub(super) fn drop_tab(&mut self, tab: TabId) -> Task<Message> {
        let Some(id) = self.window_of(tab) else {
            return Task::none();
        };
        let (task, settled) = self.settle(tab);
        if !settled {
            return Task::batch([task, self.show(tab)]);
        }
        if !self.has_company(tab) {
            return window::close(id);
        }
        let closing = self.windows.get(&id).is_some_and(|window| window.closing);
        let left = self.leave(tab);
        let gone = self.forget(tab);
        // The user was closing the window when this tab asked.
        let rest = if closing {
            self.close_window(id)
        } else {
            Task::none()
        };
        Task::batch([left, gone, rest])
    }

    /// Closes window `id` with its tabs, unless markup in one would be
    /// lost: then those ask first, and the first of them shows.
    pub(super) fn close_window(&mut self, id: window::Id) -> Task<Message> {
        let mut asking = self.asking_to_close(|tab| tab.window == id);
        let (task, unsettled) = self.settle_all(|tab| tab.window == id);
        asking.extend(unsettled);
        if let Some(window) = self.windows.get_mut(&id) {
            window.closing = !asking.is_empty();
        }
        match asking.first() {
            Some(tab) => Task::batch([task, self.show(*tab)]),
            None => window::close(id),
        }
    }

    /// Has the tabs `among` picks ask about markup that would be lost if
    /// they closed, and returns those that do.
    pub(super) fn asking_to_close(&mut self, among: impl Fn(&Tab) -> bool) -> Vec<TabId> {
        self.tabs
            .iter_mut()
            .filter(|(_, tab)| among(tab))
            .filter_map(|(id, tab)| match &mut tab.content {
                Content::Document(Document {
                    images: Some(images),
                    ..
                }) => (!images.request_close()).then_some(*id),
                _ => None,
            })
            .collect()
    }

    /// The user answered the question of `tab` by keeping it: its window
    /// stays open, and its other tabs stop asking.
    pub(super) fn keep_open(&mut self, tab: TabId) {
        let Some(id) = self.window_of(tab) else {
            return;
        };
        let Some(window) = self.windows.get_mut(&id) else {
            return;
        };
        if !std::mem::take(&mut window.closing) {
            return;
        }
        for tab in self.tabs.values_mut().filter(|tab| tab.window == id) {
            if let Content::Document(Document {
                images: Some(images),
                ..
            }) = &mut tab.content
            {
                images.stop_asking_to_close();
            }
        }
    }

    /// Lets go of a closed tab: its place in the document is kept and
    /// edits not yet saved are written.
    pub(super) fn forget(&mut self, tab: TabId) -> Task<Message> {
        self.tab_gone(tab);
        if let Some((path, place)) = self.place_to_keep(tab) {
            recents::left_at(&path, place);
        }
        for path in self.copied_in(tab) {
            self.let_copy_go(&path);
        }
        keep::closed(tab);
        let flush = self.tabs.remove(&tab).and_then(|tab| match tab.content {
            Content::Document(Document {
                pdf: Some(mut pdf), ..
            }) => pdf.flush().map(|task| task.map(|_| ())),
            Content::Document(Document {
                markdown: Some(mut document),
                ..
            }) => document.flush().map(|task| task.map(|_| ())),
            _ => None,
        });
        match flush {
            Some(flush) => {
                // Finish writing edits before the last window's exit.
                self.pending_saves += 1;
                flush.map(|_| Message::FinalSaveDone)
            }
            None => Task::none(),
        }
    }

    /// Window `id` is gone from the screen, and its tabs with it.
    pub(super) fn window_closed(&mut self, id: window::Id) -> Task<Message> {
        let tabs = self
            .windows
            .remove(&id)
            .map(|window| window.tabs)
            .unwrap_or_default();
        let mut tasks: Vec<Task<Message>> = tabs.into_iter().map(|tab| self.forget(tab)).collect();
        tasks.push(self.exit_if_done());
        Task::batch(tasks)
    }

    // The strip.

    /// The tabs of window `id`, with a button for a new one and a menu,
    /// while it has more than one.
    pub(super) fn strip_view(&self, id: window::Id) -> Option<Element<'_, Message>> {
        let window = self.windows.get(&id).filter(|window| window.has_strip())?;
        let front = self.tabs.get(&window.front)?;
        if front.in_slideshow() {
            return None;
        }
        let entries = move || -> Vec<Entry> {
            window
                .tabs
                .iter()
                .filter_map(|tab| {
                    let shown = self.tabs.get(tab)?;
                    let path = shown_path(&shown.content);
                    Some(Entry {
                        tab: *tab,
                        glyph: shown.glyph(),
                        name: match shown.content {
                            Content::Start => prev::fl!("tab-new"),
                            Content::Document(_) => self.base_title(*tab),
                        },
                        about: path.map_or_else(
                            || prev::fl!("tab-new"),
                            |path| {
                                if self.copies.contains_key(&path) {
                                    return self.base_title(*tab);
                                }
                                prev_store::paths::abbreviate_home(&path)
                                    .display()
                                    .to_string()
                            },
                        ),
                    })
                })
                .collect()
        };
        let (front, beside) = (window.front, window.beside());
        let tabs = iced::widget::responsive(move |size| {
            tab_strip::strip(entries(), front, beside, size.width, move |gesture| {
                Message::Tabs(id, gesture)
            })
        })
        .height(tab_strip::TAB_HEIGHT);
        let mut bar = iced::widget::row![
            tabs,
            component::tool(
                Icon::Add,
                with_shortcut(prev::fl!("tab-new"), Action::NewTab),
                Some(Message::Perform(front, Action::NewTab)),
            ),
        ]
        .spacing(4)
        .align_y(Center);
        if let Some(split) = &window.split
            && self.readings(split).is_some()
        {
            let linked = self.settings.link_scrolling;
            bar = bar.push(component::tip(
                ui::icon_button(if linked { Icon::Link } else { Icon::LinkOff })
                    .selected(linked)
                    .on_press(Message::Perform(front, Action::LinkScrolling)),
                with_shortcut(prev::fl!("split-link-scrolling"), Action::LinkScrolling),
            ));
        }
        bar = bar
            .push(component::tip(
                ui::icon_button(Icon::TwoPager)
                    .selected(window.split.is_some())
                    .on_press(Message::Perform(front, Action::SplitView)),
                with_shortcut(prev::fl!("split-view"), Action::SplitView),
            ))
            .push(self.strip_menu(id, window));
        if let Some(buttons) = ui::window_buttons(
            window.fullscreen,
            Message::Perform(front, Action::ToggleFullscreen),
            Message::CloseRequested(id),
        ) {
            bar = bar.push(component::toolbar_divider()).push(buttons);
        }
        Some(
            container(bar)
                .width(Fill)
                .height(tab_strip::HEIGHT)
                .align_y(Center)
                .padding([0, 8])
                .style(style::chrome)
                .into(),
        )
    }

    fn strip_menu<'a>(&self, id: window::Id, window: &Window) -> Element<'a, Message> {
        let front = window.front;
        let item = |glyph: Icon, label: String, action: Action, enabled: bool| {
            let hint = shortcuts::label(action).unwrap_or_default();
            ui::button::custom(
                ui::button::Kind::Row,
                iced::widget::row![
                    ui::icon::icon(glyph, 20),
                    ui::styled(label, Type::BodyLarge),
                    space::horizontal(),
                    ui::styled(hint, Type::BodyMedium).style(style::on_surface_variant),
                ]
                .spacing(12)
                .align_y(Center),
            )
            .shape(ui::button::Shape::Square)
            .width(Fill)
            .on_press_maybe(enabled.then_some(Message::Perform(front, action)))
            .into()
        };
        let open = window.menu_open;
        let anchor = component::tip(
            ui::icon_button(Icon::MoreVert)
                .selected(open)
                .on_press(Message::TabMenu(id, !open)),
            prev::fl!("tab-menu"),
        );
        let content = open.then(|| {
            let items: [Element<'a, Message>; 2] = [
                item(
                    Icon::OpenInNew,
                    prev::fl!("tab-to-window"),
                    Action::MoveTab,
                    true,
                ),
                item(
                    Icon::Input,
                    prev::fl!("tab-merge-windows"),
                    Action::MergeWindows,
                    self.windows.len() > 1,
                ),
            ];
            popover::surface(
                container(iced::widget::Column::with_children(items))
                    .padding([0, 8])
                    .width(360),
            )
        });
        popover::popover(anchor, content, Message::TabMenu(id, false))
            .close_on_choice()
            .into()
    }
}

/// `label` with the shortcut for `action` after it.
fn with_shortcut(label: String, action: Action) -> String {
    match shortcuts::label(action) {
        Some(shortcut) => format!("{label} ({shortcut})"),
        None => label,
    }
}

/// The file `content` shows.
fn shown_path(content: &Content) -> Option<PathBuf> {
    match content {
        Content::Start => None,
        Content::Document(document) => Some(document.images.as_ref().map_or_else(
            || document.path.clone(),
            |images| images.current_path().to_path_buf(),
        )),
    }
}
/// Brings window `id` to the front. Wayland lets a window ask only for
/// attention, which some compositors answer by focusing it.
fn bring_forward(id: window::Id) -> Task<Message> {
    let focus = window::gain_focus(id);
    if cfg!(target_os = "linux") {
        Task::batch([
            focus,
            window::request_user_attention(id, Some(window::UserAttention::Informational)),
        ])
    } else {
        focus
    }
}
