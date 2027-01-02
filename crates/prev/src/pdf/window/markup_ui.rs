//! The markup toolbar and its menus, text and form editors over the page,
//! the notes sidebar, and the signature library and its dialog.

use std::sync::{Arc, OnceLock, PoisonError};

use crate::ui::dir::{column, row};
use crate::{column, row};
use iced::alignment::Horizontal;
use iced::widget::image::Handle as ImageHandle;
use iced::widget::{container, image, pin, space, stack, text, text_editor, text_input};
use iced::{Center, Color, Element, Fill, Length, Task, Theme};
use prev_pdf::annotation::{Align, Annotation, FieldKind, Font, Kind, Rgb, TextMarkup};
use prev_pdf::engine::Bitmap;
use prev_pdf::rich::RunChange;
use prev_store::signatures::{Signature, SignatureStore};

use super::{Bar, Message, PdfWindow, Sidebar, State};
use crate::dialog;
use crate::i18n::Describe;
use crate::icons;
use crate::image::editor::spawn;
use crate::pdf::colors;
use crate::pdf::drag_select::drag_select;
use crate::pdf::layout;
use crate::pdf::markup::{Eraser, Shape, Tool};
use crate::pdf::signature;
use crate::pdf::signature_pad::signature_pad;
use crate::pdf::viewer::PdfMessage;
use crate::pdf::viewer::PdfViewer;
use crate::pdf::viewer::editing::{EditMessage, StyleChange, text_border};
use crate::ui::button::{self, Kind as ButtonKind};
use crate::ui::component::{self, Backdrop};
use crate::ui::dropdown::{self, Entry, Segment, Swatch};
use crate::ui::{self, Icon, Scheme, Type, icon, shape, style};

pub(super) type Slot<'a> = (Element<'a, Message>, f32, Option<u8>, bool);

/// Where the redaction tools are among the markup bar's slots.
const REDACT_SLOT: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    Pages,
    More,
    Export,
    Eraser,
    Colors,
    Shapes,
    Highlight,
    Signatures,
    LineStyle,
    LineColor,
    FillColor,
    TextStyle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignatureTab {
    Draw,
    Type,
    Image,
}

#[derive(Debug, Clone)]
pub struct LoadedSignature {
    pub signature: Signature,
    pub bitmap: Arc<Bitmap>,
    pub handle: ImageHandle,
}

pub struct SignatureDialog {
    tab: SignatureTab,
    strokes: Vec<Vec<(f32, f32)>>,
    typed: String,
    /// An imported image, already turned into a transparent PNG.
    image: Option<(Vec<u8>, ImageHandle)>,
    description: String,
    error: Option<String>,
    saving: bool,
    /// Pen width in pad pixels, for drawn signatures.
    pen_width: f32,
    /// Ink for drawn and typed signatures.
    ink: [u8; 3],
    /// Labels the dialog lends to widgets that borrow their text.
    text: DialogText,
}

/// The dialog's text that widgets borrow rather than own, looked up when
/// the dialog opens.
struct DialogText {
    draw: String,
    type_: String,
    image: String,
    your_name: String,
    description: String,
}

impl DialogText {
    fn new() -> Self {
        Self {
            draw: crate::fl!("signature-tab-draw"),
            type_: crate::fl!("signature-tab-type"),
            image: crate::fl!("signature-tab-image"),
            your_name: crate::fl!("signature-your-name"),
            description: crate::fl!("signature-description"),
        }
    }
}

pub(super) const MARKUP_BAR_HEIGHT: f32 = 48.0;

const PAD: iced::Size = iced::Size::new(460.0, 170.0);

/// Preview's markup colors.
const SWATCHES: [(Rgb, &str); 10] = [
    (Rgb::new(0.0, 0.0, 0.0), "Black"),
    (Rgb::new(0.5, 0.5, 0.5), "Gray"),
    (Rgb::new(1.0, 1.0, 1.0), "White"),
    (Rgb::new(0.93, 0.16, 0.14), "Red"),
    (Rgb::new(1.0, 0.55, 0.0), "Orange"),
    (Rgb::new(1.0, 0.86, 0.2), "Yellow"),
    (Rgb::new(0.2, 0.7, 0.3), "Green"),
    (Rgb::new(0.1, 0.45, 0.95), "Blue"),
    (Rgb::new(0.55, 0.3, 0.85), "Purple"),
    (Rgb::new(1.0, 0.4, 0.7), "Pink"),
];

const HIGHLIGHT_COLORS: [(Rgb, &str); 5] = [
    (Rgb::new(1.0, 0.86, 0.2), "Yellow"),
    (Rgb::new(0.45, 0.9, 0.35), "Green"),
    (Rgb::new(0.4, 0.75, 1.0), "Blue"),
    (Rgb::new(1.0, 0.5, 0.75), "Pink"),
    (Rgb::new(0.75, 0.55, 1.0), "Purple"),
];

const LINE_WIDTHS: [f32; 6] = [0.5, 1.0, 2.0, 3.0, 5.0, 8.0];
const FONT_SIZES: [f32; 7] = [9.0, 10.0, 12.0, 14.0, 18.0, 24.0, 36.0];

fn to_color(rgb: Rgb) -> Color {
    Color::from_rgb(rgb.red, rgb.green, rgb.blue)
}

fn shape_icon(shape: Shape) -> Icon {
    match shape {
        Shape::Rectangle => Icon::Rectangle,
        Shape::RoundedRectangle => Icon::RoundedCorner,
        Shape::Oval => Icon::Circle,
        Shape::Line => Icon::HorizontalRule,
        Shape::Arrow => Icon::ArrowRightAlt,
        Shape::Star => Icon::Star,
        Shape::Polygon => Icon::Hexagon,
        Shape::SpeechBubble => Icon::ChatBubble,
        Shape::Loupe => Icon::Loupe,
        Shape::Mask => Icon::Vignette,
    }
}

fn markup_label(style: TextMarkup) -> (String, Icon) {
    let label = match style {
        TextMarkup::Highlight => crate::fl!("markup-style-highlight"),
        TextMarkup::Underline => crate::fl!("markup-style-underline"),
        TextMarkup::StrikeOut => crate::fl!("markup-style-strikethrough"),
        TextMarkup::Squiggly => crate::fl!("markup-style-squiggly"),
    };
    (label, markup_icon(style))
}

fn markup_icon(style: TextMarkup) -> Icon {
    match style {
        TextMarkup::Highlight => Icon::InkHighlighter,
        TextMarkup::Underline | TextMarkup::Squiggly => Icon::FormatUnderlined,
        TextMarkup::StrikeOut => Icon::FormatStrikethrough,
    }
}

/// A menu's color swatch; `None` stands for no color.
fn swatch(color: Option<Rgb>, selected: bool, message: Message) -> Swatch<Message> {
    Swatch {
        color: color.map(to_color),
        selected,
        message,
    }
}

/// Room between the editor's frame and its text, in pixels: more than the
/// frame is wide, so the frame stays clear of the text.
const EDITOR_PAD: f32 = 3.0;

/// The spacing of a text box's lines, in sizes, as the page has them.
const LINE_HEIGHT: f32 = 1.2;

/// The font the page draws a text box in, or its like in the system where PDFium has none of its own.
fn page_face(font: Font) -> iced::Font {
    static OWN: OnceLock<bool> = OnceLock::new();
    let own = *OWN.get_or_init(|| {
        let Some(faces) = prev_pdf::page_fonts::faces() else {
            return false;
        };
        let fonts = iced::advanced::graphics::text::font_system();
        let mut fonts = fonts.write().unwrap_or_else(PoisonError::into_inner);
        for face in faces {
            fonts.load_font(face.into());
        }
        true
    });
    iced::Font::with_name(match font {
        _ if own => prev_pdf::page_fonts::family(font),
        Font::Helvetica => "Arial",
        Font::Times => "Times New Roman",
        Font::Courier => "Courier New",
    })
}

/// The swatch that takes text's own color away, dimmed without a message.
fn reset_swatch<'a>(message: Option<Message>) -> Element<'a, Message> {
    let ring = container(space().width(20).height(20)).style(|theme: &Theme| {
        iced::widget::container::Style {
            border: iced::Border {
                color: Scheme::of(theme).outline_variant,
                width: 1.0,
                radius: shape::FULL.into(),
            },
            ..Default::default()
        }
    });
    let cross = container(icon::icon(Icon::Close, 16)).center(20);
    button::custom(ButtonKind::Standard, stack![ring, cross])
        .size(button::Size::ExtraSmall)
        .unpadded()
        .width(component::SWATCH_WIDTH)
        .on_press_maybe(message)
        .into()
}

/// The height of the bar over a text box being typed in.
const TEXT_RUN_BAR_HEIGHT: f32 = 40.0;

