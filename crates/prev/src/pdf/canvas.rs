//! Draws the visible pages of a `PdfViewer` and turns mouse input into
//! viewer messages. Sized to the whole document; meant to sit inside a
//! scrollable, and only draws what the scrollable shows.

use iced::advanced::image::{FilterMethod, Image};
use iced::advanced::layout::{self, Layout};
use iced::advanced::mouse::click::{self, Click};
use iced::advanced::renderer::{self, Headless, Quad};
use iced::advanced::widget::{self, Tree, Widget};
use iced::advanced::{Clipboard, Shell};
use iced::keyboard::{self, Modifiers};
use iced::mouse::{self, Cursor, ScrollDelta};
use iced::widget::image::Handle as ImageHandle;
use iced::{
    Background, Border, Color, Element, Event, Length, Rectangle, Shadow, Size, Theme, window,
};

use super::colors;
use super::layout::{Area, visible_tiles};
use super::markup::{self, Handle, Tool};
use super::overlay::{self, Mapping};
use super::viewer::{PdfMessage, PdfViewer, Zoom};
use crate::ui::pinch;
use prev_pdf::annotation::{Annotation, FieldKind, Kind};

const LINE_SCROLL_ZOOM: f32 = 1.1;

pub struct PageCanvas<'a, Message> {
    viewer: &'a PdfViewer,
    on_message: Box<dyn Fn(PdfMessage) -> Message + 'a>,
    /// Page background, black in slideshow.
    backdrop: Option<Color>,
}

impl<'a, Message> PageCanvas<'a, Message> {
    pub fn new(viewer: &'a PdfViewer, on_message: impl Fn(PdfMessage) -> Message + 'a) -> Self {
        Self {
            viewer,
            on_message: Box::new(on_message),
            backdrop: None,
        }
    }

    pub fn backdrop(mut self, color: Color) -> Self {
        self.backdrop = Some(color);
        self
    }
}

#[derive(Default)]
struct State {
    pressed: bool,
    /// A pan was begun here. The viewer knows too, and still does when this
    /// state is made anew, but only once it has its message: a quick click
    /// is over by then.
    grabbed: bool,
    last_click: Option<Click>,
    modifiers: Modifiers,
    reported_view: Option<Area>,
}

/// The part of the canvas shown by the enclosing scrollable, in document space.
fn visible_area(bounds: Rectangle, viewport: &Rectangle) -> Area {
    Area {
        x: viewport.x - bounds.x,
        y: viewport.y - bounds.y,
        width: viewport.width,
        height: viewport.height,
    }
}

/// A position as a widget in a scrollable gets it, from the corner of what
/// the scrollable shows: scrolling does not change it, only the pointer.
pub fn in_view(position: iced::Point, viewport: &Rectangle) -> (f32, f32) {
    (position.x - viewport.x, position.y - viewport.y)
}

/// Across the round end of a selection made with a finger.
const END_KNOB: f32 = 14.0;

/// Pixels of scrolling that make one zoom step. macOS reports most mice,
/// not only touchpads, as moving by pixels, a few at a time, so a notch
/// there is only a handful of them.
const PIXELS_PER_ZOOM_STEP: f32 = if cfg!(target_os = "macos") { 3.0 } else { 40.0 };

/// How much a wheel event zooms by, if it does: a pinch, and the wheel with
/// the command key held.
pub fn wheel_zoom(event: &Event, modifiers: Modifiers) -> Option<f32> {
    pinch::factor(event).or_else(|| match event {
        Event::Mouse(mouse::Event::WheelScrolled { delta }) if modifiers.command() => {
            Some(LINE_SCROLL_ZOOM.powf(wheel_steps(delta)))
        }
        _ => None,
    })
}

/// How many zoom steps a wheel event makes. A mouse wheel moves by whole
/// lines, and a slow notch reported as a fraction of one still counts for
/// a step; touchpads, and on macOS most mice, move by pixels.
fn wheel_steps(delta: &ScrollDelta) -> f32 {
    match *delta {
        ScrollDelta::Lines { y, .. } if y != 0.0 => y.signum() * y.abs().max(1.0),
        ScrollDelta::Lines { .. } => 0.0,
        ScrollDelta::Pixels { y, .. } => y / PIXELS_PER_ZOOM_STEP,
    }
}

impl<Message> PageCanvas<'_, Message> {
    /// The radius of the eraser's circle, when it is what the pointer is.
    fn eraser(&self) -> Option<f32> {
        let plain = self.viewer.panning() || self.viewer.command() || self.backdrop.is_some();
        self.viewer.eraser_radius().filter(|_| !plain)
    }

    /// The cursor for markup tools, annotations and form fields.
    fn editing_interaction(&self, x: f32, y: f32) -> Option<mouse::Interaction> {
        let viewer = self.viewer;
        if self.backdrop.is_some() {
            return None;
        }
        match viewer.edit.tool {
            Tool::Select => {}
            Tool::Highlight(_) => return Some(mouse::Interaction::Text),
            Tool::Area => {
                let handle = viewer
                    .dragged_handle()
                    .or_else(|| viewer.area_handle_at(x, y).map(|(_, _, handle, _)| handle));
                return Some(handle.map_or(mouse::Interaction::Crosshair, handle_interaction));
            }
            Tool::Redact => {
                let handle = viewer
                    .dragged_handle()
                    .or_else(|| viewer.redaction_at(x, y).map(|(_, _, handle, _)| handle));
                return Some(match handle {
                    Some(Handle::Body) => mouse::Interaction::Idle,
                    Some(handle) => handle_interaction(handle),
                    None => mouse::Interaction::Crosshair,
                });
            }
            // The circle drawn for it is the pointer.
            Tool::Eraser(_) => return Some(mouse::Interaction::Hidden),
            _ => return Some(mouse::Interaction::Crosshair),
        }
        // A drag keeps its pointer, wherever it goes.
        if let Some(handle) = viewer.dragged_handle() {
            return Some(match handle {
                Handle::Body => mouse::Interaction::Idle,
                handle => handle_interaction(handle),
            });
        }
        let per_pixel = 1.0 / super::layout::points_to_pixels(viewer.layout.zoom);
        if let Some((page, annotation)) = viewer.selected_annotation() {
            let point = viewer.layout.to_page(page, x, y)?;
            match markup::hit_handle(annotation, point, viewer.handle_pixels() * per_pixel) {
                Some(Handle::Body) if markup::movable(annotation) => {
                    return Some(mouse::Interaction::Idle);
                }
                Some(Handle::Body) | None => {}
                Some(handle) => return Some(handle_interaction(handle)),
            }
        }
        let (page, point) = viewer.layout.hit(x, y)?;
        let markup = viewer.markup.get(&page)?;
        let slop = viewer.hit_slop() * per_pixel.max(1.0);
        if markup::hit_annotation(&markup.annotations, point, slop).is_some() {
            return Some(mouse::Interaction::Idle);
        }
        let field = markup
            .fields
            .iter()
            .find(|field| field.rect.contains(point) && !field.read_only)?;
        Some(match field.kind {
            FieldKind::Text { .. } => mouse::Interaction::Text,
            FieldKind::Button | FieldKind::Signature => return None,
            _ => mouse::Interaction::Idle,
        })
    }
}

