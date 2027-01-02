//! The window on a phone or tablet: bars that fingers reach, panels over the page, and what fingers do on it.

use iced::{Padding, Size};
use prev_pdf::annotation::{Kind as Annotated, TextMarkup};

use super::*;
use crate::dialog;
use crate::pdf::markup::Tool;
use crate::pdf::pen::{Pen, Stroke};
use crate::pdf::viewer::pages::Pick;
use crate::ui::dropdown::{self, Entry, Segment};
use crate::ui::phone::{self, Find};
use crate::ui::touch::{Gesture, Gestures, Through};

/// How much farther a finger reaches than a mouse.
const REACH: f32 = 2.5;
const CLOSER: f32 = 2.5;
const PANEL: f32 = 300.0;
/// The narrowest a page's thumbnail and the room around it are.
const THUMBNAIL: f32 = 150.0;
/// How near the edge of the thumbnails a page being moved scrolls them.
const EDGE: f32 = 56.0;

#[derive(Debug, Clone)]
pub enum TouchMessage {
    Gesture(Gesture),
    Pen(Stroke),
    /// On the bars and lists, which scroll by themselves.
    Ignored,
    Thumbnails(Gesture),
    Find(Find),
    Search,
    Several(bool),
    Copy,
    Mark(TextMarkup),
    Redact,
    ChoosePicture,
    PictureChosen(Result<Option<PathBuf>, String>),
    Paste,
    Slideshow,
}

pub(super) struct Touch {
    room: Size,
    insets: Padding,
    /// Until the fingers leave, what is shown is where they put it, not where it was last drawn.
    pinching: bool,
    searching: bool,
    /// Tapping pages chooses them rather than goes to them.
    several: bool,
    /// Pages held to be moved, and whether they were.
    held: Option<(Vec<usize>, bool)>,
    /// The edits made by the time the markup bar was closed.
    closed_at: u64,
}

impl Touch {
    pub(super) fn screen(&self) -> (Size, Padding) {
        (self.room, self.insets)
    }

    fn is_wide(&self) -> bool {
        self.room.width >= phone::WIDE
    }
}

/// The tools at the top, and the bar at the bottom.
pub type TouchParts<'a> = (Vec<Element<'a, Message>>, Option<Element<'a, Message>>);

fn touch(message: TouchMessage) -> Message {
    Message::Touch(message)
}

fn ignored(_: Gesture) -> Message {
    touch(TouchMessage::Ignored)
}

impl PdfWindow {
    /// Shows the window for fingers, in a screen of `room` with `insets` covered by the system.
    pub fn set_room(&mut self, room: Size, insets: Padding) -> Task<Message> {
        let new = self.touch.is_none();
        let now = self.touch.get_or_insert(Touch {
            room,
            insets,
            pinching: false,
            searching: false,
            several: false,
            held: None,
            closed_at: 0,
        });
        (now.room, now.insets) = (room, insets);
        let across = room.width - insets.left - insets.right;
        let width = if now.is_wide() {
            PANEL.min(across / 2.0)
        } else {
            across
        };
        self.sidebar_width = Width::new(width, width, width);
        if new {
            self.reach_farther();
        }
        let (offset, height) = self.thumbnails_view;
        self.thumbnails_for(offset, height)
    }

    /// Remembers the file's bookmarks and place by where it came from, not by the copy shown.
    pub fn set_known_as(&mut self, path: PathBuf) {
        self.known_as = Some(path);
    }

    pub(super) fn known_as(&self) -> &std::path::Path {
        self.known_as.as_deref().unwrap_or(&self.path)
    }

    pub(super) fn reach_farther(&mut self) {
        if let (Some(_), State::Ready(viewer)) = (&self.touch, &mut self.state) {
            viewer.reach = REACH;
        }
    }

    /// Counts the times the document was written, for a file elsewhere that follows it.
    pub fn writes(&self) -> u64 {
        self.writes
    }

    pub fn is_unsaved(&self) -> bool {
        let sent = match &self.state {
            State::Ready(viewer) => viewer.sent() > self.sent_saved || viewer.is_typing(),
            _ => false,
        };
        sent || self.save_generation > self.saved_generation
    }