/// Bold, italic and colors for the selected text of the box being typed
/// in; a swatch without a color gives the text back the box's own, if it
/// is `colored` otherwise.
pub(super) fn text_run_tools<'a>(colored: bool) -> Element<'a, Message> {
    let change = |change| edit(EditMessage::TextRun(change));
    // Tooltips go above: below, they would cover the text.
    let tool = |glyph, label, message| {
        component::tip_above(ui::icon_button(glyph).on_press(message), label)
    };
    let mut bar = row![
        tool(
            Icon::FormatBold,
            crate::fl!("markup-text-bold"),
            change(RunChange::Bold)
        ),
        tool(
            Icon::FormatItalic,
            crate::fl!("markup-text-italic"),
            change(RunChange::Italic)
        ),
        component::toolbar_divider(),
        component::tip_above(
            reset_swatch(colored.then(|| change(RunChange::Color(None)))),
            crate::fl!("markup-text-box-color"),
        ),
    ]
    .spacing(2)
    .align_y(Center);
    for (color, _) in SWATCHES.iter().take(8) {
        bar = bar.push(component::swatch(
            Some(to_color(*color)),
            false,
            change(RunChange::Color(Some(*color))),
        ));
    }
    bar.into()
}

fn text_run_bar<'a>(colored: bool) -> Element<'a, Message> {
    let bar = container(text_run_tools(colored))
        .height(TEXT_RUN_BAR_HEIGHT)
        .padding([0, 4])
        .align_y(Center)
        .style(|theme: &Theme| {
            let scheme = Scheme::of(theme);
            iced::widget::container::Style {
                background: Some(scheme.chrome.into()),
                border: iced::border::rounded(shape::LARGE),
                shadow: crate::ui::elevation::shadow(&scheme, 2),
                ..Default::default()
            }
        });
    // A press between its buttons is not one on the page, which would end
    // the typing.
    iced::widget::mouse_area(bar)
        .on_press(Message::KeepTyping)
        .interaction(iced::mouse::Interaction::Idle)
        .into()
}

fn edit(message: EditMessage) -> Message {
    Message::Edit(message)
}