impl<Message> Widget<Message, Theme, iced::Renderer> for PageCanvas<'_, Message> {
    fn tag(&self) -> widget::tree::Tag {
        widget::tree::Tag::of::<State>()
    }

    fn state(&self) -> widget::tree::State {
        widget::tree::State::new(State::default())
    }

    fn size(&self) -> Size<Length> {
        let content = self.viewer.layout.content;
        Size::new(Length::Fixed(content.width), Length::Fixed(content.height))
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let content = self.viewer.layout.content;
        layout::Node::new(limits.resolve(
            Length::Fixed(content.width),
            Length::Fixed(content.height),
            Size::new(content.width, content.height),
        ))
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: Cursor,
        _renderer: &iced::Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        let bounds = layout.bounds();

        // Report the visible area whenever it changes: scrolling and resizing.
        let view = visible_area(bounds, viewport);
        if state.reported_view != Some(view) && view.width > 0.0 && view.height > 0.0 {
            state.reported_view = Some(view);
            if view != self.viewer.view {
                shell.publish((self.on_message)(PdfMessage::ViewChanged(view)));
            }
        }

        // The eraser's circle goes with the pointer, and away with it.
        if self.eraser().is_some()
            && matches!(
                event,
                Event::Mouse(mouse::Event::CursorMoved { .. } | mouse::Event::CursorLeft)
            )
        {
            shell.request_redraw();
        }

        let to_document = |point: iced::Point| (point.x - bounds.x, point.y - bounds.y);
        let panning = state.grabbed || self.viewer.panning();
        match event {
            Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers)) => {
                // Always sent: this widget's state is new whenever the
                // layout around it changes, so it cannot tell what changed.
                if modifiers.shift() != self.viewer.shift() {
                    shell.publish((self.on_message)(PdfMessage::Shift(modifiers.shift())));
                }
                // With the command key, a drag pans and the pointer stays
                // the plain arrow over text.
                if modifiers.command() != self.viewer.command() {
                    shell.publish((self.on_message)(PdfMessage::Command(modifiers.command())));
                }
                state.modifiers = *modifiers
            }
            // With the command key (Ctrl, ⌘ on macOS), dragging moves the
            // view around whatever tool is chosen. The middle button
            // scrolls as in a browser, which the scrollable does.
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
                if self.viewer.command() =>
            {
                if let Some(position) = cursor.position_over(*viewport) {
                    state.grabbed = true;
                    shell.publish((self.on_message)(PdfMessage::Grab {
                        pointer: in_view(position, viewport),
                        view: (view.x, view.y),
                    }));
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) if panning => {
                if let Some(position) = cursor.land().position() {
                    let pointer = in_view(position, viewport);
                    shell.publish((self.on_message)(PdfMessage::Pan(pointer)));
                }
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if panning => {
                state.grabbed = false;
                shell.publish((self.on_message)(PdfMessage::LetGo));
                shell.capture_event();
            }
            // Two fingers resting on a touchpad would pull the page away
            // from the pointer.
            Event::Mouse(mouse::Event::WheelScrolled { .. }) if panning => {
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let Some(position) = cursor.position_over(*viewport) else {
                    return;
                };
                let click = Click::new(position, mouse::Button::Left, state.last_click);
                state.last_click = Some(click);
                state.pressed = true;
                let clicks = match click.kind() {
                    click::Kind::Single => 1,
                    click::Kind::Double => 2,
                    click::Kind::Triple => 3,
                };
                let (x, y) = to_document(position);
                shell.publish((self.on_message)(PdfMessage::Press { x, y, clicks }));
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) if state.pressed => {
                // The event has window coordinates; the cursor given to this
                // widget is already moved by the scroll offset. Past the
                // view's edge the scrollable hands it on as levitating; a
                // drag goes on following it there.
                let Some(position) = cursor.land().position() else {
                    return;
                };
                let (x, y) = to_document(position);
                shell.publish((self.on_message)(PdfMessage::Drag { x, y }));
            }
            // A drag out of the window took the pointer, and with it the
            // release; the press is over.
            Event::Mouse(mouse::Event::CursorLeft) if state.pressed => {
                state.pressed = false;
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if state.pressed => {
                state.pressed = false;
                let (x, y) = cursor.land().position().map_or((0.0, 0.0), to_document);
                shell.publish((self.on_message)(PdfMessage::Release { x, y }));
            }
            Event::Mouse(mouse::Event::WheelScrolled { .. }) => {
                let Some(position) = cursor.position_over(*viewport) else {
                    return;
                };
                let Some(factor) = wheel_zoom(event, state.modifiers) else {
                    return;
                };
                if factor != 1.0 {
                    let anchor = in_view(position, viewport);
                    shell.publish((self.on_message)(PdfMessage::Zoom(Zoom::By {
                        factor,
                        anchor,
                    })));
                }
                shell.capture_event();
            }
            Event::Window(window::Event::RedrawRequested(_)) => {}
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout<'_>,
        cursor: Cursor,
        viewport: &Rectangle,
        _renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        // Panning, or about to with the command key held: the plain arrow,
        // not the I-beam over text.
        if self.viewer.panning() || self.viewer.command() && cursor.is_over(*viewport) {
            return mouse::Interaction::Idle;
        }
        let Some(position) = cursor.position_over(*viewport) else {
            return mouse::Interaction::None;
        };
        let bounds = layout.bounds();
        let (x, y) = (position.x - bounds.x, position.y - bounds.y);
        if let Some(interaction) = self.editing_interaction(x, y) {
            return interaction;
        }
        if self.viewer.link_at(x, y).is_some() {
            mouse::Interaction::Idle
        } else if self.viewer.is_over_text(x, y) {
            mouse::Interaction::Text
        } else {
            mouse::Interaction::None
        }
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        cursor: Cursor,
        viewport: &Rectangle,
    ) {
        use iced::advanced::Renderer as _;
        use iced::advanced::image::Renderer as _;

        let bounds = layout.bounds();
        let viewer = self.viewer;
        if let Some(color) = self.backdrop {
            renderer.fill_quad(
                Quad {
                    bounds: *viewport,
                    ..Quad::default()
                },
                Background::Color(color),
            );
        }
        let view = visible_area(bounds, viewport);
        let scale = viewer.render_scale();
        let points_to_pixels = scale / viewer.device_scale;
        let selection_color = colors::selection_on(theme, colors::page(viewer.colors));

        let pages: Vec<(usize, Rectangle)> = viewer
            .layout
            .visible_pages(&view)
            .into_iter()
            .filter_map(|page| {
                let area = viewer.layout.page_area(page)?;
                Some((
                    page,
                    snapped_page(bounds, viewport, &area, viewer.device_scale),
                ))
            })
            .collect();

        // Previews and tiles share the linear filter: iced batches images by
        // filter method, which would otherwise reorder them.
        //
        // Without a graphics card, iced redraws only the parts of the window
        // that changed, but draws a shadow whole each time, so the page under
        // one gets darker with every move of the eraser. A thin edge stands
        // in for the shadow there.
        let plain_edge = renderer.name() == "tiny-skia";
        for &(page, page_rect) in &pages {
            if plain_edge && self.backdrop.is_none() {
                renderer.fill_quad(
                    Quad {
                        bounds: page_rect.expand(1.0),
                        ..Quad::default()
                    },
                    Background::Color(crate::ui::Scheme::of(theme).outline_variant),
                );
            }
            let shadow = if self.backdrop.is_some() || plain_edge {
                Shadow::default()
            } else {
                crate::ui::elevation::shadow(&crate::ui::Scheme::of(theme), 2)
            };
            // Quads soften their edges over about a pixel, so the white
            // backing sits a device pixel inside the page, where the tiles
            // drawn over it hide that edge.
            let inset = 1.0 / viewer.device_scale.max(0.01);
            renderer.fill_quad(
                Quad {
                    bounds: Rectangle {
                        x: page_rect.x + inset,
                        y: page_rect.y + inset,
                        width: (page_rect.width - 2.0 * inset).max(0.0),
                        height: (page_rect.height - 2.0 * inset).max(0.0),
                    },
                    border: Border::default(),
                    shadow,
                    snap: false,
                },
                Background::Color(colors::page(viewer.colors)),
            );
            let area = viewer.layout.page_area(page).unwrap_or_default();
            let tiles: Vec<_> = visible_tiles(&area, &view, viewer.device_scale)
                .into_iter()
                .map(|tile| {
                    let rect = Rectangle::new(
                        iced::Point::new(
                            page_rect.x + tile.x as f32 / viewer.device_scale,
                            page_rect.y + tile.y as f32 / viewer.device_scale,
                        ),
                        Size::new(
                            tile.width as f32 / viewer.device_scale,
                            tile.height as f32 / viewer.device_scale,
                        ),
                    );
                    (rect, viewer.tile(&viewer.tile_key(page, &tile)))
                })
                .collect();
            // While tiles render, as after a zoom, the page's tiles from the
            // zooms before stand in, over its preview for what they miss.
            if tiles.iter().any(|(_, handle)| handle.is_none()) {
                if let Some(preview) = viewer.previews.get(&page) {
                    renderer.draw_image(
                        Image::new(preview.clone()).filter_method(FilterMethod::Linear),
                        page_rect,
                        *viewport,
                    );
                }
                for (pixels, scale, handle) in viewer.stand_in_tiles(page) {
                    let per_pixel = points_to_pixels / scale;
                    let rect = Rectangle::new(
                        iced::Point::new(
                            page_rect.x + pixels.x as f32 * per_pixel,
                            page_rect.y + pixels.y as f32 * per_pixel,
                        ),
                        Size::new(
                            pixels.width as f32 * per_pixel,
                            pixels.height as f32 * per_pixel,
                        ),
                    );
                    if rect.intersects(viewport) {
                        renderer.draw_image(
                            Image::new(handle.clone()).filter_method(FilterMethod::Linear),
                            rect,
                            *viewport,
                        );
                    }
                }
            }
            for (rect, handle) in tiles {
                if let Some(handle) = handle {
                    renderer.draw_image(
                        Image::new(handle.clone()).filter_method(FilterMethod::Linear),
                        rect,
                        *viewport,
                    );
                }
            }
            // An annotation being moved: the page without it where it was,
            // then the annotation where it is going.
            let on_page = |rect: prev_pdf::geometry::Rect| {
                Rectangle::new(
                    iced::Point::new(
                        page_rect.x + rect.x0 * points_to_pixels,
                        page_rect.y + rect.y0 * points_to_pixels,
                    ),
                    Size::new(
                        rect.width() * points_to_pixels,
                        rect.height() * points_to_pixels,
                    ),
                )
            };
            let draw = |renderer: &mut iced::Renderer, handle: &ImageHandle, rect| {
                renderer.draw_image(
                    Image::new(handle.clone()).filter_method(FilterMethod::Linear),
                    on_page(rect),
                    page_rect,
                );
            };
            let fill = |renderer: &mut iced::Renderer, parts: Vec<Rectangle>, color: Color| {
                let Some(clip) = page_rect.intersection(viewport) else {
                    return;
                };
                renderer.with_layer(clip, |renderer| {
                    for bounds in parts {
                        renderer.fill_quad(
                            Quad {
                                bounds,
                                ..Quad::default()
                            },
                            Background::Color(color),
                        );
                    }
                });
            };
            let filling = |text_box: &Annotation| {
                let style = colors::annotation(viewer.colors, text_box).style;
                let color = style.color?;
                Some(overlay::color(color, style.opacity.clamp(0.0, 1.0)))
            };
            if let Some(typed) = viewer.typed_box(page).filter(|typed| !typed.on_page) {
                match (typed.without, typed.before) {
                    (Some((without, area)), _) => draw(renderer, without, area),
                    (None, Some(before)) => {
                        fill(renderer, vec![on_page(before)], colors::page(viewer.colors));
                    }
                    (None, None) => {}
                }
                if let Some(color) = filling(typed.shown) {
                    fill(renderer, vec![on_page(typed.shown.rect)], color);
                }
            }
            if let Some(lift) = viewer.lift_images(page) {
                draw(renderer, lift.without, lift.from);
                let Some((text_box, covered)) = &lift.text_box else {
                    draw(renderer, lift.alone, lift.to);
                    continue;
                };
                let pixel = viewer.device_scale.max(0.01);
                let Some(clip) = page_rect.intersection(viewport) else {
                    continue;
                };
                let inner = whole_pixels(on_page(*covered), viewport, pixel);
                if let Some(color) = filling(text_box) {
                    fill(renderer, around(on_page(text_box.rect), inner), color);
                }
                if let Some(clip) = inner.intersection(&clip) {
                    renderer.with_layer(clip, |renderer| draw(renderer, lift.alone, lift.to));
                }
            }
        }

        // Quads draw before images within a layer, so highlights need their own.
        renderer.with_layer(*viewport, |renderer| {
            for &(page, page_rect) in &pages {
                let to_screen = |rect: prev_pdf::geometry::Rect| {
                    Rectangle::new(
                        iced::Point::new(
                            page_rect.x + rect.x0 * points_to_pixels,
                            page_rect.y + rect.y0 * points_to_pixels,
                        ),
                        Size::new(
                            rect.width() * points_to_pixels,
                            rect.height() * points_to_pixels,
                        ),
                    )
                };
                for (rect, current) in viewer.page_matches(page) {
                    let color = if current {
                        Color::from_rgba8(255, 150, 0, 0.55)
                    } else {
                        Color::from_rgba8(255, 230, 0, 0.45)
                    };
                    renderer.fill_quad(
                        Quad {
                            bounds: to_screen(rect),
                            ..Quad::default()
                        },
                        Background::Color(color),
                    );
                }
                // An area an agent points at, outlined in the accent.
                if let Some((pointed_page, rect, _)) = viewer.pointed
                    && pointed_page == page
                {
                    let accent = colors::accent(theme, viewer.colors);
                    // Room around the area, and a shadow that sets the
                    // outline off on light and dark pages alike.
                    let bounds = to_screen(rect).expand(6.0);
                    renderer.fill_quad(
                        Quad {
                            bounds,
                            border: Border {
                                color: accent,
                                width: 4.0,
                                radius: 8.0.into(),
                            },
                            shadow: Shadow {
                                color: Color::from_rgba8(0, 0, 0, 0.45),
                                offset: iced::Vector::ZERO,
                                blur_radius: 10.0,
                            },
                            ..Quad::default()
                        },
                        Background::Color(Color { a: 0.15, ..accent }),
                    );
                }
                // Fillable form fields get Preview's light blue tint.
                if viewer.edit.tool == Tool::Select
                    && self.backdrop.is_none()
                    && let Some(markup) = viewer.markup.get(&page)
                {
                    for field in markup.fields.iter().filter(|field| {
                        !field.read_only
                            && !matches!(field.kind, FieldKind::Button | FieldKind::Signature)
                    }) {
                        let bounds = to_screen(field.rect);
                        // Radio buttons are round, so their tint is too.
                        let radius = if field.kind == FieldKind::Radio {
                            bounds.width.min(bounds.height) / 2.0
                        } else {
                            0.0
                        };
                        renderer.fill_quad(
                            Quad {
                                bounds,
                                border: Border {
                                    radius: radius.into(),
                                    ..Border::default()
                                },
                                ..Quad::default()
                            },
                            Background::Color(Color::from_rgba8(80, 140, 255, 0.12)),
                        );
                    }
                }
                if let (Some(selection), Some(text)) =
                    (viewer.page_selection(page), viewer.texts.get(&page))
                {
                    for rect in text.highlight(selection) {
                        renderer.fill_quad(
                            Quad {
                                bounds: to_screen(rect),
                                ..Quad::default()
                            },
                            Background::Color(selection_color),
                        );
                    }
                }
                let ends = viewer.selection_ends().filter(|_| viewer.reach > 1.0);
                for (end, (at, rect)) in ends.into_iter().flatten().enumerate() {
                    if at != page {
                        continue;
                    }
                    let rect = to_screen(rect);
                    let x = if end == 0 {
                        rect.x
                    } else {
                        rect.x + rect.width
                    };
                    let accent = Background::Color(colors::accent(theme, viewer.colors));
                    let stem = Rectangle {
                        x: x - 1.0,
                        width: 2.0,
                        ..rect
                    };
                    let knob = Rectangle {
                        x: x - END_KNOB / 2.0,
                        y: rect.y + rect.height,
                        width: END_KNOB,
                        height: END_KNOB,
                    };
                    for (bounds, radius) in [(stem, 0.0), (knob, END_KNOB / 2.0)] {
                        renderer.fill_quad(
                            Quad {
                                bounds,
                                border: iced::border::rounded(radius),
                                ..Quad::default()
                            },
                            accent,
                        );
                    }
                }
            }
        });

        if self.backdrop.is_some() {
            return;
        }
        // Annotations being made or moved, and the selection, as vector
        // geometry above everything else.
        use iced::advanced::graphics::geometry::Renderer as _;
        let accent = colors::accent(theme, viewer.colors);
        let mut frame = iced::widget::canvas::Frame::new(renderer, viewport.size());
        let mapping_for = |page: usize| {
            let (_, page_rect) = pages.iter().find(|(visible, _)| *visible == page)?;
            Some(Mapping {
                origin: iced::Point::new(page_rect.x - viewport.x, page_rect.y - viewport.y),
                scale: points_to_pixels,
            })
        };
        let preview = viewer.preview();
        // A moved annotation shows as its own image. Until that is ready it
        // stays as the page shows it, rather than as an outline, which is
        // all text boxes and images would get here.
        let lifted = |page: usize, id: &str| {
            viewer
                .edit
                .lift
                .as_ref()
                .is_some_and(|lift| lift.page == page && lift.id == id)
        };
        // Redaction marks have no outline of their own; the selected one
        // gets its handles with it below.
        let selected = viewer.selected_annotation();
        for (page, _) in pages.iter() {
            let (Some(markup), Some(mapping)) = (viewer.markup.get(page), mapping_for(*page))
            else {
                continue;
            };
            for mark in &markup.annotations {
                let chosen =
                    selected.is_some_and(|(at, chosen)| at == *page && chosen.id == mark.id);
                if mark.kind == Kind::Redact && !chosen {
                    overlay::redaction_outline(&mut frame, mark, &mapping, viewer.device_scale);
                }
            }
        }
        if let Some((page, annotation)) = &preview
            && let Some(mapping) = mapping_for(*page)
            && !lifted(*page, &annotation.id)
        {
            let shown = colors::annotation(viewer.colors, annotation);
            overlay::paint(&mut frame, &shown, &mapping, viewer.device_scale);
        }
        for (page, _) in &pages {
            if let Some(typed) = viewer.typed_box(*page)
                && let Some(mapping) = mapping_for(*page)
            {
                let shown = colors::annotation(viewer.colors, typed.shown);
                if !typed.on_page {
                    overlay::text_box_border(&mut frame, &shown, &mapping);
                }
                overlay::selection_around(&mut frame, &shown, &mapping, viewer.device_scale);
            }
            if let Some(lift) = viewer.lift_images(*page)
                && let Some((text_box, _)) = &lift.text_box
                && let Some(mapping) = mapping_for(*page)
            {
                let shown = colors::annotation(viewer.colors, text_box);
                overlay::text_box_border(&mut frame, &shown, &mapping);
            }
        }
        if let Some((page, annotation)) = viewer.selected_annotation()
            && let Some(mapping) = mapping_for(page)
        {
            let shown = match &preview {
                Some((_, moved)) if moved.id == annotation.id => moved,
                _ => annotation,
            };
            if viewer.edit.text.is_none() && viewer.typed_box(page).is_none() {
                overlay::selection(&mut frame, shown, &mapping, viewer.device_scale);
            }
        }
        if let Some((page, area, handles)) = viewer.shown_area()
            && let Some(mapping) = mapping_for(page)
        {
            overlay::area(
                &mut frame,
                area,
                &mapping,
                accent,
                handles,
                viewer.device_scale,
            );
        }
        if let Some(radius) = self.eraser()
            && let Some(position) = cursor.position_over(*viewport)
        {
            let (x, y) = in_view(position, viewport);
            overlay::eraser(&mut frame, iced::Point::new(x, y), radius);
        }
        let geometry = frame.into_geometry();
        renderer.with_layer(*viewport, |renderer| {
            renderer.with_translation(iced::Vector::new(viewport.x, viewport.y), |renderer| {
                renderer.draw_geometry(geometry);
            });
        });
    }
}

impl<'a, Message: 'a> From<PageCanvas<'a, Message>> for Element<'a, Message> {
    fn from(canvas: PageCanvas<'a, Message>) -> Self {
        Element::new(canvas)
    }
}

/// The pointer over a handle that reshapes an annotation.
pub fn handle_interaction(handle: Handle) -> mouse::Interaction {
    match handle {
        Handle::Edge { x: 0, .. } => mouse::Interaction::ResizingVertically,
        Handle::Edge { y: 0, .. } => mouse::Interaction::ResizingHorizontally,
        Handle::Edge { x, y } if x == y => mouse::Interaction::ResizingDiagonallyDown,
        Handle::Edge { .. } => mouse::Interaction::ResizingDiagonallyUp,
        Handle::LineStart | Handle::LineEnd | Handle::Body => mouse::Interaction::Crosshair,
    }
}

fn whole_pixels(rect: Rectangle, viewport: &Rectangle, device_scale: f32) -> Rectangle {
    let first =
        |at: f32, origin: f32| ((at - origin) * device_scale - 0.01).ceil() / device_scale + origin;
    let last = |at: f32, origin: f32| {
        ((at - origin) * device_scale + 0.01).floor() / device_scale + origin
    };
    let (x, y) = (first(rect.x, viewport.x), first(rect.y, viewport.y));
    Rectangle {
        x,
        y,
        width: (last(rect.x + rect.width, viewport.x) - x).max(0.0),
        height: (last(rect.y + rect.height, viewport.y) - y).max(0.0),
    }
}

fn around(outer: Rectangle, inner: Rectangle) -> Vec<Rectangle> {
    let Some(inner) = inner.intersection(&outer) else {
        return vec![outer];
    };
    let (right, bottom) = (inner.x + inner.width, inner.y + inner.height);
    [
        Rectangle {
            height: inner.y - outer.y,
            ..outer
        },
        Rectangle {
            y: bottom,
            height: outer.y + outer.height - bottom,
            ..outer
        },
        Rectangle {
            width: inner.x - outer.x,
            y: inner.y,
            height: inner.height,
            ..outer
        },
        Rectangle {
            x: right,
            y: inner.y,
            width: outer.x + outer.width - right,
            height: inner.height,
        },
    ]
    .into_iter()
    .filter(|part| part.width > 0.0 && part.height > 0.0)
    .collect()
}

/// A page's rectangle, moved and sized to whole device pixels on screen:
/// its tiles are drawn pixel for pixel, so no edge falls between pixels
/// and lets the shadow behind the page show. The scrollable draws the
/// content moved by `viewport - bounds`, which the snapping must include.
fn snapped_page(
    bounds: Rectangle,
    viewport: &Rectangle,
    area: &Area,
    device_scale: f32,
) -> Rectangle {
    let device_scale = device_scale.max(0.01);
    let (shift_x, shift_y) = (viewport.x - bounds.x, viewport.y - bounds.y);
    let snap = |content: f32, shift: f32| {
        ((content - shift) * device_scale).round() / device_scale + shift
    };
    let x = snap(bounds.x + area.x, shift_x);
    let y = snap(bounds.y + area.y, shift_y);
    // As `visible_tiles` counts the page's pixels.
    let width = (area.width * device_scale - 0.01).ceil();
    let height = (area.height * device_scale - 0.01).ceil();
    Rectangle::new(
        iced::Point::new(x, y),
        Size::new(width / device_scale, height / device_scale),
    )
}

#[cfg(test)]
mod tests {
    use iced::keyboard::Modifiers;
    use iced::widget::{Id, scrollable};
    use iced::{Fill, Point, Task};
    use prev_pdf::page_colors::PageColors;

    use super::super::markup::Eraser;
    use super::super::viewer::editing::EditMessage;
    use super::super::viewer::test_support::line;
    use super::super::viewer::{Request, test_support};
    use super::*;
    use crate::stage::{Play, Stage, wheel};

    /// A document in a scrollable, as a window has it.
    struct Page {
        viewer: PdfViewer,
        id: Id,
    }

    impl Play for Page {
        type Message = PdfMessage;

        fn view(&self) -> Element<'_, PdfMessage> {
            scrollable(PageCanvas::new(&self.viewer, |message| message))
                .id(self.id.clone())
                .direction(scrollable::Direction::Both {
                    vertical: scrollable::Scrollbar::hidden(),
                    horizontal: scrollable::Scrollbar::hidden(),
                })
                .width(Fill)
                .height(Fill)
                .into()
        }

        fn update(&mut self, message: PdfMessage) -> Task<PdfMessage> {
            let task = self.viewer.update(message);
            let scrolls = self.viewer.take_requests().into_iter().map(|request| {
                let Request::ScrollTo { x, y } = request else {
                    return Task::none();
                };
                let to = scrollable::AbsoluteOffset {
                    x: Some(x),
                    y: Some(y),
                };
                iced::widget::operation::scroll_to(self.id.clone(), to)
            });
            Task::batch(std::iter::once(task).chain(scrolls))
        }
    }

    /// Two letter pages at three times their size, scrolled into the
    /// first, with the pointer over it.
    fn stage(dir: &tempfile::TempDir) -> Stage<Page> {
        let path = dir.path().join("pages.pdf");
        std::fs::write(&path, test_support::blank_pdf()).unwrap();
        let page = Page {
            viewer: test_support::open(&path),
            id: Id::unique(),
        };
        let mut stage = Stage::new(page, Size::new(600.0, 400.0));
        let zoom = stage.play.update(PdfMessage::Zoom(Zoom::To(3.0)));
        stage.run(vec![zoom]);
        let scroll = stage.play.update(PdfMessage::ScrollBy {
            dx: 200.0,
            dy: 300.0,
        });
        stage.run(vec![scroll]);
        stage.point_at(300.0, 200.0);
        stage
    }

    /// The place of the document under `x`, `y` of the window.
    fn under(stage: &Stage<Page>, x: f32, y: f32) -> Point {
        let viewer = &stage.play.viewer;
        let (_, point) = viewer
            .layout
            .hit(viewer.view.x + x, viewer.view.y + y)
            .expect("over a page");
        Point::new(point.x, point.y)
    }

    fn corner(stage: &Stage<Page>) -> (f32, f32) {
        (stage.play.viewer.view.x, stage.play.viewer.view.y)
    }

    #[test]
    fn a_dragged_page_stays_under_the_pointer() {
        let dir = tempfile::tempdir().unwrap();
        let mut stage = stage(&dir);
        let grabbed = under(&stage, 300.0, 200.0);
        stage.hold(Modifiers::COMMAND);
        stage.press();
        // The first move is as long as any other. The last ones come
        // together, as on a busy computer.
        for (x, y) in [(280.0, 150.0), (281.0, 150.0), (350.0, 220.0)] {
            stage.point_at(x, y);
            assert_eq!(under(&stage, x, y), grabbed);
        }
        let moves = vec![stage.to(340.0, 210.0), stage.to(320.0, 180.0)];
        stage.send(moves);
        assert_eq!(under(&stage, 320.0, 180.0), grabbed);
        // Resting fingers neither scroll nor zoom.
        let before = corner(&stage);
        stage.send(vec![wheel(0.0, -30.0)]);
        assert_eq!(corner(&stage), before);
        // The key let go first does not end the drag; the button does.
        stage.hold(Modifiers::empty());
        stage.point_at(310.0, 170.0);
        assert_eq!(under(&stage, 310.0, 170.0), grabbed);
        stage.release();
        let after = corner(&stage);
        stage.point_at(200.0, 100.0);
        assert_eq!(corner(&stage), after);
        assert!(!stage.play.viewer.panning());
    }

    #[test]
    fn a_page_dragged_past_its_edge_comes_back_with_the_pointer() {
        let dir = tempfile::tempdir().unwrap();
        let mut stage = stage(&dir);
        let grabbed = under(&stage, 300.0, 200.0);
        stage.hold(Modifiers::COMMAND);
        stage.press();
        // Farther than there is to scroll, and out of the window.
        stage.point_at(5000.0, 5000.0);
        assert_eq!(corner(&stage), (0.0, 0.0));
        stage.point_at(290.0, 190.0);
        assert_eq!(under(&stage, 290.0, 190.0), grabbed);
    }

    #[test]
    fn a_quick_click_leaves_no_drag_behind() {
        use iced::mouse::{Button, Event as Mouse};
        let dir = tempfile::tempdir().unwrap();
        let mut stage = stage(&dir);
        stage.hold(Modifiers::COMMAND);
        // Both before the window has answered either.
        stage.send(vec![
            Event::Mouse(Mouse::ButtonPressed(Button::Left)),
            Event::Mouse(Mouse::ButtonReleased(Button::Left)),
        ]);
        let before = corner(&stage);
        stage.point_at(200.0, 100.0);
        assert_eq!(corner(&stage), before);
        assert!(!stage.play.viewer.panning());
    }

    #[test]
    fn a_pinch_zooms_around_the_pointer() {
        let dir = tempfile::tempdir().unwrap();
        let mut stage = stage(&dir);
        let zoom = stage.play.viewer.layout.zoom;
        let pointed = under(&stage, 300.0, 200.0);
        stage.send(vec![pinch::event(1.5)]);
        let zoomed = stage.play.viewer.layout.zoom;
        assert!((zoomed / zoom - 1.5).abs() < 0.001);
        let still = under(&stage, 300.0, 200.0);
        assert!((still.x - pointed.x).abs() < 0.5 && (still.y - pointed.y).abs() < 0.5);
        // It stops where the other ways to zoom do.
        for _ in 0..20 {
            stage.send(vec![pinch::event(2.0)]);
        }
        let most = stage.play.viewer.layout.zoom;
        let zoom_in = stage.play.update(PdfMessage::Zoom(Zoom::In));
        stage.run(vec![zoom_in]);
        assert_eq!(stage.play.viewer.layout.zoom, most);
    }

    /// The pages at their own size, one over the other, with a line drawn
    /// across each near the edge between them, and an eraser in hand.
    fn drawn(dir: &tempfile::TempDir, eraser: Eraser) -> Stage<Page> {
        let mut stage = stage(dir);
        let viewer = &mut stage.play.viewer;
        test_support::draw(viewer, 0, vec![line(740.0), line(700.0)]);
        test_support::draw(viewer, 1, vec![line(40.0)]);
        send(&mut stage, PdfMessage::Zoom(Zoom::To(1.0)));
        let bottom = stage.play.viewer.layout.page_area(0).unwrap().bottom();
        let dy = bottom - 200.0 - corner(&stage).1;
        send(&mut stage, PdfMessage::ScrollBy { dx: 0.0, dy });
        let tool = EditMessage::SetTool(Tool::Eraser(eraser));
        send(&mut stage, PdfMessage::Editing(tool));
        stage
    }

    fn send(stage: &mut Stage<Page>, message: PdfMessage) {
        let task = stage.play.update(message);
        stage.run(vec![task]);
    }

    /// Moves the pointer to a place on a page.
    fn go(stage: &mut Stage<Page>, page: usize, x: f32, y: f32) {
        let viewer = &stage.play.viewer;
        let place = viewer
            .layout
            .to_document(page, prev_pdf::geometry::Point::new(x, y));
        let (x, y) = place.expect("on the page");
        stage.point_at(x - viewer.view.x, y - viewer.view.y);
    }

    #[test]
    fn text_keeps_its_size_while_its_box_is_resized() {
        use prev_pdf::annotation::{Align, Rgb};
        use prev_pdf::geometry::Rect;

        for (align, fill) in [
            (Align::Left, None),
            (Align::Left, Some(Rgb::new(1.0, 1.0, 0.6))),
            (Align::Center, Some(Rgb::new(1.0, 1.0, 0.6))),
            (Align::Right, None),
        ] {
            let dir = tempfile::tempdir().unwrap();
            let mut stage = stage(&dir);
            let rect = Rect::new(90.0, 120.0, 180.0, 160.0);
            let mut text = Annotation::new("box", Kind::FreeText, rect);
            text.contents = "Stay".into();
            text.style.align = align;
            text.style.color = fill;
            text.style.line_width = 2.0;
            text.style.text_color = Rgb::new(1.0, 0.0, 0.0);
            test_support::add(&mut stage.play.viewer, 0, text);
            let id = stage.play.viewer.markup[&0].annotations[0].id.clone();
            stage.play.viewer.edit.selected = Some((0, id));
            send(&mut stage, PdfMessage::Zoom(Zoom::To(1.0)));
            let (x, y) = corner(&stage);
            send(&mut stage, PdfMessage::ScrollBy { dx: -x, dy: -y });

            let text_of = |stage: &mut Stage<Page>, rect: Rect, name: &str| {
                let picture = stage.picture(&Theme::Light, 1.0);
                if let Some(folder) = std::env::var_os("PREV_PICTURES") {
                    let name = format!("{align:?}-{}-{name}.png", fill.is_some());
                    let file = std::path::Path::new(&folder).join(name);
                    picture.save(file).unwrap();
                }
                let viewer = &stage.play.viewer;
                let at = |x, y| {
                    let point = prev_pdf::geometry::Point::new(x, y);
                    let (x, y) = viewer.layout.to_document(0, point).unwrap();
                    (x - viewer.view.x, y - viewer.view.y)
                };
                let (from, to) = (
                    at(rect.x0 + 4.0, rect.y0 + 4.0),
                    at(rect.x1 - 4.0, rect.y1 - 4.0),
                );
                let red = picture.enumerate_pixels().filter(|(x, y, pixel)| {
                    let (x, y) = (*x as f32, *y as f32);
                    let inside = x > from.0 && x < to.0 && y > from.1 && y < to.1;
                    inside && pixel[0] > 200 && pixel[1] < 90 && pixel[2] < 90
                });
                let (mut xs, mut ys): (Vec<u32>, Vec<u32>) = red.map(|(x, y, _)| (x, y)).unzip();
                xs.sort_unstable();
                ys.sort_unstable();
                (xs[xs.len() - 1] - xs[0], ys[ys.len() - 1] - ys[0], ys[0])
            };

            // Smoothed edges may fall a pixel apart.
            let alike = |a: (u32, u32, u32), b: (u32, u32, u32)| {
                a.0.abs_diff(b.0) <= 1 && a.1.abs_diff(b.1) <= 1 && a.2.abs_diff(b.2) <= 1
            };
            let before = text_of(&mut stage, rect, "before");
            go(&mut stage, 0, 180.0, 140.0);
            stage.press();
            go(&mut stage, 0, 190.0, 140.0);
            for (step, x) in [(0, 190.0), (1, 240.0), (2, 150.0)] {
                let viewer = &mut stage.play.viewer;
                let to = prev_pdf::geometry::Point::new(x, 140.0);
                let (x1, y1) = viewer.layout.to_document(0, to).unwrap();
                let late = viewer.update(PdfMessage::Drag { x: x1, y: y1 });
                let wide = Rect { x1: x, ..rect };
                let during = text_of(&mut stage, wide, &format!("{step}-during"));
                assert!(
                    alike(during, before),
                    "{align:?}, {fill:?}, to {x}: {during:?}, {before:?}"
                );
                stage.run(vec![late]);
                let drafted = text_of(&mut stage, wide, &format!("{step}-drafted"));
                assert!(
                    alike(drafted, before),
                    "{align:?}, {fill:?}, drafted at {x}"
                );
            }
        }
    }

    #[test]
    fn a_circle_eraser_cuts_ink_as_it_goes() {
        let dir = tempfile::tempdir().unwrap();
        let mut stage = drawn(&dir, Eraser::Circle(18));
        let ink = |stage: &Stage<Page>, page| test_support::ink(&stage.play.viewer, page);
        let before = (ink(&stage, 0), ink(&stage, 1));
        go(&mut stage, 0, 200.0, 760.0);
        // Moving without the button does nothing.
        go(&mut stage, 0, 200.0, 740.0);
        assert_eq!(ink(&stage, 0), before.0);
        go(&mut stage, 0, 200.0, 760.0);
        stage.press();
        // One long move up, over the line nearest and not the other.
        go(&mut stage, 0, 200.0, 720.0);
        let cut = ink(&stage, 0);
        assert_eq!(cut[0].len(), 3, "in two while the button is held");
        // 18 pixels across at 96 pixels an inch, and the line's own width.
        let reach = 18.0 / 2.0 * 0.75 + 1.0;
        assert!((cut[0][0][1].x - (200.0 - reach)).abs() < 0.01);
        assert!((cut[0][1][0].x - (200.0 + reach)).abs() < 0.01);
        // And over the next page, in the same swipe.
        go(&mut stage, 1, 200.0, 60.0);
        assert_eq!(ink(&stage, 1)[0].len(), 2);
        stage.release();
        let after = (ink(&stage, 0), ink(&stage, 1));
        go(&mut stage, 1, 150.0, 20.0);
        assert_eq!(ink(&stage, 1), after.1, "the button is up");
        // One step of Undo takes it all back, and Redo does it again.
        for _ in 0..2 {
            send(&mut stage, PdfMessage::Editing(EditMessage::Undo));
            assert_eq!((ink(&stage, 0), ink(&stage, 1)), before);
            send(&mut stage, PdfMessage::Editing(EditMessage::Redo));
            assert_eq!((ink(&stage, 0), ink(&stage, 1)), after);
        }
        // A swipe that meets no ink is no step.
        go(&mut stage, 1, 200.0, 100.0);
        stage.press();
        go(&mut stage, 1, 200.0, 150.0);
        stage.release();
        send(&mut stage, PdfMessage::Editing(EditMessage::Undo));
        assert_eq!((ink(&stage, 0), ink(&stage, 1)), before);
    }

    #[test]
    fn a_stroke_eraser_takes_whole_strokes() {
        let dir = tempfile::tempdir().unwrap();
        let mut stage = drawn(&dir, Eraser::Stroke);
        go(&mut stage, 0, 200.0, 760.0);
        stage.press();
        go(&mut stage, 0, 200.0, 720.0);
        stage.release();
        assert_eq!(
            test_support::ink(&stage.play.viewer, 0),
            [[line(700.0)]],
            "the stroke touched, of the two drawn together"
        );
        go(&mut stage, 1, 200.0, 40.0);
        stage.press();
        stage.release();
        assert!(test_support::ink(&stage.play.viewer, 1).is_empty());
    }

    #[test]
    fn undo_while_erasing_takes_the_swipe_back() {
        let dir = tempfile::tempdir().unwrap();
        let mut stage = drawn(&dir, Eraser::Circle(36));
        let before = test_support::ink(&stage.play.viewer, 0);
        go(&mut stage, 0, 200.0, 740.0);
        stage.press();
        go(&mut stage, 0, 250.0, 740.0);
        assert_ne!(test_support::ink(&stage.play.viewer, 0), before);
        assert!(stage.play.viewer.can_undo());
        send(&mut stage, PdfMessage::Editing(EditMessage::Undo));
        assert_eq!(test_support::ink(&stage.play.viewer, 0), before);
        // The rest of the way erases nothing more.
        go(&mut stage, 0, 150.0, 740.0);
        stage.release();
        assert_eq!(test_support::ink(&stage.play.viewer, 0), before);
        // Before the document thread has answered at all, too.
        let viewer = &mut stage.play.viewer;
        let (x, y) = viewer
            .layout
            .to_document(0, prev_pdf::geometry::Point::new(200.0, 740.0))
            .unwrap();
        let tasks = vec![
            viewer.update(PdfMessage::Press { x, y, clicks: 1 }),
            viewer.update(PdfMessage::Release { x, y }),
            viewer.update(PdfMessage::Editing(EditMessage::Undo)),
        ];
        stage.run(tasks);
        assert_eq!(test_support::ink(&stage.play.viewer, 0), before);
        assert_eq!(test_support::ink(&stage.play.viewer, 1).len(), 1);
    }

    #[test]
    fn the_erasers_circle_shows_on_any_page_at_any_zoom() {
        let dir = tempfile::tempdir().unwrap();
        let mut stage = drawn(&dir, Eraser::Circle(72));
        for zoom in [1.0, 2.5] {
            send(&mut stage, PdfMessage::Zoom(Zoom::To(zoom)));
            stage.point_at(300.0, 200.0);
            let picture = stage.picture(&Theme::Light, 1.0);
            let ring = |x: u32| {
                let row = (x - 4..x + 4).map(|x| picture.get_pixel(x, 200).0[0]);
                (row.clone().min().unwrap(), row.max().unwrap())
            };
            for x in [300 - 36, 300 + 36] {
                let (dark, light) = ring(x);
                assert!(dark < 100 && light > 240, "{dark} to {light} at {zoom}");
            }
        }
    }

    #[test]
    fn pages_change_their_colors_and_back() {
        let dir = tempfile::tempdir().unwrap();
        let mut stage = drawn(&dir, Eraser::Stroke);
        send(
            &mut stage,
            PdfMessage::Editing(EditMessage::SetTool(Tool::Select)),
        );
        let picture = |stage: &mut Stage<Page>| stage.picture(&Theme::Light, 1.0);
        let own = picture(&mut stage);
        let show = |stage: &mut Stage<Page>, colors| {
            let task = stage.play.viewer.show_in(colors);
            stage.run(vec![task]);
        };
        show(&mut stage, PageColors::Dark);
        let dark = picture(&mut stage);
        let mut pages = 0;
        for (own, dark) in own.pixels().zip(dark.pixels()) {
            if own.0 == [255; 4] {
                pages += 1;
                assert!(dark.0[0] < 48, "{dark:?}");
            }
        }
        assert!(pages > 10_000, "{pages}");
        show(&mut stage, PageColors::Original);
        assert_eq!(picture(&mut stage), own);
    }
}
