//! The window on a phone or tablet: tools at the bottom, panels below or beside the picture, and what fingers do on it.

use iced::{Padding, Size};

use super::*;
use crate::pdf::markup::{self as shapes, Handle as Held};
use crate::pdf::pen::{Pen, Stroke};
use crate::ui::dropdown::{self, Entry};
use crate::ui::phone;
use crate::ui::touch::{Gesture, Gestures, Through};
use prev_pdf::geometry::{Point, Rect};

/// How near a side of the selection a finger takes hold of it.
const REACH: f32 = 26.0;
const CLOSER: f32 = 2.5;
const PANEL: f32 = 320.0;
/// How much of a phone's screen a panel under the picture takes.
const SHEET: f32 = 0.42;

#[derive(Debug, Clone)]
pub enum TouchMessage {
    Gesture(Gesture),
    /// On the bars and panels, which scroll by themselves.
    Ignored,
    Pen(Stroke),
    /// Starts choosing what to keep of the picture, or stops.
    Select(bool),
    More(bool),
}

pub(super) struct Touch {
    room: Size,
    insets: Padding,
    /// Until the fingers leave, what is shown is where they put it, not where it was last drawn.
    pinching: bool,
    more: bool,
    /// The selection as the finger found it, what it holds, and the pixel it landed on.
    held: Option<(Rect, Option<Held>, (f32, f32))>,
}

impl Touch {
    pub(super) fn screen(&self) -> (Size, Padding) {
        (self.room, self.insets)
    }

    fn is_wide(&self) -> bool {
        self.room.width >= phone::WIDE
    }
}

fn touch(message: TouchMessage) -> Message {
    Message::Touch(message)
}

fn ignored(_: Gesture) -> Message {
    touch(TouchMessage::Ignored)
}

impl ImageWindow {
    /// Shows the window for fingers, in a screen of `room` with `insets` covered by the system.
    pub fn set_room(&mut self, room: Size, insets: Padding) -> Task<Message> {
        let now = self.touch.get_or_insert(Touch {
            room,
            insets,
            pinching: false,
            more: false,
            held: None,
        });
        (now.room, now.insets) = (room, insets);
        self.fit_markup()
    }

    pub(super) fn fit_markup(&mut self) -> Task<Message> {
        let Some(touch) = &self.touch else {
            return Task::none();
        };
        let (room, insets) = (touch.room, touch.insets);
        self.with_markup(|window, _| window.set_room(room, insets))
            .unwrap_or_else(Task::none)
    }

    /// Edits stay in the copy shown, so closing asks about those not exported.
    pub fn set_read_only(&mut self) {
        self.read_only = true;
    }

    /// Counts the times the file was written, for a file elsewhere that follows it.
    pub fn writes(&self) -> u64 {
        self.writes
    }

    /// Hands what is shown to another app, where the file does not hold it all; `None` where it does.
    pub fn share_edited(&mut self) -> Option<Task<Message>> {
        let marked = self.markup();
        let marked = marked.is_some_and(|markup| markup.window.has_annotations());
        if !marked && !self.edits_unexported() {
            return None;
        }
        let choice = match self.items[self.current].source {
            Source::Raster(format) => editor::default_format_choice(format, false),
            Source::Svg => "png",
        };
        let format = editor::format_for_choice(choice, editor::DEFAULT_QUALITY_CHOICE)?;
        let name = editor::export_name(self.current_path(), choice);
        let path = match crate::dialog::phone::fresh("made") {
            Ok(folder) => folder.join(name),
            Err(error) => {
                self.notice = Some(error.to_string());
                return Some(Task::none());
            }
        };
        Some(self.run_export(PendingExport {
            path,
            format,
            format_choice: choice.to_owned(),
            scale: None,
            share: true,
        }))
    }

    fn state(&self) -> (u64, u64) {
        let editor = self.shown().and_then(|shown| shown.editor.as_ref());
        (self.writes, editor.map_or(0, |editor| editor.generation))
    }

    pub(super) fn now_exported(&mut self) {
        self.exported = self.state();
    }

    /// Whether the file can't take the edits, and no export holds them.
    pub(super) fn edits_unexported(&self) -> bool {
        if self.touch.is_none() || !(self.read_only || self.save_format().is_none()) {
            return false;
        }
        let editor = self.shown().and_then(|shown| shown.editor.as_ref());
        let edited = editor.is_some_and(|editor| editor.stack.can_undo());
        (edited || self.writes > 0) && self.exported != self.state()
    }