impl PdfWindow {
    pub(super) fn markup_update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::ToggleMarkupBar => {
                self.markup_bar = !self.markup_bar;
                self.menu = None;
                if self.markup_bar {
                    let signatures = if self.signatures.is_empty() {
                        load_signatures()
                    } else {
                        Task::none()
                    };
                    // The bar offers to apply redaction marks.
                    return Task::batch([signatures, self.load_notes()]);
                }
                if self.touch.is_some() {
                    return self.end_editing();
                }
                self.viewer_update(PdfMessage::Editing(EditMessage::SetTool(Tool::Select)))
            }
            Message::Menu(menu) => {
                self.menu = if self.menu == menu { None } else { menu };
                if self.menu == Some(Menu::Signatures) {
                    return load_signatures();
                }
                Task::none()
            }
            Message::Edit(message) => {
                // Choosing from a menu closes it, except for styles, which
                // stay open to try a few.
                if matches!(
                    message,
                    EditMessage::SetTool(_) | EditMessage::Delete | EditMessage::PlaceStamp { .. }
                ) {
                    self.menu = None;
                    self.overflow = None;
                }
                self.viewer_update(PdfMessage::Editing(message))
            }
            Message::KeepTyping => iced::widget::operation::focus(self.text_editor_id.clone()),
            Message::NotesLoaded(notes) => {
                self.notes = notes;
                Task::none()
            }
            Message::ShowAnnotation(page, id) => {
                let State::Ready(viewer) = &mut self.state else {
                    return Task::none();
                };
                let point = viewer.annotation(page, &id).map(|annotation| {
                    prev_pdf::geometry::Point::new(0.0, (annotation.rect.y0 - 72.0).max(0.0))
                });
                viewer.edit.selected = Some((page, id));
                let shown = self.viewer_update(PdfMessage::GoTo { page, point });
                Task::batch([shown, self.offer_editing()])
            }
            Message::SignaturesLoaded(signatures) => {
                self.signatures = signatures;
                Task::none()
            }
            Message::PlaceSignature(index) => {
                let Some(loaded) = self.signatures.get(index) else {
                    return Task::none();
                };
                let image = Arc::clone(&loaded.bitmap);
                self.menu = None;
                self.viewer_update(PdfMessage::Editing(EditMessage::PlaceStamp {
                    image,
                    // Saved in the file, so it stays in English.
                    subject: "Signature".into(),
                }))
            }
            Message::RemoveSignature(index) => {
                let Some(loaded) = self.signatures.get(index).cloned() else {
                    return Task::none();
                };
                Task::perform(
                    spawn(move || {
                        let store = SignatureStore::default_location()
                            .ok_or_else(|| crate::fl!("signature-no-data-folder"))?;
                        store
                            .remove(&loaded.signature)
                            .map_err(|error| error.to_string())
                    }),
                    |result| {
                        Message::SignatureSaved(
                            result
                                .unwrap_or_else(|_| Err(crate::fl!("signature-removing-stopped"))),
                        )
                    },
                )
            }
            Message::NewSignature => {
                self.menu = None;
                self.signature_dialog = Some(SignatureDialog {
                    tab: SignatureTab::Draw,
                    strokes: Vec::new(),
                    typed: String::new(),
                    image: None,
                    description: String::new(),
                    error: None,
                    saving: false,
                    pen_width: signature::PEN_WIDTH,
                    ink: signature::INK,
                    text: DialogText::new(),
                });
                Task::none()
            }
            Message::SignatureTab(tab) => {
                if let Some(dialog) = self.signature_dialog.as_mut() {
                    dialog.tab = tab;
                    dialog.error = None;
                }
                Task::none()
            }
            Message::SignatureStroke(stroke) => {
                if let Some(dialog) = self.signature_dialog.as_mut() {
                    dialog.strokes.push(stroke);
                }
                Task::none()
            }
            Message::ClearSignature => {
                if let Some(dialog) = self.signature_dialog.as_mut() {
                    match dialog.tab {
                        SignatureTab::Draw => dialog.strokes.clear(),
                        SignatureTab::Type => dialog.typed.clear(),
                        SignatureTab::Image => dialog.image = None,
                    }
                }
                Task::none()
            }
            Message::SignatureText(text) => {
                if let Some(dialog) = self.signature_dialog.as_mut() {
                    dialog.typed = text;
                }
                Task::none()
            }
            Message::SignaturePenWidth(width) => {
                if let Some(dialog) = self.signature_dialog.as_mut() {
                    dialog.pen_width = width;
                }
                Task::none()
            }
            Message::SignatureInk(ink) => {
                if let Some(dialog) = self.signature_dialog.as_mut() {
                    dialog.ink = ink;
                }
                Task::none()
            }
            Message::SignatureDescription(text) => {
                if let Some(dialog) = self.signature_dialog.as_mut() {
                    dialog.description = text;
                }
                Task::none()
            }
            Message::ChooseSignatureImage => {
                Task::perform(dialog::open_files(), Message::SignatureImageChosen)
            }
            Message::SignatureImageChosen(result) => {
                match result {
                    Ok(paths) => {
                        let Some(path) = paths.into_iter().next() else {
                            return Task::none();
                        };
                        Task::perform(
                            spawn(move || {
                                let format = match crate::filetype::detect_path(&path) {
                                    Ok(Some(crate::filetype::FileKind::Image(format))) => format,
                                    _ => return Err(crate::fl!("signature-not-an-image")),
                                };
                                let decoded = prev_image::decode::decode_file(&path, format)
                                    .map_err(|error| error.describe())?;
                                let frame = decoded
                                    .frames
                                    .into_iter()
                                    .next()
                                    .ok_or_else(|| crate::fl!("signature-no-frames"))?;
                                let bitmap = Bitmap {
                                    width: frame.width,
                                    height: frame.height,
                                    pixels: frame.pixels.to_vec(),
                                };
                                signature::from_image(&bitmap)
                                    .ok_or_else(|| crate::fl!("signature-not-found"))
                            }),
                            |result| {
                                Message::SignatureImageMade(result.unwrap_or_else(|_| {
                                    Err(crate::fl!("signature-reading-stopped"))
                                }))
                            },
                        )
                    }
                    Err(error) => {
                        if let Some(dialog) = self.signature_dialog.as_mut() {
                            dialog.error = Some(error);
                        }
                        Task::none()
                    }
                }
            }
            Message::SignatureImageMade(result) => {
                if let Some(dialog) = self.signature_dialog.as_mut() {
                    match result {
                        Ok(png) => {
                            let handle = ImageHandle::from_bytes(png.clone());
                            dialog.image = Some((png, handle));
                            dialog.error = None;
                        }
                        Err(error) => dialog.error = Some(error),
                    }
                }
                Task::none()
            }
            Message::SaveSignature => {
                let Some(dialog) = self.signature_dialog.as_mut() else {
                    return Task::none();
                };
                let png = match dialog.tab {
                    SignatureTab::Draw => {
                        signature::from_strokes(&dialog.strokes, dialog.pen_width, dialog.ink)
                    }
                    SignatureTab::Type => signature::from_text(&dialog.typed, dialog.ink),
                    SignatureTab::Image => dialog.image.as_ref().map(|(png, _)| png.clone()),
                };
                let Some(png) = png else {
                    dialog.error = Some(crate::fl!("signature-sign-first"));
                    return Task::none();
                };
                let description = match dialog.description.trim() {
                    "" if dialog.tab == SignatureTab::Type => dialog.typed.trim().to_owned(),
                    "" => {
                        let number = self.signatures.len() + 1;
                        crate::fl!("signature-default-name", number = number)
                    }
                    description => description.to_owned(),
                };
                dialog.saving = true;
                Task::perform(
                    spawn(move || {
                        let store = SignatureStore::default_location()
                            .ok_or_else(|| crate::fl!("signature-no-data-folder"))?;
                        store
                            .add(&description, &png)
                            .map(|_| ())
                            .map_err(|error| error.to_string())
                    }),
                    |result| {
                        Message::SignatureSaved(
                            result.unwrap_or_else(|_| Err(crate::fl!("signature-saving-stopped"))),
                        )
                    },
                )
            }
            Message::SignatureSaved(result) => {
                match result {
                    Ok(()) => {
                        let placing = self.signature_dialog.take().is_some();
                        let reload = load_signatures();
                        if placing {
                            // Show the library with the new signature to place.
                            self.markup_bar = true;
                            self.menu = Some(Menu::Signatures);
                        }
                        return reload;
                    }
                    Err(error) => match self.signature_dialog.as_mut() {
                        Some(dialog) => {
                            dialog.saving = false;
                            dialog.error = Some(error);
                        }
                        None => {
                            self.notice = Some(crate::fl!("signature-change-failed", error = error))
                        }
                    },
                }
                Task::none()
            }
            Message::CancelSignature => {
                self.signature_dialog = None;
                Task::none()
            }
            _ => Task::none(),
        }
    }

    /// Reloads the notes sidebar when it shows.
    pub(super) fn load_notes(&self) -> Task<Message> {
        let State::Ready(viewer) = &self.state else {
            return Task::none();
        };
        // Listing every page's annotations can be slow, so only while
        // something shows them: the notes sidebar, or the markup bar with
        // its count of redaction marks.
        if self.sidebar != Some(Sidebar::Notes) && !self.markup_bar {
            return Task::none();
        }
        let receiver = viewer.handle.all_annotations();
        Task::perform(receiver, |result| {
            Message::NotesLoaded(result.ok().and_then(Result::ok).unwrap_or_default())
        })
    }

    pub(super) fn markup_toolbar<'a>(&'a self, viewer: &'a PdfViewer) -> Element<'a, Message> {
        component::secondary_toolbar(
            iced::widget::responsive(move |size| self.markup_bar_at(viewer, size.width)),
            MARKUP_BAR_HEIGHT,
        )
    }

    /// The markup bar's groups, the last of them on its right: each with its width,
    /// when it moves into "More", and whether a divider goes before it.
    pub(super) fn markup_slots<'a>(&'a self, viewer: &'a PdfViewer) -> Vec<Slot<'a>> {
        let tool = viewer.edit.tool;
        let tool_button = |glyph: Icon, label: String, this: Tool| {
            component::toggle_tool(glyph, label, tool == this, edit(EditMessage::SetTool(this)))
        };
        let menu_button = |glyph: Icon,
                           label: String,
                           menu: Menu,
                           selected: bool,
                           entries: Vec<Entry<Message>>| {
            let dropdown = dropdown::icon_menu(glyph, entries)
                .size(button::Size::Small)
                .selected(selected)
                .tip(label)
                .open(self.menu == Some(menu), move |open| {
                    Message::Menu(open.then_some(menu))
                });
            Element::from(if menu == Menu::Signatures {
                // Signatures take the width they are given, and none is
                // the one picked.
                dropdown.menu_width(300.0)
            } else {
                dropdown.check_marks()
            })
        };
        let shape_tool = match tool {
            Tool::Shape(shape) => Some(shape),
            _ => None,
        };
        let shapes = Shape::ALL
            .iter()
            .map(|shape| {
                Entry::item(
                    shape.label(),
                    edit(EditMessage::SetTool(Tool::Shape(*shape))),
                )
                .icon(shape_icon(*shape))
                .checked(shape_tool == Some(*shape))
            })
            .collect();
        let highlight_tool = match tool {
            Tool::Highlight(style) => Some(style),
            _ => None,
        };
        let mut highlight: Vec<Entry<Message>> = [
            TextMarkup::Highlight,
            TextMarkup::Underline,
            TextMarkup::StrikeOut,
        ]
        .into_iter()
        .map(|style| {
            let (label, glyph) = markup_label(style);
            Entry::item(label, edit(EditMessage::SetTool(Tool::Highlight(style))))
                .icon(glyph)
                .checked(highlight_tool == Some(style))
        })
        .collect();
        highlight.push(Entry::heading(crate::fl!("markup-menu-color")));
        highlight.push(
            Entry::swatches(
                HIGHLIGHT_COLORS
                    .iter()
                    .map(|(color, _)| {
                        swatch(
                            Some(*color),
                            viewer.edit.markup_color == *color,
                            edit(EditMessage::MarkupColor(*color)),
                        )
                    })
                    .collect(),
                HIGHLIGHT_COLORS.len(),
            )
            .keep_open(),
        );

        let selected = viewer
            .selected_annotation()
            .map(|(_, annotation)| annotation);
        let style = selected.map_or(viewer.edit.style, |annotation| annotation.style);
        let text_style = selected
            .filter(|annotation| annotation.kind == Kind::FreeText)
            .map_or(viewer.edit.text_style, |annotation| annotation.style);
        let text_style = match &viewer.edit.text {
            Some(edit) if edit.annotation.kind == Kind::FreeText => edit.annotation.style,
            _ => text_style,
        };
        // Styles stay open to try a few.
        let mut line_style: Vec<Entry<Message>> = LINE_WIDTHS
            .iter()
            .map(|width| {
                let width: f32 = *width;
                Entry::item(
                    crate::fl!("markup-line-width", width = width),
                    edit(EditMessage::Style(StyleChange::LineWidth(width))),
                )
                .icon(Icon::LineWeight)
                .checked(style.line_width == width)
                .keep_open()
            })
            .collect();
        line_style.push(
            Entry::item(
                crate::fl!("markup-dashed"),
                edit(EditMessage::Style(StyleChange::Dashed(!style.dashed))),
            )
            .icon(Icon::LineStyle)
            .checked(style.dashed)
            .keep_open(),
        );
        let colors = |current: Option<Rgb>, make: fn(Option<Rgb>) -> StyleChange| {
            let none = swatch(
                None,
                current.is_none(),
                edit(EditMessage::Style(make(None))),
            );
            let swatches = std::iter::once(none)
                .chain(SWATCHES.iter().map(|(color, _)| {
                    swatch(
                        Some(*color),
                        current == Some(*color),
                        edit(EditMessage::Style(make(Some(*color)))),
                    )
                }))
                .collect();
            vec![Entry::swatches(swatches, 6).keep_open()]
        };
        let line_colors = colors(style.color, StyleChange::Color);
        let fill_colors = colors(style.fill, StyleChange::Fill);
        // Font names, not translated.
        let fonts = [
            (Font::Helvetica, "Helvetica"),
            (Font::Times, "Times"),
            (Font::Courier, "Courier"),
        ];
        let mut text_menu = vec![Entry::heading(crate::fl!("markup-menu-font"))];
        text_menu.extend(fonts.into_iter().map(|(font, label)| {
            Entry::item(label, edit(EditMessage::Style(StyleChange::Font(font))))
                .checked(text_style.font == font)
                .keep_open()
        }));
        text_menu.push(Entry::heading(crate::fl!("markup-menu-size")));
        text_menu.push(
            Entry::segments(
                FONT_SIZES
                    .iter()
                    .map(|size| Segment {
                        icon: None,
                        label: format!("{size}"),
                        selected: text_style.font_size == *size,
                        message: edit(EditMessage::Style(StyleChange::FontSize(*size))),
                    })
                    .collect(),
            )
            .keep_open(),
        );
        text_menu.push(Entry::heading(crate::fl!("markup-menu-color")));
        text_menu.push(
            Entry::swatches(
                SWATCHES
                    .iter()
                    .take(8)
                    .map(|(color, _)| {
                        swatch(
                            Some(*color),
                            text_style.text_color == *color,
                            edit(EditMessage::Style(StyleChange::TextColor(*color))),
                        )
                    })
                    .collect(),
                8,
            )
            .keep_open(),
        );
        text_menu.push(Entry::heading(crate::fl!("markup-menu-alignment")));
        text_menu.push(
            Entry::segments(
                [
                    (Align::Left, Icon::FormatAlignLeft),
                    (Align::Center, Icon::FormatAlignCenter),
                    (Align::Right, Icon::FormatAlignRight),
                ]
                .into_iter()
                .map(|(align, glyph)| Segment {
                    icon: Some(glyph),
                    label: String::new(),
                    selected: text_style.align == align,
                    message: edit(EditMessage::Style(StyleChange::Align(align))),
                })
                .collect(),
            )
            .keep_open(),
        );

        let signatures = self.signature_menu();
        // The menus above read in the interface's direction; the bar does
        // not mirror.
        let _fixed = crate::ui::dir::fixed();
        let redactions = self.redaction_count();
        let history = &viewer.edit.history;
        use component::{DIVIDER_WIDTH, TOOL_WIDTH};
        let tools = |count: f32| count * TOOL_WIDTH + (count - 1.0) * 4.0;
        let group = |items: Vec<Element<'a, Message>>| -> Element<'a, Message> {
            row(items).spacing(4).align_y(Center).into()
        };
        let mut drawing_tools = vec![
            tool_button(
                Icon::Gesture,
                crate::fl!("markup-tool-sketch"),
                Tool::Sketch,
            ),
            tool_button(Icon::Draw, crate::fl!("markup-tool-draw"), Tool::Draw),
            self.eraser_menu(tool),
            menu_button(
                shape_tool.map_or(Icon::Shapes, shape_icon),
                crate::fl!("markup-tool-shapes"),
                Menu::Shapes,
                shape_tool.is_some(),
                shapes,
            ),
            tool_button(
                Icon::TextFields,
                crate::fl!("markup-tool-text-box"),
                Tool::TextBox,
            ),
        ];
        // Images have no text to highlight.
        if !self.image_mode {
            drawing_tools.push(menu_button(
                highlight_tool.map_or(Icon::InkHighlighter, markup_icon),
                crate::fl!("markup-tool-highlight"),
                Menu::Highlight,
                highlight_tool.is_some(),
                highlight,
            ));
        }
        drawing_tools.push(tool_button(
            Icon::StickyNote,
            crate::fl!("markup-tool-note"),
            Tool::Note,
        ));
        let drawing_tools_count = drawing_tools.len() as f32;
        let mut slots: Vec<Slot<'a>> = vec![
            if self.image_mode {
                (
                    tool_button(
                        Icon::ArrowSelector,
                        crate::fl!("markup-tool-select"),
                        Tool::Select,
                    ),
                    tools(1.0),
                    None,
                    false,
                )
            } else {
                (
                    group(vec![
                        tool_button(
                            Icon::ArrowSelector,
                            crate::fl!("markup-tool-select"),
                            Tool::Select,
                        ),
                        tool_button(
                            Icon::HighlightAlt,
                            crate::fl!("markup-tool-area"),
                            Tool::Area,
                        ),
                    ]),
                    tools(2.0),
                    None,
                    false,
                )
            },
            (
                group(drawing_tools),
                tools(drawing_tools_count) + DIVIDER_WIDTH + 4.0,
                Some(1),
                true,
            ),
            (
                menu_button(
                    Icon::Signature,
                    crate::fl!("markup-tool-sign"),
                    Menu::Signatures,
                    false,
                    signatures,
                ),
                DIVIDER_WIDTH + TOOL_WIDTH + 4.0,
                Some(2),
                true,
            ),
            (
                group(if redactions > 0 {
                    vec![
                        tool_button(
                            Icon::RemoveSelection,
                            crate::fl!("markup-tool-redact"),
                            Tool::Redact,
                        ),
                        component::tip(
                            ui::button(ButtonKind::Tonal, crate::fl!("markup-apply"))
                                .size(button::Size::ExtraSmall)
                                .on_press(Message::ConfirmRedactions(true)),
                            crate::fl!("markup-apply-redactions"),
                        ),
                    ]
                } else {
                    vec![tool_button(
                        Icon::RemoveSelection,
                        crate::fl!("markup-tool-redact"),
                        Tool::Redact,
                    )]
                }),
                DIVIDER_WIDTH + TOOL_WIDTH + 4.0 + if redactions > 0 { 68.0 } else { 0.0 },
                Some(2),
                true,
            ),
            (
                group(vec![
                    menu_button(
                        Icon::LineWeight,
                        crate::fl!("markup-line-style"),
                        Menu::LineStyle,
                        false,
                        line_style,
                    ),
                    menu_button(
                        Icon::BorderColor,
                        crate::fl!("markup-line-color"),
                        Menu::LineColor,
                        false,
                        line_colors,
                    ),
                    menu_button(
                        Icon::FormatColorFill,
                        crate::fl!("markup-fill-color"),
                        Menu::FillColor,
                        false,
                        fill_colors,
                    ),
                    menu_button(
                        Icon::TextFormat,
                        crate::fl!("markup-text-style"),
                        Menu::TextStyle,
                        false,
                        text_menu,
                    ),
                ]),
                DIVIDER_WIDTH + tools(4.0) + 4.0,
                Some(0),
                true,
            ),
            (
                group(vec![
                    component::tool(
                        Icon::Delete,
                        crate::fl!("markup-delete"),
                        viewer
                            .edit
                            .selected
                            .is_some()
                            .then(|| edit(EditMessage::Delete)),
                    ),
                    component::toolbar_divider(),
                    component::tool(
                        Icon::Undo,
                        crate::fl!("markup-undo"),
                        viewer.can_undo().then(|| edit(EditMessage::Undo)),
                    ),
                    component::tool(
                        Icon::Redo,
                        crate::fl!("markup-redo"),
                        history.can_redo().then(|| edit(EditMessage::Redo)),
                    ),
                ]),
                tools(3.0) + DIVIDER_WIDTH + 4.0,
                None,
                false,
            ),
        ];
        // An image's markup is burned in on export; redacting means
        // drawing a filled box.
        if self.image_mode {
            slots.remove(REDACT_SLOT);
        }
        slots
    }

    /// The markup bar at `width`, with groups that do not fit in "More".
    fn markup_bar_at<'a>(&'a self, viewer: &'a PdfViewer, width: f32) -> Element<'a, Message> {
        let slots = self.markup_slots(viewer);
        let _fixed = crate::ui::dir::fixed();
        let widths: Vec<(f32, Option<u8>)> = slots
            .iter()
            .map(|(_, width, order, _)| (*width, *order))
            .collect();
        let shown = component::fitting_slots(width, &widths);
        let last = slots.len() - 1;
        let mut bar = crate::line![].spacing(4).align_y(Center);
        let mut hidden = Vec::new();
        for (index, ((element, _, _, divider), shown)) in slots.into_iter().zip(shown).enumerate() {
            // Delete, undo and redo sit on the right.
            if index == last {
                bar = bar.push(space::horizontal());
            }
            if shown {
                if divider {
                    bar = bar.push(component::toolbar_divider());
                }
                bar = bar.push(element);
            } else {
                hidden.push(element);
            }
        }
        if !hidden.is_empty() {
            let open = self.overflow == Some(Bar::Markup);
            bar = bar.push(component::overflow(
                hidden,
                open,
                Message::Overflow((!open).then_some(Bar::Markup)),
                Message::Overflow(None),
            ));
        }
        container(bar).height(Fill).align_y(Center).into()
    }

    fn signature_menu(&self) -> Vec<Entry<Message>> {
        let mut entries = Vec::new();
        if self.signatures.is_empty() {
            entries.push(Entry::note(crate::fl!("signature-menu-empty")));
        }
        for (index, loaded) in self.signatures.iter().enumerate() {
            entries.push(
                Entry::picture(
                    loaded.handle.clone(),
                    &loaded.signature.description,
                    Message::PlaceSignature(index),
                )
                .action(
                    Icon::Delete,
                    crate::fl!("signature-delete"),
                    Message::RemoveSignature(index),
                ),
            );
        }
        entries.push(Entry::divider());
        entries.push(
            Entry::item(crate::fl!("signature-create"), Message::NewSignature).icon(Icon::Add),
        );
        entries
    }

    /// Editors floating over the page: a text box or note being typed, a
    /// form field being filled in, or a drop-down's choices.
    pub(super) fn page_editors<'a>(
        &'a self,
        viewer: &'a PdfViewer,
    ) -> Option<Element<'a, Message>> {
        let scale = layout::points_to_pixels(viewer.layout.zoom);
        let to_view = |page: usize, point: prev_pdf::geometry::Point| {
            let (x, y) = viewer.layout.to_document(page, point)?;
            Some((x - viewer.view.x, y - viewer.view.y))
        };
        let placed = |element: Element<'a, Message>, (x, y): (f32, f32)| -> Element<'a, Message> {
            let x = match &self.touch {
                Some(_) => x.min(viewer.view.width - NOTE_WIDTH - 8.0),
                None => x,
            };
            pin(element)
                .x(x.max(0.0))
                .y(y.max(0.0))
                .width(Fill)
                .height(Fill)
                .into()
        };
        if let Some(edit) = viewer.typed_text() {
            let typing = viewer.edit.text.is_some();
            let annotation = &edit.annotation;
            let origin = to_view(
                edit.page,
                prev_pdf::geometry::Point::new(annotation.rect.x0, annotation.rect.y0),
            )?;
            let mut editor = text_editor(&edit.content)
                .id(self.text_editor_id.clone())
                .compose_in_place(true);
            if typing {
                editor = editor.on_action(|action| Message::Edit(EditMessage::TextAction(action)));
            }
            if annotation.kind == Kind::FreeText {
                let shown = colors::annotation(viewer.colors, annotation);
                let runs = colors::runs(viewer.colors, &edit.runs);
                let paper = colors::page(viewer.colors);
                let font = page_face(annotation.style.font);
                let opacity = match edit.on_page() {
                    true => 0.0,
                    false => shown.style.opacity.clamp(0.0, 1.0),
                };
                let text_color = ui::faded(to_color(shown.style.text_color), opacity);
                let lines = crate::pdf::rich_editor::Lines::new(&runs, font, opacity);
                let editor = editor
                    .key_binding(|press| {
                        // Ctrl+B and Ctrl+I style the selection, as in a
                        // word processor; other keys do what they always do.
                        let change = match press.key.as_ref() {
                            iced::keyboard::Key::Character("b") if press.modifiers.command() => {
                                Some(RunChange::Bold)
                            }
                            iced::keyboard::Key::Character("i") if press.modifiers.command() => {
                                Some(RunChange::Italic)
                            }
                            _ => None,
                        };
                        match change {
                            Some(change) => Some(iced::widget::text_editor::Binding::Custom(
                                Message::Edit(EditMessage::TextRun(change)),
                            )),
                            None => iced::widget::text_editor::Binding::from_key_press(press),
                        }
                    })
                    .highlight_with::<crate::pdf::rich_editor::RunHighlighter>(
                        lines,
                        crate::pdf::rich_editor::format,
                    )
                    .underline(|look| look.underline)
                    .tab_width(prev_pdf::rich::TAB as u16);
                // The editor's text sits where the page draws it: inside twice the border.
                let inset = 2.0 * text_border(&annotation.style) * scale;
                let width = annotation.rect.width() * scale - 2.0 * inset;
                let height = annotation.rect.height() * scale - 2.0 * inset;
                let field = drag_select(
                    editor
                        .font(font)
                        .size(annotation.style.font_size * scale)
                        .line_height(iced::widget::text::LineHeight::Relative(LINE_HEIGHT))
                        .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
                        .align_x(match annotation.style.align {
                            Align::Left => Horizontal::Left,
                            Align::Center => Horizontal::Center,
                            Align::Right => Horizontal::Right,
                        })
                        .padding(EDITOR_PAD)
                        .height(Length::Shrink)
                        // As tall as the box, so a press anywhere in it is in the text.
                        .min_height(height.max(0.0) + EDITOR_PAD)
                        .style(
                            move |theme: &Theme, _status| iced::widget::text_editor::Style {
                                background: Color::TRANSPARENT.into(),
                                border: iced::Border::default(),
                                placeholder: Scheme::of(theme).outline,
                                value: text_color,
                                selection: colors::selection_on(theme, paper),
                            },
                        ),
                )
                .exactly(width.max(1.0) + 2.0 * EDITOR_PAD);
                let at = (origin.0 + inset - EDITOR_PAD, origin.1 + inset - EDITOR_PAD);
                let field = container(pin(field).x(at.0).y(at.1).width(Fill).height(Fill))
                    .width(Fill)
                    .height(Fill)
                    .clip(true);
                if !typing {
                    // Another parent, so the editor starts without focus or caret.
                    return Some(container(field).into());
                }
                return Some(match &self.touch {
                    Some(_) => field.into(),
                    None => {
                        let above = origin.1 - TEXT_RUN_BAR_HEIGHT - 4.0;
                        let bar = placed(text_run_bar(edit.has_own_color()), (origin.0, above));
                        iced::widget::stack![field, bar].into()
                    }
                });
            }
            let position = (origin.0 + annotation.rect.width() * scale + 8.0, origin.1);
            return Some(placed(note_card(editor, edit.page, annotation), position));
        }
        if let Some(edit) = &viewer.edit.field {
            let field = &edit.field;
            let origin = to_view(
                edit.page,
                prev_pdf::geometry::Point::new(field.rect.x0, field.rect.y0),
            )?;
            let size = if field.font_size > 0.0 {
                field.font_size
            } else {
                (field.rect.height() * 0.65).clamp(8.0, 14.0)
            };
            let paper = colors::page(viewer.colors);
            let ink = colors::shown(viewer.colors, Rgb::BLACK);
            let secure = matches!(field.kind, FieldKind::Text { password: true, .. });
            let input = text_input("", &edit.value)
                .id(self.field_input_id.clone())
                .on_input(|value| Message::Edit(EditMessage::FieldInput(value)))
                .on_submit(Message::Edit(EditMessage::CommitField))
                .secure(secure)
                .size(size * scale)
                .padding([0.0, field.pad * scale])
                .align_x(match field.align {
                    Align::Left => Horizontal::Left,
                    Align::Center => Horizontal::Center,
                    Align::Right => Horizontal::Right,
                })
                .width(field.rect.width() * scale)
                .style(move |theme: &Theme, _| {
                    let scheme = Scheme::of(theme);
                    iced::widget::text_input::Style {
                        background: paper.into(),
                        border: iced::Border {
                            color: colors::accent_on(theme, paper),
                            width: 2.0,
                            radius: 2.0.into(),
                        },
                        icon: scheme.on_surface_variant,
                        placeholder: scheme.outline,
                        value: ink,
                        selection: colors::selection_on(theme, paper),
                    }
                });
            let input = container(input)
                .height(field.rect.height() * scale)
                .align_y(Center);
            return Some(placed(input.into(), origin));
        }
        if let Some((page, field)) = &viewer.edit.choice {
            let FieldKind::Choice { options, .. } = &field.kind else {
                return None;
            };
            let origin = to_view(
                *page,
                prev_pdf::geometry::Point::new(field.rect.x0, field.rect.y1),
            )?;
            let menu = dropdown::surface(
                options
                    .iter()
                    .map(|option| {
                        Entry::item(
                            option.as_str(),
                            Message::Edit(EditMessage::Choose(option.clone())),
                        )
                        .checked(field.value == *option)
                    })
                    .collect(),
                (field.rect.width() * scale).max(160.0),
            );
            return Some(placed(menu, (origin.0, origin.1 + 2.0)));
        }
        None
    }

    pub(super) fn notes_view<'a>(&'a self, viewer: &'a PdfViewer) -> Element<'a, Message> {
        let entries: Vec<Element<'a, Message>> = self
            .notes
            .iter()
            .flat_map(|(page, annotations)| {
                annotations
                    .iter()
                    .filter(|annotation| {
                        annotation.kind.is_editable()
                            && (!annotation.contents.trim().is_empty()
                                || matches!(annotation.kind, Kind::Markup { .. } | Kind::Note))
                    })
                    .map(move |annotation| note_entry(viewer, *page, annotation))
            })
            .collect();
        if entries.is_empty() {
            return component::empty_state(
                Icon::StickyNote,
                crate::fl!("markup-notes-empty"),
                crate::fl!("markup-notes-empty-hint"),
            );
        }
        component::scroll(column(entries).spacing(4).padding(12).width(Fill))
            .height(Fill)
            .into()
    }

    pub(super) fn signature_dialog_view<'a>(
        &'a self,
        base: Element<'a, Message>,
    ) -> Element<'a, Message> {
        let Some(dialog) = &self.signature_dialog else {
            return base;
        };
        let tab = |label: &'a str, which: SignatureTab| component::Tab {
            label,
            icon: None,
            selected: dialog.tab == which,
            on_press: Message::SignatureTab(which),
        };
        let pad = iced::Size::new(self.dialog_width(PAD.width), PAD.height);
        let surface: Element<'a, Message> = match dialog.tab {
            SignatureTab::Draw => column![
                signature_pad(&dialog.strokes, pad, Message::SignatureStroke)
                    .scale(self.device_scale)
                    .pen(dialog.pen_width, dialog.ink),
                ui::aligned(
                    ui::styled(draw_hint(), Type::BodySmall).style(style::on_surface_variant)
                ),
                pen_controls(dialog, true, pad.width),
            ]
            .spacing(8)
            .into(),
            SignatureTab::Type => column![
                ui::labelled_field(
                    &dialog.text.your_name,
                    &dialog.typed,
                    Backdrop::ContainerHigh,
                    |input| { input.on_input(Message::SignatureText) }
                ),
                container(
                    text(if dialog.typed.is_empty() {
                        dialog.text.your_name.clone()
                    } else {
                        dialog.typed.clone()
                    })
                    .font(crate::pdf::signature::FONT)
                    .size(48)
                    .color(if dialog.typed.is_empty() {
                        Color::from_rgb(0.7, 0.7, 0.7)
                    } else {
                        Color::from_rgb8(dialog.ink[0], dialog.ink[1], dialog.ink[2])
                    })
                    .wrapping(text::Wrapping::None)
                )
                .center_x(Fill)
                .center_y(110)
                .clip(true)
                .style(|_| iced::widget::container::Style {
                    background: Some(Color::WHITE.into()),
                    border: iced::border::rounded(shape::MEDIUM),
                    ..Default::default()
                }),
                pen_controls(dialog, false, pad.width),
            ]
            .spacing(8)
            .width(pad.width)
            .into(),
            SignatureTab::Image => {
                let preview: Element<'a, Message> = match &dialog.image {
                    Some((_, handle)) => image(handle.clone())
                        .content_fit(iced::ContentFit::Contain)
                        .height(120)
                        .into(),
                    None => ui::aligned(
                        ui::styled(crate::fl!("signature-image-hint"), Type::BodyMedium).style(
                            |_| iced::widget::text::Style {
                                color: Some(Color::from_rgb(0.4, 0.4, 0.4)),
                            },
                        ),
                    ),
                };
                column![
                    container(preview)
                        .center_x(pad.width)
                        .center_y(pad.height)
                        .style(|_| iced::widget::container::Style {
                            background: Some(Color::WHITE.into()),
                            border: iced::border::rounded(shape::MEDIUM),
                            ..Default::default()
                        }),
                    ui::with_icon(
                        ButtonKind::Tonal,
                        Icon::Upload,
                        crate::fl!("signature-choose-image"),
                    )
                    .on_press(Message::ChooseSignatureImage),
                ]
                .spacing(8)
                .into()
            }
        };
        let mut body = column![
            ui::styled(crate::fl!("signature-dialog-title"), Type::HeadlineSmall),
            component::tabs(vec![
                tab(&dialog.text.draw, SignatureTab::Draw),
                tab(&dialog.text.type_, SignatureTab::Type),
                tab(&dialog.text.image, SignatureTab::Image),
            ]),
            surface,
            ui::labelled_field(
                &dialog.text.description,
                &dialog.description,
                Backdrop::ContainerHigh,
                |input| input.on_input(Message::SignatureDescription)
            ),
        ]
        .spacing(16)
        .width(pad.width);
        if let Some(error) = &dialog.error {
            body = body.push(ui::aligned(
                ui::styled(error.as_str(), Type::BodyMedium).style(style::error_text),
            ));
        }
        body = body.push(
            row![
                ui::button(ButtonKind::Text, crate::fl!("signature-clear"))
                    .on_press(Message::ClearSignature),
                space::horizontal(),
                ui::button(ButtonKind::Text, crate::fl!("common-cancel"))
                    .on_press(Message::CancelSignature),
                ui::button(ButtonKind::Filled, crate::fl!("common-save"))
                    .on_press_maybe((!dialog.saving).then_some(Message::SaveSignature)),
            ]
            .spacing(8),
        );
        self.dialog_over(base, body.into())
    }
}