    /// Saves everything before returning, as the app may be about to end.
    pub fn flush_now(&mut self) -> (Task<Message>, Result<(), String>) {
        if !self.is_unsaved() {
            return (Task::none(), Ok(()));
        }
        let task = self.viewer_update(PdfMessage::Editing(EditMessage::Deselect));
        let State::Ready(viewer) = &self.state else {
            return (task, Ok(()));
        };
        let sent = viewer.sent();
        let path = self.path.clone();
        let keep_original = !self.original_kept;
        let saving = viewer.handle.save(Box::new(move |bytes| {
            write_document(&path, bytes, keep_original)
        }));
        let result = match iced::futures::executor::block_on(saving) {
            Ok(result) => result.map_err(|error| error.describe()),
            Err(_) => Err(crate::fl!("pdf-document-closed")),
        };
        match &result {
            Ok(()) => {
                self.original_kept = true;
                self.sent_saved = sent;
                self.saved_generation = self.save_generation;
                self.writes += 1;
            }
            Err(error) => {
                self.notice = Some(crate::fl!("pdf-save-failed", error = error.as_str()));
            }
        }
        (task, result)
    }

    /// Closes what is open over the page; `None` once nothing is.
    pub fn back(&mut self) -> Option<Task<Message>> {
        let touch = self.touch.as_ref()?;
        let dialog = self.signature_dialog.is_some()
            || self.export_dialog.is_some()
            || self.redact_confirm
            || self.menu.is_some()
            || self.slideshow.is_some();
        if !dialog {
            if !touch.is_wide() && self.inspector.is_some() {
                return Some(self.toggle_inspector());
            }
            if !touch.is_wide() && self.sidebar.is_some() {
                return Some(self.update(Message::ShowSidebar(None)));
            }
            if touch.searching {
                return Some(self.touch_update(TouchMessage::Find(Find::Close)));
            }
        }
        if let Some(task) = self.shortcut(Action::Escape) {
            return Some(task);
        }
        self.markup_bar
            .then(|| self.update(Message::ToggleMarkupBar))
    }

    pub(super) fn dialog_width(&self, wanted: f32) -> f32 {
        self.touch.as_ref().map_or(wanted, |touch| {
            phone::dialog_width(
                wanted,
                touch.room.width - touch.insets.left - touch.insets.right,
            )
        })
    }