    /// Saves the edits before returning, as the app may be about to end.
    pub fn flush_now(&mut self) -> Result<(), String> {
        let Some(format) = self.save_format() else {
            return Ok(());
        };
        let path = self.current_path().to_owned();
        let index = self.current;
        let Some(shown) = self.shown_mut(index) else {
            return Ok(());
        };
        let Some(editor) = shown.editor.as_mut().filter(|editor| !editor.is_saved()) else {
            return Ok(());
        };
        let frame = match &shown.edited {
            Some(frame) if shown.kept_generation == editor.generation => Arc::clone(frame),
            _ => Arc::new(editor.render_full()()),
        };
        editor::save_in_place(&path, &frame, format, !editor.original_kept)?;
        editor.original_kept = true;
        editor.saved_generation = editor.generation;
        self.writes += 1;
        Ok(())
    }

    pub fn is_selecting(&self) -> bool {
        self.selecting
    }

    /// Closes what is open over the picture; `None` once nothing is.
    pub fn back(&mut self) -> Option<Task<Message>> {
        let touch = self.touch.as_mut()?;
        if std::mem::take(&mut touch.more) {
            return Some(Task::none());
        }
        if self.close_prompt {
            return Some(self.close_choice(CloseChoice::Cancel));
        }
        if self.export_dialog_open() {
            return Some(self.update(Message::ExportCancel));
        }
        if let Some(panel) = self.panel {
            return Some(self.update(Message::TogglePanel(panel)));
        }
        if self.selecting {
            return Some(self.touch_update(TouchMessage::Select(false)));
        }
        if !self.markup_shown() {
            return None;
        }
        let closing = self.with_markup(|window, _| {
            if window.holds_bars() || window.is_working() {
                window.back().unwrap_or_else(Task::none)
            } else {
                Task::done(pdf_window::Message::ToggleMarkupBar)
            }
        });
        Some(closing.unwrap_or_else(Task::none))
    }

    /// Whether the view is where fingers hold it, so that where it was drawn last says nothing.
    pub(super) fn is_held(&self, size: (f32, f32)) -> bool {
        self.touch.as_ref().is_some_and(|touch| touch.pinching)
            && size == (self.view.2, self.view.3)
    }

    pub(super) fn touch_update(&mut self, message: TouchMessage) -> Task<Message> {
        match message {
            TouchMessage::Ignored => Task::none(),
            TouchMessage::Gesture(gesture) => self.gestured(gesture),
            TouchMessage::Pen(stroke) => {
                self.stroked(stroke);
                Task::none()
            }
            TouchMessage::Select(selecting) => {
                self.selecting = selecting && self.editable();
                let (width, height) = self.image_size();
                self.selection = self.selecting.then_some((0.0, 0.0, width, height));
                self.panel = None;
                self.fit = if self.selecting {
                    // Clear of the edges, where the system takes swipes.
                    let room = (self.view.2 - 2.0 * REACH, self.view.3 - 2.0 * REACH);
                    Fit::Zoom(view::resolve_zoom(Fit::Fit, self.image_size(), room))
                } else {
                    Fit::Fit
                };
                self.schedule()
            }
            TouchMessage::More(open) => {
                if let Some(touch) = &mut self.touch {
                    touch.more = open;
                }
                Task::none()
            }
        }
    }

    fn gestured(&mut self, gesture: Gesture) -> Task<Message> {
        if let Some(touch) = &mut self.touch {
            touch.pinching = match gesture {
                Gesture::Pinch { .. } => true,
                Gesture::Pinched => false,
                _ => touch.pinching,
            };
        }
        match gesture {
            Gesture::Scroll(by) => self.scroll_by(by.x, by.y),
            Gesture::Pinch { factor, around, .. } => self.zoom_by(factor, (around.x, around.y)),
            Gesture::DoubleTap(at) if self.is_fitted() => self.zoom_by(CLOSER, (at.x, at.y)),
            Gesture::DoubleTap(_) => self.fit_whole(),
            _ => Task::none(),
        }
    }