impl PdfWindow {
    /// The button for the erasers, and the menu to choose one from.
    fn eraser_menu<'a>(&self, tool: Tool) -> Element<'a, Message> {
        let entry = |label: String, eraser: Eraser| {
            let choose = Message::Edit(EditMessage::SetTool(Tool::Eraser(eraser)));
            Entry::item(label, choose).checked(tool == Tool::Eraser(eraser))
        };
        let sizes = [
            crate::fl!("markup-eraser-small"),
            crate::fl!("markup-eraser-medium"),
            crate::fl!("markup-eraser-large"),
            crate::fl!("markup-eraser-extra-large"),
        ];
        let mut entries = vec![Entry::heading(crate::fl!("markup-eraser-circle"))];
        entries.extend(
            sizes
                .into_iter()
                .zip(Eraser::CIRCLES)
                .map(|(label, across)| entry(label, Eraser::Circle(across))),
        );
        entries.push(Entry::divider());
        entries.push(entry(crate::fl!("markup-eraser-stroke"), Eraser::Stroke));
        let label = match tool {
            Tool::Eraser(Eraser::Circle(_)) => crate::fl!("markup-eraser-circle"),
            Tool::Eraser(Eraser::Stroke) => crate::fl!("markup-eraser-stroke"),
            _ => crate::fl!("markup-tool-eraser"),
        };
        icons::menu(
            icons::Icon::Eraser,
            label,
            matches!(tool, Tool::Eraser(_)),
            self.menu == Some(Menu::Eraser),
            |open| Message::Menu(open.then_some(Menu::Eraser)),
            entries,
        )
    }
}