    pub(super) fn dialog_over<'a>(
        &self,
        base: Element<'a, Message>,
        body: Element<'a, Message>,
    ) -> Element<'a, Message> {
        if let Some(touch) = &self.touch {
            return phone::dialog(base, body, touch.insets);
        }
        let card = container(body).padding(24).style(style::dialog);
        iced::widget::stack![
            base,
            iced::widget::opaque(
                container(ui::enter::grow(card))
                    .center(Fill)
                    .style(style::scrim)
            )
        ]
        .into()
    }

    /// What a message means for the panels over the page, before it is handled.
    pub(super) fn touched(&mut self, message: &Message) {
        let Some(touch) = &mut self.touch else {
            return;
        };
        match message {
            Message::ShowSidebar(sidebar) => {
                touch.searching &= sidebar.is_none();
                touch.several = false;
                self.inspector = None;
                if sidebar.is_none()
                    && let State::Ready(viewer) = &mut self.state
                {
                    viewer.selected_pages.clear();
                }
            }
            Message::ToggleInspector => self.sidebar = None,
            Message::ToggleMarkupBar => touch.searching = false,
            Message::ShowAnnotation(..)
            | Message::Viewer(PdfMessage::GoTo { .. } | PdfMessage::ShowMatch(_))
                if !touch.is_wide() =>
            {
                self.sidebar = None;
            }
            _ => {}
        }
    }

    /// Whether the view is where fingers hold it, so that where it was drawn last says nothing.
    pub(super) fn is_held(&self, view: &crate::pdf::layout::Area) -> bool {
        let State::Ready(viewer) = &self.state else {
            return false;
        };
        let size = (viewer.view.width, viewer.view.height);
        self.touch.as_ref().is_some_and(|touch| touch.pinching) && size == (view.width, view.height)
    }

    pub(super) fn touch_update(&mut self, message: TouchMessage) -> Task<Message> {
        match message {
            TouchMessage::Ignored => Task::none(),
            TouchMessage::Gesture(gesture) => self.gestured(gesture),
            TouchMessage::Pen(stroke) => self.stroked(stroke),
            TouchMessage::Thumbnails(gesture) => self.thumbnails_held(gesture),
            TouchMessage::Search => {
                if let Some(touch) = &mut self.touch {
                    touch.searching = true;
                }
                operation::focus(self.search_id.clone())
            }
            TouchMessage::Find(find) => {
                let message = match find {
                    Find::Typed(query) => PdfMessage::SearchChanged(query),
                    Find::Next => PdfMessage::NextMatch,
                    Find::Previous => PdfMessage::PreviousMatch,
                    Find::Close => {
                        if let Some(touch) = &mut self.touch {
                            touch.searching = false;
                        }
                        PdfMessage::SearchChanged(String::new())
                    }
                };
                self.viewer_update(message)
            }
            TouchMessage::Several(several) => {
                if let Some(touch) = &mut self.touch {
                    touch.several = several;
                }
                if let State::Ready(viewer) = &mut self.state {
                    viewer.selected_pages.clear();
                }
                Task::none()
            }
            TouchMessage::Copy => {
                let State::Ready(viewer) = &mut self.state else {
                    return Task::none();
                };
                let copied = viewer.copy_selection().map(Message::Viewer);
                if viewer.selected_text().is_some() {
                    viewer.selection = None;
                }
                copied
            }
            TouchMessage::Mark(style) => {
                let State::Ready(viewer) = &mut self.state else {
                    return Task::none();
                };
                let task = viewer.highlight_selection(style);
                viewer.selection = None;
                self.viewer_task(task)
            }
            TouchMessage::Redact => {
                let State::Ready(viewer) = &mut self.state else {
                    return Task::none();
                };
                let task = viewer.redact_selection();
                viewer.selection = None;
                // Its bar is where marks are applied.
                self.markup_bar = true;
                self.viewer_task(task)
            }
            TouchMessage::ChoosePicture => Task::perform(dialog::choose_picture(None), |chosen| {
                touch(TouchMessage::PictureChosen(chosen))
            }),
            TouchMessage::PictureChosen(Ok(Some(path))) => {
                Task::perform(spawn(move || crate::paste::picture(&path)), |image| {
                    Message::DroppedImage(image.ok().flatten(), None)
                })
            }
            TouchMessage::PictureChosen(Ok(None)) => Task::none(),
            TouchMessage::PictureChosen(Err(error)) => {
                self.notice = Some(crate::fl!("pdf-file-dialog-failed", error = error));
                Task::none()
            }
            TouchMessage::Paste => self.paste(),
            TouchMessage::Slideshow => self.toggle_slideshow(),
        }
    }

    fn gestured(&mut self, gesture: Gesture) -> Task<Message> {
        // The eraser's menu does not see fingers beside it.
        if self.menu.take().is_some() && matches!(gesture, Gesture::Tap(_)) {
            return Task::none();
        }
        let slides = self.slideshow.is_some();
        let (Some(touch), State::Ready(viewer)) = (&mut self.touch, &mut self.state) else {
            return Task::none();
        };
        let in_document = |at: iced::Point| (viewer.view.x + at.x, viewer.view.y + at.y);
        match gesture {
            Gesture::Tap(at) | Gesture::DoubleTap(at) if slides => {
                let back = at.x < viewer.view.width / 3.0;
                self.viewer_update(if back {
                    PdfMessage::PreviousPage
                } else {
                    PdfMessage::NextPage
                })
            }
            _ if slides => Task::none(),
            Gesture::Pinched => {
                touch.pinching = false;
                Task::none()
            }
            Gesture::Scroll(by) => self.viewer_update(PdfMessage::ScrollBy { dx: by.x, dy: by.y }),
            Gesture::Pinch { factor, around, .. } => {
                touch.pinching = true;
                self.viewer_update(PdfMessage::Zoom(Zoom::By {
                    factor,
                    anchor: (around.x, around.y),
                }))
            }
            Gesture::DoubleTap(at) => {
                let zoom = match viewer.fit {
                    Fit::Zoom(_) => Zoom::FitWidth,
                    _ => Zoom::By {
                        factor: CLOSER,
                        anchor: (at.x, at.y),
                    },
                };
                self.viewer_update(PdfMessage::Zoom(zoom))
            }
            Gesture::Tap(at) => {
                let (x, y) = in_document(at);
                self.tapped(x, y, 1)
            }
            Gesture::HoldStart(at) => {
                let (x, y) = in_document(at);
                viewer.select_word(x, y);
                Task::none()
            }
            Gesture::HoldMove(at) => {
                let (x, y) = in_document(at);
                viewer.extend_selection(x, y);
                Task::none()
            }
        }
    }

    fn tapped(&mut self, x: f32, y: f32, clicks: u8) -> Task<Message> {
        Task::batch([
            self.viewer_update(PdfMessage::Press { x, y, clicks }),
            self.viewer_update(PdfMessage::Release { x, y }),
            self.offer_editing(),
        ])
    }

    /// Notes that the markup bar closed, so that what was typed until then is not selected again.
    pub(super) fn end_editing(&mut self) -> Task<Message> {
        let task = self.viewer_update(PdfMessage::Editing(EditMessage::Deselect));
        if let (Some(touch), State::Ready(viewer)) = (&mut self.touch, &self.state) {
            touch.closed_at = viewer.sent();
        }
        task
    }

    /// An edit is selected once it is on the page.
    pub(super) fn edit_arrived(&mut self) -> Task<Message> {
        if let (Some(touch), State::Ready(viewer)) = (&self.touch, &mut self.state)
            && !self.markup_bar
            && viewer.sent() == touch.closed_at
        {
            viewer.edit.selected = None;
        }
        self.offer_editing()
    }

    /// Opens the markup bar for an annotation that was just selected.
    pub(super) fn offer_editing(&mut self) -> Task<Message> {
        let selected = self
            .viewer()
            .is_some_and(|viewer| viewer.edit.selected.is_some());
        if self.touch.is_some() && selected && !self.markup_bar {
            self.update(Message::ToggleMarkupBar)
        } else {
            Task::none()
        }
    }

    fn stroked(&mut self, stroke: Stroke) -> Task<Message> {
        if self.menu.take().is_some() && matches!(stroke, Stroke::Tap(_)) {
            return Task::none();
        }
        let State::Ready(viewer) = &mut self.state else {
            return Task::none();
        };
        let in_document = |at: iced::Point| (viewer.view.x + at.x, viewer.view.y + at.y);
        match stroke {
            Stroke::Tap(at) => {
                let (x, y) = in_document(at);
                let clicks = viewer.taps_to_open(x, y);
                self.tapped(x, y, clicks)
            }
            Stroke::Down(at) => {
                let (x, y) = in_document(at);
                if viewer.hold_selection(x, y) {
                    return Task::none();
                }
                self.viewer_update(PdfMessage::Press { x, y, clicks: 1 })
            }
            Stroke::Move(at) => {
                let (x, y) = in_document(at);
                self.viewer_update(PdfMessage::Drag { x, y })
            }
            Stroke::Up(at) => {
                let (x, y) = in_document(at);
                self.viewer_update(PdfMessage::Release { x, y })
            }
            Stroke::Lost => viewer.cancel_press().map(Message::Viewer),
        }
    }

    // Thumbnails, in as many columns as there is room for.

    pub(super) fn thumbnail_columns(&self) -> usize {
        match &self.touch {
            Some(_) => ((self.sidebar_width.value - 32.0) / THUMBNAIL).max(1.0) as usize,
            None => 1,
        }
    }

    /// The first page of each row, and the row's top and height.
    pub(super) fn thumbnail_rows(&self, viewer: &PdfViewer) -> Vec<(usize, f32, f32)> {
        let (columns, width) = (self.thumbnail_columns(), self.thumbnail_width());
        let mut top = 0.0;
        let rows = viewer.info.page_sizes.chunks(columns).enumerate();
        rows.map(|(row, sizes)| {
            let heights = sizes.iter().map(|size| thumbnail_height(size, width));
            let height = heights.fold(0.0, f32::max) + THUMBNAIL_SPACING;
            let start = top;
            top += height;
            (row * columns, start, height)
        })
        .collect()
    }

    /// The page tapped or held: it is gone to, or chosen.
    pub(super) fn thumbnail_tapped(&mut self, page: usize) -> Option<Task<Message>> {
        let several = self.touch.as_ref()?.several;
        let State::Ready(viewer) = &mut self.state else {
            return Some(Task::none());
        };
        if several {
            viewer.pick_page(page, Pick::Toggle);
            return Some(Task::none());
        }
        viewer.selected_pages.clear();
        let message = PdfMessage::GoTo { page, point: None };
        Some(self.update(Message::Viewer(message)))
    }

    /// The page at `at`, from the corner of the list, or the gap nearest to it.
    fn thumbnail_at(&self, at: iced::Point, gap: bool) -> Option<usize> {
        let viewer = self.viewer()?;
        let y = at.y + self.thumbnails_view.0;
        let columns = self.thumbnail_columns();
        let across = (self.sidebar_width.value - 32.0) / columns as f32;
        let rows = self.thumbnail_rows(viewer);
        let (first, ..) = rows
            .iter()
            .find(|(_, top, height)| y < top + height)
            .or(rows.last())?;
        let column = (at.x - 16.0) / across + if gap { 0.5 } else { 0.0 };
        let page = first + (column.max(0.0) as usize).min(columns - usize::from(!gap));
        Some(page.min(viewer.page_count() - usize::from(!gap)))
    }

    fn thumbnails_held(&mut self, gesture: Gesture) -> Task<Message> {
        match gesture {
            Gesture::HoldStart(at) => {
                let Some(page) = self.thumbnail_at(at, false) else {
                    return Task::none();
                };
                let pages = match self.viewer() {
                    Some(viewer) if viewer.selected_pages.contains(&page) => viewer.target_pages(),
                    _ => vec![page],
                };
                if let Some(touch) = &mut self.touch {
                    touch.held = Some((pages, false));
                }
                Task::none()
            }
            Gesture::HoldMove(at) => {
                let Some((_, moved)) = self.touch.as_mut().and_then(|touch| touch.held.as_mut())
                else {
                    return Task::none();
                };
                *moved = true;
                self.drop_hover = self.thumbnail_at(at, true);
                let (offset, height) = self.thumbnails_view;
                let by = if at.y < EDGE {
                    at.y - EDGE
                } else if at.y > height - EDGE {
                    at.y - height + EDGE
                } else {
                    return Task::none();
                };
                let y = Some((offset + by / 4.0).max(0.0));
                operation::scroll_to(
                    self.thumbnails_id.clone(),
                    scrollable::AbsoluteOffset { x: None, y },
                )
            }
            _ => Task::none(),
        }
    }

    /// Whether pages are held, so the app tells when the finger leaves.
    pub(super) fn holds_pages(&self) -> bool {
        self.touch
            .as_ref()
            .is_some_and(|touch| touch.held.is_some())
    }

    pub(super) fn is_page_held(&self, page: usize) -> bool {
        let held = self.touch.as_ref().and_then(|touch| touch.held.as_ref());
        held.is_some_and(|(pages, moved)| *moved && pages.contains(&page))
    }

    /// Moves the pages held to the gap they are over, or chooses the one held without moving it.
    pub(super) fn pages_let_go(&mut self) -> Option<Task<Message>> {
        let touch = self.touch.as_mut()?;
        let (pages, moved) = touch.held.take()?;
        touch.several |= !moved;
        let gap = self.drop_hover.take();
        let State::Ready(viewer) = &mut self.state else {
            return Some(Task::none());
        };
        if !moved {
            for page in pages {
                if !viewer.selected_pages.contains(&page) {
                    viewer.pick_page(page, Pick::Toggle);
                }
            }
            return Some(Task::none());
        }
        let task = viewer.move_pages(&pages, gap?);
        Some(self.viewer_task(task))
    }

    // What is shown.

    pub(super) fn canvas_for_fingers<'a>(
        &'a self,
        viewer: &'a PdfViewer,
        scroll: Element<'a, Message>,
    ) -> Element<'a, Message> {
        if self.touch.is_none() {
            return scroll;
        }
        let pages = Gestures::new(scroll, |gesture| touch(TouchMessage::Gesture(gesture)))
            .through(Through::Scrolling);
        if self.slideshow.is_some() {
            return pages.into();
        }
        Pen::new(
            pages,
            |at| viewer.takes_finger(viewer.view.x + at.x, viewer.view.y + at.y),
            |stroke| touch(TouchMessage::Pen(stroke)),
        )
        .into()
    }

    pub(super) fn touch_view(&self) -> Option<Element<'_, Message>> {
        let touch = self.touch.as_ref()?;
        let name = self
            .path
            .file_stem()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let back = |message| phone::tool(Icon::ArrowBack, crate::fl!("menu-back"), message);
        let State::Ready(viewer) = &self.state else {
            let bar = phone::top(
                [back(Message::CloseWindow), phone::title(name.clone())],
                touch.insets,
            );
            return Some(iced::widget::column![bar, self.unready_view(name)].into());
        };
        if self.slideshow.is_some() {
            return Some(self.canvas(viewer, Some(Color::BLACK)));
        }
        let sheet = self.sheet(viewer, touch);
        let bar = if sheet.is_some() {
            let (title, close) = match self.sidebar {
                Some(sidebar) if self.inspector.is_none() => {
                    (sidebar_title(sidebar), Message::ShowSidebar(None))
                }
                _ => (crate::fl!("pdf-inspector"), Message::ToggleInspector),
            };
            let mut bar = vec![back(close), phone::title(title)];
            bar.extend(self.page_tools(viewer, touch));
            bar
        } else if touch.searching {
            self.search_tools(viewer)
        } else {
            self.touch_tools(viewer, touch, name, back(Message::CloseWindow))
        };
        let canvas = self.canvas(viewer, None);
        let sides = match (&self.inspector, self.sidebar) {
            _ if sheet.is_some() => (phone::nothing(), phone::nothing()),
            (Some(metadata), _) => (
                phone::nothing(),
                container(self.inspector_sheet(viewer, metadata.as_ref()))
                    .width(self.sidebar_width.value)
                    .into(),
            ),
            (None, Some(sidebar)) => (
                container(self.touch_sidebar(viewer, touch, sidebar))
                    .width(self.sidebar_width.value)
                    .height(Fill)
                    .style(style::chrome)
                    .into(),
                phone::nothing(),
            ),
            (None, None) => (phone::nothing(), phone::nothing()),
        };
        let covered = sheet.is_some();
        let content = iced::widget::stack![
            iced::widget::row![sides.0, canvas, sides.1],
            sheet.unwrap_or_else(phone::nothing),
        ];
        let bottom = match self.touch_bottom(viewer, touch) {
            Some(bar) if !covered => bar,
            _ if phone::has_keyboard(touch.insets) => space().height(touch.insets.bottom).into(),
            _ => phone::nothing(),
        };
        let bar = phone::top(bar, touch.insets);
        Some(iced::widget::column![bar, content.height(Fill), bottom].into())
    }

    /// The bars over an image being marked up, for its window to place.
    pub fn touch_parts(&self) -> Option<TouchParts<'_>> {
        let (touch, State::Ready(viewer)) = (self.touch.as_ref()?, &self.state) else {
            return None;
        };
        self.markup_bar.then(|| {
            let bar = self.touch_tools(viewer, touch, String::new(), phone::nothing());
            (bar, self.touch_bottom(viewer, touch))
        })
    }

    /// Whether Back ends what is being done before it closes the markup.
    pub fn is_working(&self) -> bool {
        self.viewer().is_some_and(|viewer| {
            viewer.is_typing() || viewer.edit.selected.is_some() || viewer.edit.tool != Tool::Select
        })
    }

    /// A panel that takes the whole screen where there is no room beside the page.
    fn sheet<'a>(&'a self, viewer: &'a PdfViewer, touch: &Touch) -> Option<Element<'a, Message>> {
        if touch.is_wide() {
            return None;
        }
        let content = match (&self.inspector, self.sidebar) {
            (Some(metadata), _) => self.inspector_sheet(viewer, metadata.as_ref()),
            (None, Some(sidebar)) => self.touch_sidebar(viewer, touch, sidebar),
            (None, None) => return None,
        };
        let sheet = container(content)
            .width(Fill)
            .height(Fill)
            .padding(Padding {
                top: 0.0,
                bottom: 0.0,
                ..touch.insets
            })
            .style(style::surface);
        Some(iced::widget::opaque(sheet))
    }

    fn inspector_sheet<'a>(
        &'a self,
        viewer: &'a PdfViewer,
        metadata: Option<&'a prev_pdf::engine::Metadata>,
    ) -> Element<'a, Message> {
        let content = container(self.inspector_content(viewer, metadata)).padding(20);
        phone::list(component::scroll(content).height(Fill), ignored)
    }

    fn touch_sidebar<'a>(
        &'a self,
        viewer: &'a PdfViewer,
        touch: &Touch,
        sidebar: Sidebar,
    ) -> Element<'a, Message> {
        let list = self.sidebar_list(viewer, sidebar);
        let list = match sidebar {
            Sidebar::Thumbnails => phone::list(list, |gesture| {
                Message::Touch(TouchMessage::Thumbnails(gesture))
            }),
            _ => phone::list(list, ignored),
        };
        let mut content = iced::widget::column![phone::Fingertip::new(sidebar_tabs(sidebar))];
        let tools = self.page_tools(viewer, touch);
        if touch.is_wide() && !tools.is_empty() {
            content = content.push(phone::Fingertip::new(
                container(iced::widget::row(tools).align_y(Center)).center_x(Fill),
            ));
        }
        content.push(list).into()
    }

    /// What can be done with the pages chosen in the thumbnails, if they show.
    fn page_tools<'a>(&'a self, viewer: &'a PdfViewer, now: &Touch) -> Vec<Element<'a, Message>> {
        if self.sidebar != Some(Sidebar::Thumbnails) {
            return Vec::new();
        }
        let rotate = |glyph, label, action| phone::tool(glyph, label, Message::PageAction(action));
        vec![
            button::icon_button(Icon::Checklist)
                .named(crate::fl!("pages-select-several"))
                .selected(now.several)
                .on_press(touch(TouchMessage::Several(!now.several)))
                .into(),
            rotate(
                Icon::RotateLeft,
                crate::fl!("pdf-rotate-left"),
                PageAction::RotateLeft,
            ),
            rotate(
                Icon::RotateRight,
                crate::fl!("pdf-rotate-right"),
                PageAction::RotateRight,
            ),
            self.pages_menu(viewer),
        ]
    }

    fn search_tools<'a>(&'a self, viewer: &'a PdfViewer) -> Vec<Element<'a, Message>> {
        let search = &viewer.search;
        phone::search(
            self.search_id.clone(),
            &search.query,
            matches_label(search),
            |find| touch(TouchMessage::Find(find)),
        )
    }

    fn touch_tools<'a>(
        &'a self,
        viewer: &'a PdfViewer,
        now: &Touch,
        name: String,
        back: Element<'a, Message>,
    ) -> Vec<Element<'a, Message>> {
        let edit = |glyph, label, works: bool, message| {
            phone::tool(glyph, label, works.then_some(Message::Edit(message)))
        };
        let history = [
            edit(
                Icon::Undo,
                crate::fl!("pdf-undo"),
                viewer.can_undo(),
                EditMessage::Undo,
            ),
            edit(
                Icon::Redo,
                crate::fl!("pdf-redo"),
                viewer.edit.history.can_redo(),
                EditMessage::Redo,
            ),
        ];
        if self.markup_bar {
            let done = phone::tool(
                Icon::Check,
                crate::fl!("markup-note-done"),
                Message::ToggleMarkupBar,
            );
            let mut bar = vec![done, phone::title(name)];
            bar.extend(history);
            bar.push(edit(
                Icon::Delete,
                crate::fl!("markup-delete"),
                viewer.edit.selected.is_some(),
                EditMessage::Delete,
            ));
            return bar;
        }
        let page = format!(
            "{} {}",
            viewer.page_label(viewer.current),
            crate::fl!("pdf-page-of", count = viewer.page_count())
        );
        let page = ui::styled(page, Type::LabelLarge)
            .wrapping(text::Wrapping::None)
            .style(style::on_surface_variant);
        let mut bar = vec![back, phone::title(name), page.into()];
        if now.is_wide() {
            bar.extend(history);
            for (glyph, label, zoom) in [
                (Icon::ZoomOut, crate::fl!("pdf-zoom-out"), Zoom::Out),
                (Icon::ZoomIn, crate::fl!("pdf-zoom-in"), Zoom::In),
                (Icon::FitPage, crate::fl!("pdf-fit-page"), Zoom::FitPage),
            ] {
                bar.push(phone::tool(
                    glyph,
                    label,
                    Message::Viewer(PdfMessage::Zoom(zoom)),
                ));
            }
        }
        bar.push(phone::tool(
            Icon::Search,
            crate::fl!("pdf-search"),
            touch(TouchMessage::Search),
        ));
        bar.push(phone::tool(
            Icon::EditDocument,
            crate::fl!("pdf-markup"),
            Message::ToggleMarkupBar,
        ));
        bar.push(self.more_menu(viewer));
        bar
    }

    fn more_menu<'a>(&'a self, viewer: &PdfViewer) -> Element<'a, Message> {
        use settings::PageColors as Choice;
        let page = viewer.current;
        let marked = self.bookmarks.iter().any(|bookmark| bookmark.page == page);
        let mut entries: Vec<Entry<Message>> = [
            (Sidebar::Thumbnails, Icon::GridView),
            (Sidebar::Contents, Icon::Toc),
            (Sidebar::Notes, Icon::StickyNote),
            (Sidebar::Bookmarks, Icon::Bookmarks),
        ]
        .into_iter()
        .map(|(which, glyph)| {
            let shown = self.sidebar == Some(which);
            let message = Message::ShowSidebar((!shown).then_some(which));
            Entry::item(sidebar_title(which), message).icon(glyph)
        })
        .collect();
        entries.splice(
            0..0,
            [
                Entry::item(crate::fl!("assistant-title"), Message::ToggleAssistant)
                    .icon(Icon::SmartToy),
                Entry::item(crate::fl!("settings-title"), Message::Settings).icon(Icon::Settings),
            ],
        );
        entries.push(Entry::divider());
        let bookmark = if marked {
            crate::fl!("pdf-remove-bookmark")
        } else {
            crate::fl!("menu-bookmark")
        };
        entries.push(Entry::item(bookmark, Message::ToggleBookmark(page)).icon(Icon::Bookmark));
        entries.extend([
            Entry::item(
                crate::fl!("pdf-rotate-left"),
                Message::PageAction(PageAction::RotateLeft),
            )
            .icon(Icon::RotateLeft),
            Entry::item(
                crate::fl!("pdf-rotate-right"),
                Message::PageAction(PageAction::RotateRight),
            )
            .icon(Icon::RotateRight),
            Entry::heading(crate::fl!("pdf-page-colors")),
        ]);
        entries.extend(
            [
                (crate::fl!("pdf-page-colors-original"), Choice::Original),
                (crate::fl!("pdf-page-colors-paper"), Choice::Paper),
                (crate::fl!("pdf-page-colors-dark"), Choice::Dark),
            ]
            .map(|(label, choice)| {
                Entry::item(label, Message::PageColors(choice))
                    .checked(viewer.colors == colors::of(choice))
            }),
        );
        entries.push(Entry::heading(crate::fl!("menu-view")));
        entries.push(Entry::segments(
            MODES
                .iter()
                .map(|mode| Segment {
                    icon: Some(mode.icon()),
                    label: String::new(),
                    selected: viewer.mode == mode.0,
                    message: Message::ModeSelected(*mode),
                })
                .collect(),
        ));
        entries.extend([
            Entry::item(crate::fl!("menu-slideshow"), touch(TouchMessage::Slideshow))
                .icon(Icon::Fullscreen),
            Entry::divider(),
            Entry::item(crate::fl!("pdf-inspector"), Message::ToggleInspector).icon(Icon::Info),
            Entry::item(
                crate::fl!("pdf-export"),
                Message::PageAction(PageAction::Export),
            )
            .icon(Icon::FileExport),
            Entry::item(crate::fl!("common-share"), Message::Share).icon(Icon::Upload),
            Entry::item(crate::fl!("menu-print"), Message::Print).icon(Icon::Print),
            Entry::divider(),
            Entry::item(crate::fl!("action-open"), Message::Open).icon(Icon::FolderOpen),
        ]);
        dropdown::icon_menu(Icon::MoreVert, entries)
            .size(button::Size::Small)
            .check_marks()
            .tip(crate::fl!("app-toolbar-more"))
            .open(self.menu == Some(Menu::More), |open| {
                Message::Menu(open.then_some(Menu::More))
            })
            .into()
    }

    /// The tools for what is typed, selected or marked up.
    fn touch_bottom<'a>(
        &'a self,
        viewer: &'a PdfViewer,
        now: &Touch,
    ) -> Option<Element<'a, Message>> {
        let _fixed = ui::dir::fixed();
        let row = |tools: Vec<Element<'a, Message>>| iced::widget::row(tools).align_y(Center);
        let done = || {
            let done = ui::button(Kind::Text, crate::fl!("markup-note-done"))
                .on_press(Message::Edit(EditMessage::Deselect));
            Some(Element::from(done))
        };
        if let Some(edit) = &viewer.edit.text {
            let tools = if edit.annotation.kind == Annotated::FreeText {
                markup_ui::text_run_tools(edit.has_own_color())
            } else {
                phone::nothing()
            };
            return Some(phone::bottom(tools, done(), now.insets, ignored));
        }
        if viewer.edit.field.is_some() {
            return Some(phone::bottom(phone::nothing(), done(), now.insets, ignored));
        }
        if viewer.selection.is_some() && viewer.edit.tool == Tool::Select {
            let tools = [
                (
                    Icon::ContentCopy,
                    crate::fl!("menu-copy"),
                    TouchMessage::Copy,
                ),
                (
                    Icon::InkHighlighter,
                    crate::fl!("markup-style-highlight"),
                    TouchMessage::Mark(TextMarkup::Highlight),
                ),
                (
                    Icon::FormatUnderlined,
                    crate::fl!("markup-style-underline"),
                    TouchMessage::Mark(TextMarkup::Underline),
                ),
                (
                    Icon::FormatStrikethrough,
                    crate::fl!("markup-style-strikethrough"),
                    TouchMessage::Mark(TextMarkup::StrikeOut),
                ),
                (
                    Icon::RemoveSelection,
                    crate::fl!("markup-tool-redact"),
                    TouchMessage::Redact,
                ),
            ]
            .map(|(glyph, label, message)| phone::tool(glyph, label, touch(message)));
            return Some(phone::bottom(
                row(tools.into()).spacing(8),
                None,
                now.insets,
                ignored,
            ));
        }
        if !self.markup_bar {
            return None;
        }
        let crop = viewer.edit.area.is_some().then(|| {
            phone::tool(
                Icon::Crop,
                crate::fl!("pages-crop"),
                Message::PageAction(PageAction::Crop),
            )
        });
        let mut slots = self.markup_slots(viewer);
        // Undo, redo and Delete are in the top bar.
        slots.pop();
        let mut tools = Vec::new();
        for (index, (tool, _, _, divider)) in slots.into_iter().enumerate() {
            if divider {
                tools.push(component::toolbar_divider());
            }
            tools.push(tool);
            if index == PICTURE_SLOT {
                tools.push(phone::tool(
                    Icon::Image,
                    crate::fl!("dialog-choose-picture"),
                    touch(TouchMessage::ChoosePicture),
                ));
                tools.push(phone::tool(
                    Icon::ContentPaste,
                    crate::fl!("menu-paste"),
                    touch(TouchMessage::Paste),
                ));
            }
        }
        Some(phone::bottom(
            row(tools).spacing(4),
            crop,
            now.insets,
            ignored,
        ))
    }
}

/// The signatures, which pictures and what is pasted go after.
const PICTURE_SLOT: usize = 2;

fn sidebar_title(sidebar: Sidebar) -> String {
    match sidebar {
        Sidebar::Thumbnails => crate::fl!("pdf-tab-pages"),
        Sidebar::Contents => crate::fl!("pdf-tab-contents"),
        Sidebar::Notes => crate::fl!("pdf-tab-notes"),
        Sidebar::Bookmarks => crate::fl!("pdf-tab-bookmarks"),
        Sidebar::Search => crate::fl!("pdf-tab-search"),
    }
}