    /// The selection, in order, in image pixels.
    fn selected(&self) -> Option<Rect> {
        let (x0, y0, x1, y1) = self.selection?;
        Some(Rect::new(x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1)))
    }

    fn stroked(&mut self, stroke: Stroke) {
        let Some(placement) = self.placement() else {
            return;
        };
        let (left, top) = (self.view.0, self.view.1);
        let zoom = placement.zoom.max(f32::EPSILON);
        let (width, height) = self.image_size();
        let pixel = |at: iced::Point| {
            (
                ((left + at.x - placement.image.x) / zoom).clamp(0.0, width),
                ((top + at.y - placement.image.y) / zoom).clamp(0.0, height),
            )
        };
        let rect = self.selected();
        let Some(touch) = &mut self.touch else {
            return;
        };
        match stroke {
            Stroke::Down(at) => {
                let from = pixel(at);
                let reach = REACH / zoom;
                let corner = (
                    (left + at.x - placement.image.x) / zoom,
                    (top + at.y - placement.image.y) / zoom,
                );
                touch.held = rect.map(|rect| {
                    let held = shapes::hit_edge(rect, Point::new(corner.0, corner.1), reach);
                    let held = held.or_else(|| side(rect, corner, reach));
                    (rect, held, from)
                });
            }
            Stroke::Move(at) => {
                let Some((rect, held, from)) = touch.held else {
                    return;
                };
                let to = pixel(at);
                let (dx, dy) = (to.0 - from.0, to.1 - from.1);
                let rect = match held {
                    Some(Held::Edge { x, y }) => shapes::resized(rect, x, y, dx, dy, false),
                    _ => {
                        let dx = dx.clamp(-rect.x0, (width - rect.x1).max(-rect.x0));
                        let dy = dy.clamp(-rect.y0, (height - rect.y1).max(-rect.y0));
                        Rect::new(rect.x0 + dx, rect.y0 + dy, rect.x1 + dx, rect.y1 + dy)
                    }
                };
                self.selection = Some((
                    rect.x0.max(0.0),
                    rect.y0.max(0.0),
                    rect.x1.min(width),
                    rect.y1.min(height),
                ));
            }
            Stroke::Tap(_) | Stroke::Up(_) => touch.held = None,
            Stroke::Lost => {
                if let Some((rect, ..)) = touch.held.take() {
                    self.selection = Some((rect.x0, rect.y0, rect.x1, rect.y1));
                }
            }
        }
    }

    // What is shown.

    pub(super) fn touch_view(&self) -> Option<Element<'_, Message>> {
        let touch = self.touch.as_ref()?;
        let index = self.current;
        let wrap = super::markup::wrap(index);
        let (canvas, overlay) = match self.markup_parts() {
            Some(parts) => (parts.canvas.map(wrap.clone()), parts.overlay.map(wrap)),
            None => (self.touch_canvas(), phone::nothing()),
        };
        let inspecting = self.panel == Some(Panel::Inspector) && !touch.is_wide();
        let marking = self.markup().and_then(|markup| markup.window.touch_parts());
        let (bar, bottom) = match marking {
            Some((bar, bottom)) => {
                let wrap = super::markup::wrap(index);
                let bar = bar.into_iter().map(|tool| tool.map(wrap.clone())).collect();
                (bar, bottom.map(|bottom| bottom.map(wrap)))
            }
            None => (self.touch_bar(touch, inspecting), self.touch_bottom(touch)),
        };
        let side = match self.panel {
            Some(panel) if touch.is_wide() => self.touch_panel(panel, touch),
            _ => phone::nothing(),
        };
        let below = match self.panel {
            Some(panel) if !touch.is_wide() && !inspecting => self.touch_panel(panel, touch),
            _ => phone::nothing(),
        };
        let sheet = if inspecting {
            let content = container(self.inspector_panel()).padding(20);
            let sheet = container(phone::list(
                component::scroll(content).height(Fill),
                ignored,
            ))
            .width(Fill)
            .height(Fill)
            .padding(touch.insets.top(0))
            .style(style::surface);
            iced::widget::opaque(sheet)
        } else {
            phone::nothing()
        };
        let bottom = bottom
            .filter(|_| !inspecting && (self.panel.is_none() || touch.is_wide()))
            .unwrap_or_else(phone::nothing);
        let content = iced::widget::stack![iced::widget::row![canvas, side], sheet];
        let page = iced::widget::column![
            phone::top(bar, touch.insets),
            content.height(Fill),
            below,
            bottom
        ];
        let page = container(page)
            .width(Fill)
            .height(Fill)
            .style(style::surface);
        let page: Element<'_, Message> = match &self.notice {
            Some(notice) => {
                component::snackbar_above_bar(page, notice, Message::DismissNotice, true)
            }
            None => page.into(),
        };
        let page = match self.export_choice.as_ref().filter(|choice| choice.open) {
            Some(choice) => self.export_dialog_view(page, choice),
            None => page,
        };
        let page = if self.close_prompt {
            self.close_prompt_view(page)
        } else {
            page
        };
        Some(iced::widget::stack![page, overlay].into())
    }

    fn touch_canvas(&self) -> Element<'_, Message> {
        let canvas = Gestures::new(self.canvas(), |gesture| {
            touch(TouchMessage::Gesture(gesture))
        })
        .through(Through::Scrolling);
        Pen::new(
            canvas,
            |_| self.selecting,
            |stroke| touch(TouchMessage::Pen(stroke)),
        )
        .into()
    }

    fn touch_bar<'a>(&'a self, now: &Touch, inspecting: bool) -> Vec<Element<'a, Message>> {
        let back = |message| phone::tool(Icon::ArrowBack, crate::fl!("menu-back"), message);
        if inspecting {
            return vec![
                back(Message::TogglePanel(Panel::Inspector)),
                phone::title(crate::fl!("image-inspector")),
            ];
        }
        let name = self
            .current_path()
            .file_stem()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut bar = vec![back(Message::CloseWindow), phone::title(name)];
        let shown = self.shown();
        let editor = shown.and_then(|shown| shown.editor.as_ref());
        let (undo, redo) = match self.markup() {
            Some(markup) => markup.window.can_undo(),
            None => editor.map_or((false, false), |editor| {
                (editor.stack.can_undo(), editor.stack.can_redo())
            }),
        };
        let markable = shown.is_some_and(Shown::is_editable);
        if markable {
            bar.push(phone::tool(
                Icon::Undo,
                crate::fl!("image-undo"),
                undo.then_some(Message::Undo),
            ));
            bar.push(phone::tool(
                Icon::Redo,
                crate::fl!("image-redo"),
                redo.then_some(Message::Redo),
            ));
        }
        if now.is_wide() {
            for (glyph, label, message) in [
                (
                    Icon::ZoomOut,
                    crate::fl!("image-zoom-out"),
                    Message::ZoomOut,
                ),
                (Icon::ZoomIn, crate::fl!("image-zoom-in"), Message::ZoomIn),
                (Icon::FitPage, crate::fl!("image-fit"), Message::FitToWindow),
            ] {
                bar.push(phone::tool(glyph, label, message));
            }
        }
        if markable {
            bar.push(phone::tool(
                Icon::EditDocument,
                crate::fl!("image-markup"),
                Message::ToggleMarkup,
            ));
        }
        let svg = matches!(self.items[self.current].source, Source::Svg);
        let mut entries = vec![
            Entry::item(crate::fl!("assistant-title"), Message::ToggleAssistant)
                .icon(Icon::SmartToy),
            Entry::item(crate::fl!("settings-title"), Message::Settings).icon(Icon::Settings),
            Entry::item(
                crate::fl!("image-inspector"),
                Message::TogglePanel(Panel::Inspector),
            )
            .icon(Icon::Info),
        ];
        if markable || svg {
            entries.push(
                Entry::item(crate::fl!("image-export"), Message::Export).icon(Icon::FileExport),
            );
        }
        if self.shown().is_some() {
            entries.extend([
                Entry::item(crate::fl!("common-share"), Message::Share).icon(Icon::Upload),
                Entry::item(crate::fl!("menu-print"), Message::Print).icon(Icon::Print),
                Entry::divider(),
            ]);
        }
        entries.push(Entry::item(crate::fl!("action-open"), Message::Open).icon(Icon::FolderOpen));
        bar.push(
            dropdown::icon_menu(Icon::MoreVert, entries)
                .size(ui::button::Size::Small)
                .tip(crate::fl!("app-toolbar-more"))
                .open(now.more, |open| touch(TouchMessage::More(open)))
                .into(),
        );
        bar
    }

    fn touch_bottom<'a>(&'a self, now: &Touch) -> Option<Element<'a, Message>> {
        let _fixed = ui::dir::fixed();
        if !self.editable() {
            return None;
        }
        let row =
            |tools: Vec<Element<'a, Message>>| iced::widget::row(tools).spacing(8).align_y(Center);
        if self.selecting {
            let cancel = ui::button(Kind::Text, crate::fl!("common-cancel"))
                .on_press(touch(TouchMessage::Select(false)));
            let crop = ui::with_icon(Kind::Filled, Icon::Crop, crate::fl!("menu-crop"))
                .on_press(Message::Edit(Edit::Crop));
            return Some(phone::bottom(
                row(vec![cancel.into()]),
                Some(crop.into()),
                now.insets,
                ignored,
            ));
        }
        // Markup lies on the picture as it is.
        let plain = !self.marked();
        let tool =
            |glyph, label, message: Message| phone::tool(glyph, label, plain.then_some(message));
        let edit = |glyph, label, edit| tool(glyph, label, Message::Edit(edit));
        let panel = |glyph, label, panel| tool(glyph, label, Message::TogglePanel(panel));
        let tools = vec![
            tool(
                Icon::Crop,
                crate::fl!("menu-crop"),
                touch(TouchMessage::Select(true)),
            ),
            edit(
                Icon::RotateLeft,
                crate::fl!("image-rotate-left"),
                Edit::RotateLeft,
            ),
            edit(
                Icon::RotateRight,
                crate::fl!("image-rotate-right"),
                Edit::RotateRight,
            ),
            edit(
                Icon::Flip,
                crate::fl!("image-flip-horizontal"),
                Edit::FlipHorizontal,
            ),
            edit(
                Icon::FlipVertical,
                crate::fl!("image-flip-vertical"),
                Edit::FlipVertical,
            ),
            panel(
                Icon::Resize,
                crate::fl!("image-adjust-size-tool"),
                Panel::AdjustSize,
            ),
            panel(
                Icon::Tune,
                crate::fl!("image-adjust-color-tool"),
                Panel::AdjustColor,
            ),
        ];
        Some(phone::bottom(row(tools), None, now.insets, ignored))
    }

    /// A panel beside the picture, or under it where there is no room, so its effect shows.
    fn touch_panel<'a>(&'a self, panel: Panel, now: &Touch) -> Element<'a, Message> {
        let (title, content) = match panel {
            Panel::AdjustColor => (crate::fl!("image-adjust-color"), self.color_panel()),
            Panel::AdjustSize => (crate::fl!("image-adjust-size"), self.size_panel()),
            Panel::Inspector => (crate::fl!("image-inspector"), self.inspector_panel()),
        };
        let close = phone::tool(
            Icon::Close,
            crate::fl!("common-close"),
            Message::TogglePanel(panel),
        );
        let bar = container(iced::widget::row![phone::title(title), close].align_y(Center))
            .padding(Padding::from([4, 8]).left(20));
        let content = container(content).padding(Padding::from([0, 20]).bottom(20));
        // Its sliders and fields take fingers themselves.
        let list = component::scroll(content).height(Fill);
        let card = container(iced::widget::column![bar, list]).style(style::chrome);
        let card = if now.is_wide() {
            card.width(PANEL).height(Fill).padding(Padding {
                top: 0.0,
                left: 0.0,
                ..now.insets
            })
        } else {
            let height = (now.room.height * SHEET)
                .min(now.room.height - now.insets.top - phone::BAR - now.insets.bottom);
            card.width(Fill)
                .height(height + now.insets.bottom)
                .padding(Padding {
                    top: 0.0,
                    ..now.insets
                })
        };
        phone::Fingertip::new(iced::widget::opaque(card)).into()
    }
}

/// The side of `rect` along which `at` is, as a finger need not find its middle.
fn side(rect: Rect, at: (f32, f32), reach: f32) -> Option<Held> {
    let across = at.0 > rect.x0 - reach && at.0 < rect.x1 + reach;
    let along = at.1 > rect.y0 - reach && at.1 < rect.y1 + reach;
    let near = |side: f32, at: f32| (side - at).abs() <= reach;
    let x = match () {
        () if !along => 0,
        () if near(rect.x0, at.0) => -1,
        () if near(rect.x1, at.0) => 1,
        () => 0,
    };
    let y = match () {
        () if !across || x != 0 => 0,
        () if near(rect.y0, at.1) => -1,
        () if near(rect.y1, at.1) => 1,
        () => 0,
    };
    (x != 0 || y != 0).then_some(Held::Edge { x, y })
}