/// Ink swatches and, for drawing, a pen width slider.
fn pen_controls<'a>(dialog: &SignatureDialog, width: bool, room: f32) -> Element<'a, Message> {
    let inks = row(signature::INKS.iter().map(|(ink, _)| {
        component::swatch(
            Some(Color::from_rgb8(ink[0], ink[1], ink[2])),
            dialog.ink == *ink,
            Message::SignatureInk(*ink),
        )
    }))
    .spacing(2)
    .align_y(Center);
    let mut controls = crate::line![
        ui::styled(crate::fl!("signature-ink"), Type::LabelLarge).style(style::on_surface_variant),
        inks
    ]
    .spacing(8)
    .align_y(Center);
    if width {
        let backdrop = |theme: &Theme, status| {
            style::slider(Backdrop::ContainerHigh.color(&Scheme::of(theme)))(theme, status)
        };
        let thickness = row![
            ui::styled(crate::fl!("signature-thickness"), Type::LabelLarge)
                .style(style::on_surface_variant),
            iced::widget::slider(
                signature::PEN_WIDTHS,
                dialog.pen_width,
                Message::SignaturePenWidth
            )
            .step(0.5_f32)
            .width(120)
            .height(style::SLIDER_HEIGHT)
            .style(backdrop),
        ]
        .spacing(8)
        .align_y(Center);
        if room < PAD.width {
            return column![controls, thickness].spacing(8).width(room).into();
        }
        controls = controls.push(space::horizontal()).push(thickness);
    }
    controls.width(room).into()
}

/// Ink on a note: the note is always yellow, so its icons use a fixed dark
/// color rather than the theme's, which is faint on yellow in dark mode.
const NOTE_INK: Color = Color::from_rgb(0.24, 0.22, 0.1);

const NOTE_WIDTH: f32 = 260.0;

/// A small icon button on a note.
fn note_button<'a>(glyph: Icon, message: Message) -> Element<'a, Message> {
    button::custom(
        ButtonKind::Standard,
        icon::icon(glyph, 20).style(|_| text::Style {
            color: Some(NOTE_INK),
        }),
    )
    .size(button::Size::ExtraSmall)
    .on_press(message)
    .into()
}

fn note_card<'a>(
    editor: iced::widget::TextEditor<'a, iced::advanced::text::highlighter::PlainText, Message>,
    page: usize,
    annotation: &'a Annotation,
) -> Element<'a, Message> {
    let _ = page;
    let yellow = Color::from_rgb(1.0, 0.96, 0.72);
    container(
        column![
            row![
                icon::icon(Icon::StickyNote, 18).style(|_| text::Style {
                    color: Some(NOTE_INK)
                }),
                ui::aligned(ui::styled(
                    annotation
                        .author
                        .clone()
                        .unwrap_or_else(|| crate::fl!("markup-kind-note")),
                    Type::LabelLarge
                )),
                component::tip(
                    note_button(Icon::Delete, edit(EditMessage::Delete)),
                    crate::fl!("markup-note-delete")
                ),
                component::tip(
                    note_button(Icon::Check, edit(EditMessage::CommitText)),
                    crate::fl!("markup-note-done")
                ),
            ]
            .spacing(6)
            .align_y(Center),
            drag_select(
                editor
                    .height(140)
                    .size(14)
                    .placeholder(crate::fl!("markup-note-placeholder"))
                    .style(move |theme: &Theme, _status| {
                        iced::widget::text_editor::Style {
                            background: Color::TRANSPARENT.into(),
                            border: iced::Border::default(),
                            placeholder: Color::from_rgb(0.5, 0.5, 0.4),
                            value: Color::from_rgb(0.1, 0.1, 0.1),
                            selection: colors::selection_on(theme, yellow),
                        }
                    })
            ),
        ]
        .spacing(4),
    )
    .padding(crate::ui::dir::padding(6.0, 6.0, 10.0, 12.0))
    .width(NOTE_WIDTH)
    .style(move |theme: &Theme| {
        let scheme = Scheme::of(theme);
        iced::widget::container::Style {
            background: Some(yellow.into()),
            text_color: Some(Color::from_rgb(0.15, 0.15, 0.1)),
            border: iced::border::rounded(shape::MEDIUM),
            shadow: crate::ui::elevation::shadow(&scheme, 3),
            ..Default::default()
        }
    })
    .into()
}

fn note_entry<'a>(
    viewer: &'a PdfViewer,
    page: usize,
    annotation: &'a Annotation,
) -> Element<'a, Message> {
    let (glyph, fallback) = match &annotation.kind {
        Kind::Markup { style, .. } => {
            let (label, glyph) = markup_label(*style);
            (glyph, label)
        }
        Kind::Note => (Icon::StickyNote, crate::fl!("markup-kind-note")),
        Kind::FreeText => (Icon::TextFields, crate::fl!("markup-kind-text-box")),
        Kind::Stamp => (Icon::Signature, crate::fl!("markup-kind-stamp")),
        Kind::Redact => (Icon::RemoveSelection, crate::fl!("markup-kind-redaction")),
        _ => (Icon::Shapes, crate::fl!("markup-kind-shape")),
    };
    let swatch_color = annotation.style.color.map(to_color);
    let marker = container(icon::icon(glyph, 18)).style(move |theme: &Theme| {
        iced::widget::container::Style {
            text_color: Some(swatch_color.unwrap_or(Scheme::of(theme).on_surface_variant)),
            ..Default::default()
        }
    });
    // Rows have a fixed height, so long text is cut to about two lines.
    const LONGEST: usize = 64;
    let body = match annotation
        .contents
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
    {
        text if text.is_empty() => fallback,
        text if text.chars().count() > LONGEST => {
            format!(
                "{}…",
                text.chars().take(LONGEST).collect::<String>().trim_end()
            )
        }
        text => text,
    };
    let selected = viewer
        .edit
        .selected
        .as_ref()
        .is_some_and(|(selected_page, id)| *selected_page == page && *id == annotation.id);
    button::custom(
        ButtonKind::Row,
        row![
            marker,
            column![
                ui::styled(
                    crate::fl!("markup-notes-page", page = viewer.page_label(page)),
                    Type::LabelSmall
                )
                .style(style::on_surface_variant),
                ui::aligned(ui::styled(body, Type::BodyMedium)),
            ]
            .spacing(2)
            .width(Fill),
        ]
        .spacing(12)
        .align_y(Center)
        .padding([8, 0]),
    )
    .selected(selected)
    .shape(button::Shape::Square)
    .height(64.0)
    .width(Fill)
    .on_press(Message::ShowAnnotation(page, annotation.id.clone()))
    .into()
}

fn load_signatures() -> Task<Message> {
    Task::perform(
        spawn(|| {
            let Some(store) = SignatureStore::default_location() else {
                return Vec::new();
            };
            store
                .list()
                .into_iter()
                .filter_map(|signature| {
                    let png = store.read(&signature).ok()?;
                    let bitmap = signature::decode(&png)?;
                    Some(LoadedSignature {
                        handle: ImageHandle::from_bytes(png),
                        bitmap: Arc::new(bitmap),
                        signature,
                    })
                })
                .collect()
        }),
        |result| Message::SignaturesLoaded(result.unwrap_or_default()),
    )
}

fn draw_hint() -> String {
    if crate::dialog::ON_PHONE {
        crate::fl!("signature-finger-hint")
    } else {
        crate::fl!("signature-draw-hint")
    }
}

#[cfg(test)]
mod tests {
    use iced::Size;
    use prev_pdf::annotation::new_id;
    use prev_pdf::geometry::Rect;

    use super::*;
    use crate::pdf::viewer::editing::AgentEdit;
    use crate::pdf::viewer::{Zoom, test_support};
    use crate::stage::{Play, Stage};

    impl Play for PdfWindow {
        type Message = Message;

        fn view(&self) -> Element<'_, Message> {
            PdfWindow::view(self)
        }

        fn update(&mut self, message: Message) -> Task<Message> {
            PdfWindow::update(self, message)
        }
    }

    fn edited(stage: &mut Stage<PdfWindow>, message: EditMessage) {
        let task = stage.play.update(edit(message));
        stage.run(vec![task]);
    }

    fn viewer(stage: &Stage<PdfWindow>) -> &PdfViewer {
        match &stage.play.state {
            State::Ready(viewer) => viewer,
            _ => panic!("not open"),
        }
    }

    fn with_box(zoom: f32, annotation: Annotation) -> Stage<PdfWindow> {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pages.pdf");
        std::fs::write(&path, test_support::blank_pdf()).unwrap();
        let (window, task) = PdfWindow::open(path);
        let mut stage = Stage::new(window, Size::new(900.0, 700.0));
        stage.run(vec![task]);
        let task = stage
            .play
            .update(Message::Viewer(PdfMessage::Zoom(Zoom::To(zoom))));
        stage.run(vec![task]);
        let (x, y) = (viewer(&stage).view.x, viewer(&stage).view.y);
        let back = PdfMessage::ScrollBy { dx: -x, dy: -y };
        let task = stage.play.update(Message::Viewer(back));
        stage.run(vec![task]);
        let add = AgentEdit::Add {
            page: 0,
            annotation,
        };
        edited(&mut stage, EditMessage::Agent(Box::new(add)));
        stage.point_at(1.0, 1.0);
        stage
    }

    fn click(stage: &mut Stage<PdfWindow>, rect: Rect, clicks: u8) -> Vec<Task<Message>> {
        let (x, y) = viewer(stage).layout.to_document(0, rect.center()).unwrap();
        [
            PdfMessage::Press { x, y, clicks },
            PdfMessage::Release { x, y },
        ]
        .map(|message| stage.play.update(Message::Viewer(message)))
        .into()
    }

    fn type_over(stage: &mut Stage<PdfWindow>, text: &str) {
        let paste = text_editor::Edit::Paste(Arc::new(text.into()));
        for action in [
            text_editor::Action::SelectAll,
            text_editor::Action::Edit(paste),
        ] {
            edited(stage, EditMessage::TextAction(action));
        }
    }

    /// A page with `annotation`, its text replaced with `text` and still being typed in.
    fn typing(text: &str, zoom: f32, annotation: Annotation) -> Stage<PdfWindow> {
        let rect = annotation.rect;
        let mut stage = with_box(zoom, annotation);
        for clicks in [1, 2] {
            let tasks = click(&mut stage, rect, clicks);
            stage.run(tasks);
        }
        type_over(&mut stage, text);
        stage
    }

    fn keep(picture: &::image::RgbaImage, name: &str) {
        if let Some(folder) = std::env::var_os("PREV_PICTURES") {
            let file = std::path::Path::new(&folder).join(format!("{name}.png"));
            picture.save(file).unwrap();
        }
    }

    fn red(picture: &::image::RgbaImage, x: u32, y: u32) -> bool {
        let pixel = picture.get_pixel(x, y);
        pixel[0] > 180 && pixel[1] < 110
    }

    /// Shows a box while it is typed in and once it is finished.
    fn typed_and_finished(
        name: &str,
        text: &str,
        zoom: f32,
        underlined: bool,
        annotation: Annotation,
    ) {
        let (rect, id) = (annotation.rect, annotation.id.clone());
        let mut stage = typing(text, zoom, annotation);
        if underlined {
            edited(&mut stage, EditMessage::TextRun(RunChange::Underline));
        }
        let typed = viewer(&stage)
            .edit
            .text
            .as_ref()
            .expect("typing")
            .annotation
            .rect;
        let mut shots = Vec::new();
        for step in ["typed", "finished"] {
            let picture = stage.picture(&Theme::Light, 1.0);
            keep(&picture, &format!("{name}-{step}"));
            shots.push(picture);
            edited(&mut stage, EditMessage::Deselect);
        }
        let finished = viewer(&stage).markup[&0].annotations[0].clone();
        assert_eq!(finished.id, id);
        assert!((finished.rect.y1 - typed.y1).abs() < 0.01, "{name}");
        assert!((finished.rect.x1 - rect.x1).abs() < 0.01, "{name}");
        let window = viewer(&stage);
        let origin = stage.play.canvas_bounds.get();
        let on_screen = |x: f32, y: f32| {
            let point = prev_pdf::geometry::Point::new(x, y);
            let (x, y) = window.layout.to_document(0, point).unwrap();
            (x - window.view.x + origin.x, y - window.view.y + origin.y)
        };
        let border = 2.0 * text_border(&finished.style);
        let (left, top) = on_screen(typed.x0 + border, typed.y0 + border);
        let (right, bottom) = on_screen(typed.x1 - border, typed.y1 - border);
        assert_eq!(finished.runs.iter().any(|run| run.underline), underlined);
        // Each line of text's first row with ink, how far right it goes, and its underline.
        let size = finished.style.font_size * 1.2;
        let count = ((typed.y1 - typed.y0 - 2.0 * border) / size).round() as usize;
        let lines = |picture: &::image::RgbaImage| {
            let height = (bottom - top) / count as f32;
            // The caret stands at the end of the last line.
            (0..count - 1)
                .map(|line| {
                    let from = top + line as f32 * height;
                    let rows = from as u32..(from + height) as u32;
                    let across = left as u32..right as u32;
                    let inked = |y: &u32| across.clone().any(|x| red(picture, x, *y));
                    let first = rows.clone().find(inked).expect("a line of text");
                    let edge = rows
                        .clone()
                        .filter_map(|y| across.clone().rfind(|x| red(picture, *x, y)))
                        .max();
                    let ink = |y: &u32| across.clone().filter(|x| red(picture, *x, *y)).count();
                    let under = rows.filter(|_| underlined).max_by_key(ink);
                    [first, edge.unwrap(), under.unwrap_or(0)]
                })
                .collect::<Vec<_>>()
        };
        assert!(count > 2, "{name} has {count} lines");
        let (typed, finished) = (lines(&shots[0]), lines(&shots[1]));
        for (typed, finished) in typed.iter().zip(&finished) {
            let mut pairs = typed.iter().zip(finished);
            assert!(
                pairs.all(|(typed, finished)| typed.abs_diff(*finished) <= 2),
                "{name}: {typed:?}, {finished:?}"
            );
        }
    }

    #[test]
    fn a_text_box_looks_the_same_typed_and_finished() {
        let text =
            "The\tquick brown    fox jumps over the lazy dog, AVAST WAVE. 0123456789 (and so on)";
        let boxes = [
            (Font::Helvetica, Align::Left, 1.7, true, false),
            (Font::Helvetica, Align::Left, 1.7, false, true),
            (Font::Times, Align::Center, 1.0, false, false),
            (Font::Times, Align::Right, 2.0, false, true),
            (Font::Courier, Align::Right, 1.0, true, false),
        ];
        for (font, align, zoom, filled, underline) in boxes {
            let rect = Rect::new(60.0, 60.0, 230.0, 90.0);
            let mut annotation = Annotation::new(new_id(), Kind::FreeText, rect);
            annotation.contents = "Before".into();
            annotation.style.font = font;
            annotation.style.align = align;
            annotation.style.font_size = 14.0;
            annotation.style.text_color = Rgb::new(1.0, 0.0, 0.0);
            annotation.style.color = filled.then_some(Rgb::new(1.0, 1.0, 0.7));
            annotation.style.line_width = 2.0;
            let name = format!("box-{font:?}-{zoom}-{underline}");
            typed_and_finished(&name, text, zoom, underline, annotation);
        }
    }
    #[test]
    fn composed_text_shows_in_its_place() {
        use iced::advanced::input_method::Event as Ime;
        let rect = Rect::new(60.0, 60.0, 260.0, 90.0);
        let mut annotation = Annotation::new(new_id(), Kind::FreeText, rect);
        annotation.contents = "Before".into();
        annotation.style.font_size = 14.0;
        annotation.style.text_color = Rgb::new(1.0, 0.0, 0.0);
        annotation.style.color = None;
        let mut stage = typing("Typed ", 1.7, annotation);
        let word = "composed";
        let end = word.len();
        let composing = [Ime::Opened, Ime::Preedit(word.into(), Some(end..end))];
        stage.send(composing.map(iced::Event::InputMethod).into());
        let text = |stage: &Stage<PdfWindow>| {
            let typing = viewer(stage).edit.text.as_ref().expect("typing");
            typing.content.text()
        };
        assert_eq!(text(&stage).trim_end(), "Typed");
        let composing = stage.picture(&Theme::Light, 1.0);
        keep(&composing, "composing");
        let done = [Ime::Preedit(String::new(), None), Ime::Commit(word.into())];
        stage.send(done.map(iced::Event::InputMethod).into());
        assert_eq!(text(&stage).trim_end(), "Typed composed");
        let composed = stage.picture(&Theme::Light, 1.0);
        keep(&composed, "composed");
        let (width, height) = composed.dimensions();
        let ink = |picture, other| {
            (0..height)
                .flat_map(|y| (0..width).map(move |x| (x, y)))
                .filter(|(x, y)| red(picture, *x, *y) && !red(other, *x, *y))
                .count()
        };
        assert_eq!(ink(&composed, &composing), 0);
        assert!(ink(&composing, &composed) > 20, "no underline");
    }
    #[test]
    fn a_text_box_never_goes_blank_as_typing_starts_and_ends() {
        let rect = Rect::new(60.0, 60.0, 260.0, 100.0);
        let mut annotation = Annotation::new(new_id(), Kind::FreeText, rect);
        annotation.contents = "Some words in a box".into();
        annotation.style.font_size = 14.0;
        annotation.style.text_color = Rgb::new(1.0, 0.0, 0.0);
        annotation.style.color = None;
        let behind = Rect::new(40.0, 40.0, 280.0, 160.0);
        let mut behind = Annotation::new(new_id(), Kind::Square, behind);
        behind.style.color = Some(Rgb::new(1.0, 1.0, 0.7));
        behind.style.fill = Some(Rgb::new(1.0, 1.0, 0.7));
        for hurried in [false, true] {
            let mut stage = with_box(1.7, behind.clone());
            let add = AgentEdit::Add {
                page: 0,
                annotation: annotation.clone(),
            };
            edited(&mut stage, EditMessage::Agent(Box::new(add)));
            // Drawing it once says where the page is.
            stage.picture(&Theme::Light, 1.0);
            let inside = {
                let (viewer, origin) = (viewer(&stage), stage.play.canvas_bounds.get());
                let corner = |x, y| {
                    let point = prev_pdf::geometry::Point::new(x, y);
                    let (x, y) = viewer.layout.to_document(0, point).unwrap();
                    let (x, y) = (x - viewer.view.x + origin.x, y - viewer.view.y + origin.y);
                    (x as u32, y as u32)
                };
                let (from, to) = (corner(66.0, 66.0), corner(254.0, 94.0));
                (from.0..to.0, from.1..to.1)
            };
            let looks = |stage: &mut Stage<PdfWindow>| {
                let picture = stage.picture(&Theme::Light, 1.0);
                let places = || {
                    let (across, down) = inside.clone();
                    down.flat_map(move |y| across.clone().map(move |x| (x, y)))
                };
                let white = places().filter(|(x, y)| picture.get_pixel(*x, *y)[2] > 220);
                let ink = places().filter(|(x, y)| red(&picture, *x, *y));
                (ink.count(), white.count())
            };
            let (ink, white) = looks(&mut stage);
            assert!(ink > 200 && white == 0, "{ink}, {white}");
            let mut tasks = click(&mut stage, rect, 1);
            if !hurried {
                stage.run(std::mem::take(&mut tasks));
            }
            tasks.extend(click(&mut stage, rect, 2));
            let mut seen = Vec::new();
            stage.run_seen(tasks, |stage| seen.push(looks(stage)));
            assert!(viewer(&stage).edit.text.is_some());
            let steady = |seen: &[(usize, usize)], ink: usize| {
                seen.iter()
                    .all(|(now, white)| *now > ink * 3 / 4 && *white == 0)
            };
            assert!(steady(&seen, ink), "{ink} before, then {seen:?}");

            let longer = "Some words in a box, and now there are about twice as many";
            type_over(&mut stage, longer);
            let (more, _) = looks(&mut stage);
            assert!(more > ink * 3 / 2, "{ink}, {more}");
            let done = stage.play.update(edit(EditMessage::Deselect));
            let mut seen = Vec::new();
            stage.run_seen(vec![done], |stage| seen.push(looks(stage)));
            assert!(steady(&seen, more), "{more} typed, then {seen:?}");
            assert!(viewer(&stage).typed_text().is_none());
        }
    }
}
