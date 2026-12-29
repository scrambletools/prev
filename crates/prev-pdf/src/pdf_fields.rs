//! Reads and fills the form fields of a page, and draws their boxes.

use std::sync::Arc;

use crate::annotation::{Align, Field, FieldKind, Font, Rgb, TextRun};
use crate::appearance::put_form;
use crate::engine::{Error, Result};
use crate::measure;
use crate::object::{Object, PageSpace, Pdf};
use crate::pdf_annotations::{annots, border_width, color, number_annots, subtype, text_style};
use crate::typeset::{self, OwnFont, Setting, number};

const READ_ONLY: i32 = 1;
const MULTILINE: i32 = 1 << 12;
const PASSWORD: i32 = 1 << 13;
const RADIO: i32 = 1 << 15;
const PUSH_BUTTON: i32 = 1 << 16;
const COMBO: i32 = 1 << 17;
const COMB: i32 = 1 << 24;

/// How a capital letter's height compares to its size.
const CAPITAL: f32 = 0.7;

/// The room beside a field's text, in points.
const PAD: f32 = 4.0;
/// The most of a narrow field's width that room takes on each side.
const PAD_SHARE: f32 = 0.1;

fn flags(widget: &Object) -> i32 {
    widget
        .get_inheritable("Ff")
        .and_then(|flags| flags.int())
        .unwrap_or(0)
}

fn field_type(widget: &Object) -> Vec<u8> {
    widget
        .get_inheritable("FT")
        .and_then(|kind| kind.name())
        .unwrap_or_default()
}

/// The names of what a button may show, other than off.
fn on_state(widget: &Object) -> Option<String> {
    let normal = widget.get("AP")?.get("N")?;
    if normal.is_stream() {
        return None;
    }
    normal
        .entries()
        .into_iter()
        .map(|(name, _)| name)
        .find(|name| name != b"Off")
        .map(|name| String::from_utf8_lossy(&name).into_owned())
}

/// The choices of a list, each as it is stored and as it is shown.
fn options(widget: &Object) -> Vec<(String, String)> {
    let options = widget.get_inheritable("Opt");
    options
        .map(|options| options.items())
        .unwrap_or_default()
        .iter()
        .filter_map(|option| match option.is_array() {
            true => Some((option.at(0)?.text()?, option.at(1)?.text()?)),
            false => option.text().map(|text| (text.clone(), text)),
        })
        .collect()
}

/// A field's whole name, from those of all it is under.
fn name(widget: &Object) -> String {
    let mut names = Vec::new();
    let mut at = Some(widget.clone());
    while let Some(field) = at.filter(|_| names.len() < 100) {
        if let Some(name) = field.get("T").and_then(|name| name.text()) {
            names.push(name);
        }
        at = field.get("Parent");
    }
    names.reverse();
    names.join(".")
}

fn value(widget: &Object) -> String {
    let Some(value) = widget.get_inheritable("V") else {
        return String::new();
    };
    match value.is_stream() {
        true => value
            .stream()
            .map(|data| crate::rich::decode_text_string(&data))
            .unwrap_or_default(),
        false => value
            .text()
            .or_else(|| value.at(0)?.text())
            .unwrap_or_default(),
    }
}

/// The `/DA` of a field, or the form's for all.
fn default_appearance(widget: &Object) -> String {
    let form = widget.pdf().catalog().get("AcroForm");
    widget
        .get_inheritable("DA")
        .or_else(|| form?.get("DA"))
        .and_then(|source| source.text())
        .unwrap_or_default()
}

fn align(widget: &Object) -> Align {
    let align = widget
        .get_inheritable("Q")
        .or_else(|| widget.pdf().catalog().get("AcroForm")?.get("Q"))
        .and_then(|align| align.int());
    match align {
        Some(1) => Align::Center,
        Some(2) => Align::Right,
        _ => Align::Left,
    }
}

/// How a box is turned on its page, in degrees.
fn turn(widget: &Object) -> i32 {
    widget
        .get("MK")
        .and_then(|traits| traits.get("R")?.int())
        .unwrap_or(0)
        .rem_euclid(360)
}

/// The color and width of a box's border, and its kind.
fn border(widget: &Object) -> (Option<Rgb>, f32, Vec<u8>) {
    let outline = color(widget.get("MK").and_then(|traits| traits.get("BC")));
    let has_border = outline.is_some() || widget.get("BS").is_some();
    let width = if has_border {
        border_width(widget)
    } else {
        0.0
    };
    let kind = widget
        .get("BS")
        .and_then(|style| style.get("S")?.name())
        .unwrap_or_default();
    (outline, width, kind)
}

pub(crate) fn widgets(page: &Object) -> Vec<Object> {
    let mut widgets = annots(page);
    widgets.retain(|annot| subtype(annot) == "Widget");
    widgets
}

pub(crate) fn read_fields(page: &Object) -> Vec<Field> {
    let space = PageSpace::of(page);
    widgets(page)
        .iter()
        .filter_map(|widget| {
            let flags = flags(widget);
            let kind = match &field_type(widget)[..] {
                b"Tx" => FieldKind::Text {
                    multiline: flags & MULTILINE != 0,
                    password: flags & PASSWORD != 0,
                },
                b"Ch" => FieldKind::Choice {
                    options: options(widget)
                        .into_iter()
                        .map(|(value, _)| value)
                        .collect(),
                    combo: flags & COMBO != 0,
                },
                b"Btn" if flags & PUSH_BUTTON != 0 => FieldKind::Button,
                b"Btn" if flags & RADIO != 0 => FieldKind::Radio,
                b"Btn" => FieldKind::Checkbox,
                b"Sig" => FieldKind::Signature,
                _ => FieldKind::Button,
            };
            let on_value = matches!(kind, FieldKind::Checkbox | FieldKind::Radio)
                .then(|| on_state(widget))
                .flatten();
            Some(Field {
                id: widget.number()?,
                name: name(widget),
                kind,
                rect: space.rect_to_prev(widget.get("Rect")?.numbers()?),
                value: value(widget),
                on_value,
                read_only: flags & READ_ONLY != 0,
                font_size: text_style(&default_appearance(widget)).size,
                align: align(widget),
                pad: Area::of(widget)?.pad(),
            })
        })
        .collect()
}

/// The field `widget` belongs to, and all of that field's boxes.
fn field_widgets(widget: &Object) -> (Object, Vec<Object>) {
    // The field is the widget itself when it has a name, as most forms'
    // boxes do, even under a parent that only groups a page's fields; a
    // widget without a name is one button of its parent's field, such as
    // a radio group's.
    let field = match widget.get("Parent") {
        Some(parent) if widget.get("T").is_none() => parent,
        _ => widget.clone(),
    };
    let widgets = match field.get("Kids") {
        Some(kids) => kids.items(),
        None => vec![widget.clone()],
    };
    (field, widgets)
}

pub(crate) fn set_field(page: &Object, id: i32, value: &str) -> Result<()> {
    number_annots(page);
    let widget = widgets(page)
        .into_iter()
        .find(|widget| widget.number() == Some(id))
        .ok_or_else(|| Error::Engine(format!("no form field {id}")))?;
    let pdf = page.pdf();
    let (field, boxes) = field_widgets(&widget);
    if field_type(&widget) == b"Btn" {
        // The value is a name, and each button shows whether it is on.
        field.put("V", pdf.name(value));
        for button in boxes {
            let state = match on_state(&button) {
                Some(on) if on == value => on,
                _ => "Off".to_owned(),
            };
            button.put("AS", pdf.name(state));
        }
        return Ok(());
    }
    field.put("V", pdf.text(value));
    // An older value in another form would stand against the new one.
    for key in ["RV", "I"] {
        field.delete(key);
    }
    for widget in boxes {
        draw(&widget);
    }
    Ok(())
}

/// Whether the box needs a drawing that prev can make.
pub(crate) fn lacks_look(widget: &Object) -> bool {
    let has = widget.get("AP").and_then(|looks| looks.get("N")).is_some();
    !has && matches!(&field_type(widget)[..], b"Tx" | b"Ch")
}

/// Draws a text field or list anew with its value.
pub(crate) fn draw(widget: &Object) {
    let Some(area) = Area::of(widget) else {
        return;
    };
    let pdf = widget.pdf();
    let (width, height) = (area.width, area.height);
    let form = pdf.parse("<</Type/XObject/Subtype/Form>>");
    let matrix = match turn(widget) {
        90 => Some([0.0, 1.0, -1.0, 0.0, height, 0.0]),
        180 => Some([-1.0, 0.0, 0.0, -1.0, width, height]),
        270 => Some([0.0, -1.0, 1.0, 0.0, 0.0, width]),
        _ => None,
    };
    if let Some(matrix) = matrix {
        form.put("Matrix", pdf.numbers(&matrix));
    }
    form.put("BBox", pdf.numbers(&[0.0, 0.0, width, height]));
    let mut content = String::new();
    let (outline, border, kind) = border(widget);
    let paint = |color: Rgb, operator: &str| {
        format!(
            "{} {} {} {operator}",
            number(color.red),
            number(color.green),
            number(color.blue)
        )
    };
    if let Some(back) = color(widget.get("MK").and_then(|traits| traits.get("BG"))) {
        content += &format!(
            "q {} 0 0 {} {} re f Q\n",
            paint(back, "rg"),
            number(width),
            number(height)
        );
    }
    if let Some(outline) = outline
        && border > 0.0
    {
        let color = paint(outline, "RG");
        let (half, border) = (number(border / 2.0), number(border));
        content += &match &kind[..] {
            b"U" => format!(
                "q {color} {border} w 0 {half} m {} {half} l S Q\n",
                number(width)
            ),
            _ => format!(
                "q {color} {border} w {}{half} {half} {} {} re S Q\n",
                if kind == b"D" { "[3] 0 d " } else { "" },
                number(width - 2.0 * half.parse().unwrap_or(0.0)),
                number(height - 2.0 * half.parse().unwrap_or(0.0)),
            ),
        };
    }
    content.push_str("/Tx BMC\n");
    let fonts = area.text(pdf, widget, &mut content);
    content.push_str("EMC\n");
    let resources = pdf.dict();
    if let Some(fonts) = fonts {
        resources.put("Font", fonts);
    }
    form.put("Resources", resources);
    put_form(widget, None, &form, content);
}

/// A box to put text in, with its border inside.
struct Area {
    width: f32,
    height: f32,
    inset: f32,
}

impl Area {
    /// The box of `widget`, as wide and high as its text sees it.
    fn of(widget: &Object) -> Option<Self> {
        let [x0, y0, x1, y1] = widget.get("Rect")?.numbers()?;
        let (mut width, mut height) = ((x1 - x0).abs() as f32, (y1 - y0).abs() as f32);
        if matches!(turn(widget), 90 | 270) {
            std::mem::swap(&mut width, &mut height);
        }
        let (_, border, kind) = border(widget);
        // A raised or sunken border takes twice the room.
        let raised = matches!(&kind[..], b"B" | b"I");
        let border = if raised { 2.0 * border } else { border };
        Some(Self {
            width,
            height,
            inset: border.max(1.0),
        })
    }

    /// The least room beside the text, which is clear of the border.
    fn least_pad(&self) -> f32 {
        2.0 * self.inset
    }

    /// The room beside the text, less in a narrow box.
    fn pad(&self) -> f32 {
        PAD.min(PAD_SHARE * self.width).max(self.least_pad())
    }

    /// Adds the field's text and returns the fonts it takes.
    fn text(&self, pdf: &Pdf, widget: &Object, content: &mut String) -> Option<Object> {
        let flags = flags(widget);
        let is_choice = field_type(widget) == b"Ch";
        let list = is_choice && flags & COMBO == 0;
        let style = text_style(&default_appearance(widget));
        let (font, bold, italic) = family(&style.font);
        let mut setting = Setting {
            font,
            own: own_font(widget, &style.font),
            size: style.size,
            color: style.color.unwrap_or(Rgb::BLACK),
            align: align(widget),
            line_height: 1.15,
            wrap: None,
        };
        let pad = if list { self.least_pad() } else { self.pad() };
        let (room, tall) = (
            (self.width - 2.0 * pad).max(1.0),
            (self.height - 2.0 * self.inset).max(1.0),
        );
        let run = |text: String| {
            [TextRun {
                text,
                bold,
                italic,
                ..TextRun::default()
            }]
        };
        let clip = format!(
            "q {i} {i} {} {} re W n\n",
            number(self.width - 2.0 * self.inset),
            number(self.height - 2.0 * self.inset),
            i = number(self.inset),
        );
        if list {
            content.push_str(&clip);
            let fonts = self.list(pdf, widget, content, &mut setting, room, run);
            content.push_str("Q\n");
            return Some(fonts);
        }
        let mut text = value(widget);
        if is_choice
            && let Some((_, shown)) = options(widget)
                .into_iter()
                .find(|(value, _)| *value == text)
        {
            text = shown;
        }
        if flags & PASSWORD != 0 && !is_choice {
            text = "*".repeat(text.chars().count());
        }
        if text.is_empty() {
            return None;
        }
        let limit = widget
            .get_inheritable("MaxLen")
            .and_then(|limit| limit.int());
        let multiline = flags & MULTILINE != 0 && !is_choice;
        if let Some(cells) = limit.filter(|limit| flags & COMB != 0 && *limit > 0)
            && !multiline
            && !is_choice
        {
            return Some(self.comb(pdf, content, &setting, &run(text), cells, &clip));
        }
        if multiline {
            setting.wrap = Some(room);
            if setting.size <= 0.0 {
                // As large as fits, within reason.
                setting.size = 12.0;
                while setting.size > 4.0
                    && typeset::set(pdf, &run(text.clone()), &setting, room).height > tall
                {
                    setting.size -= 0.5;
                }
            }
            let set = typeset::set(pdf, &run(text), &setting, room);
            content.push_str(&clip);
            *content += &format!(
                "1 0 0 1 {} {} cm\n{}Q\n",
                number(pad),
                number(self.height - self.least_pad()),
                set.content
            );
            return Some(set.fonts);
        }
        let text = text.replace(['\r', '\n'], " ");
        if setting.size <= 0.0 {
            setting.size = 10.0;
            let wide = typeset::set(pdf, &run(text.clone()), &setting, room).width / 10.0;
            setting.size = (tall / 1.2).min(room / wide.max(0.01)).clamp(4.0, 144.0);
        }
        let mut pad = pad;
        let mut set = typeset::set(pdf, &run(text.clone()), &setting, room);
        if set.width > room {
            // Text that nearly fills the box takes some of the room beside it.
            pad = ((self.width - set.width) / 2.0).clamp(self.least_pad(), pad);
            set = typeset::set(pdf, &run(text), &setting, self.width - 2.0 * pad);
        }
        content.push_str(&clip);
        *content += &format!(
            "1 0 0 1 {} {} cm\n{}Q\n",
            number(pad),
            number(self.top_for(setting.size)),
            set.content
        );
        Some(set.fonts)
    }

    /// Where a single line's top goes, so its capitals are in the middle.
    fn top_for(&self, size: f32) -> f32 {
        (self.height - CAPITAL * size) / 2.0 + typeset::BASELINE * size
    }

    /// One character in the middle of each of `cells` cells.
    fn comb(
        &self,
        pdf: &Pdf,
        content: &mut String,
        setting: &Setting,
        runs: &[TextRun],
        cells: i32,
        clip: &str,
    ) -> Object {
        let cell = self.width / cells as f32;
        let mut setting = setting.clone();
        if setting.size <= 0.0 {
            setting.size = ((self.height - 2.0 * self.inset) / 1.2).clamp(4.0, 144.0);
        }
        setting.align = Align::Center;
        let fonts = pdf.dict();
        content.push_str(clip);
        let top = number(self.top_for(setting.size));
        let characters = runs.iter().flat_map(|run| run.text.chars());
        for (index, character) in characters.take(cells as usize).enumerate() {
            let run = TextRun {
                text: character.to_string(),
                ..runs[0].clone()
            };
            let set = typeset::set(pdf, &[run], &setting, cell);
            for (name, font) in set.fonts.entries() {
                // Cells may take different letters of one font.
                let own = match String::from_utf8_lossy(&name) {
                    known if fonts.get(&name).is_some() && known.starts_with('F') => {
                        format!("{known}x{index}")
                    }
                    known => known.into_owned(),
                };
                fonts.put(&own, font);
                let drawn = set.content.replace(
                    &format!("/{} ", String::from_utf8_lossy(&name)),
                    &format!("/{own} "),
                );
                *content += &format!(
                    "q 1 0 0 1 {} {top} cm\n{drawn}Q\n",
                    number(index as f32 * cell)
                );
            }
        }
        content.push_str("Q\n");
        fonts
    }

    /// The lines of a list, those chosen on a blue background.
    fn list(
        &self,
        pdf: &Pdf,
        widget: &Object,
        content: &mut String,
        setting: &mut Setting,
        room: f32,
        run: impl Fn(String) -> [TextRun; 1],
    ) -> Object {
        if setting.size <= 0.0 {
            setting.size = 12.0;
        }
        let chosen: Vec<String> = match widget.get_inheritable("V") {
            Some(value) if value.is_array() => {
                value.items().iter().filter_map(Object::text).collect()
            }
            _ => vec![value(widget)],
        };
        let line = setting.size * setting.line_height;
        let options = options(widget);
        let fit = ((self.height - 2.0 * self.inset) / line).max(1.0);
        let place = options
            .iter()
            .position(|(value, _)| chosen.contains(value))
            .unwrap_or(0);
        let mut top = widget
            .get_inheritable("TI")
            .and_then(|top| top.int())
            .map_or(0, |top| top.max(0) as usize);
        // The choice is in view.
        if place < top || place as f32 >= top as f32 + fit.floor() {
            top = (place + 1).saturating_sub(fit as usize);
        }
        let shown: Vec<&(String, String)> =
            options.iter().skip(top).take(fit.ceil() as usize).collect();
        for (index, (value, _)) in shown.iter().enumerate() {
            if chosen.contains(value) {
                *content += &format!(
                    "0.6 0.75 0.86 rg {} {} {} {} re f\n",
                    number(self.inset),
                    number(self.height - self.inset - (index + 1) as f32 * line),
                    number(self.width - 2.0 * self.inset),
                    number(line)
                );
            }
        }
        let lines: Vec<&str> = shown.iter().map(|(_, text)| text.as_str()).collect();
        let set = typeset::set(pdf, &run(lines.join("\n")), setting, room);
        *content += &format!(
            "1 0 0 1 {} {} cm\n{}",
            number(2.0 * self.inset),
            number(self.height - self.inset - 0.1 * setting.size),
            set.content
        );
        set.fonts
    }
}

/// The standard font most like the one a form names, and its style.
fn family(name: &str) -> (Font, bool, bool) {
    let lower = name.to_ascii_lowercase();
    let has = |parts: &[&str]| parts.iter().any(|part| lower.contains(part));
    let font = if has(&["cour", "cobo", "coob", "cobi", "mono"]) {
        Font::Courier
    } else if has(&["tim", "tiro", "tibo", "tiit", "tibi", "serif", "roman"]) && !has(&["sans"]) {
        Font::Times
    } else {
        Font::Helvetica
    };
    (
        font,
        has(&["bold", "hebo", "cobo", "tibo", "bobl", "tibi", "cobi"]),
        has(&[
            "ital", "obli", "heob", "coob", "tiit", "tibi", "bobl", "cobi",
        ]),
    )
}

/// The form's font called `name`, if text can be set in it as it is.
fn own_font(widget: &Object, name: &str) -> Option<OwnFont> {
    if name.is_empty() {
        return None;
    }
    let of = |holder: Option<Object>| holder?.get("Font")?.get(name);
    let look = || widget.get("AP")?.get("N")?.get("Resources");
    let object = of(widget.get_inheritable("DR"))
        .or_else(|| of(widget.pdf().catalog().get("AcroForm")?.get("DR")))
        .or_else(|| of(look()))?;
    let kind = object.get("Subtype")?.name()?;
    if !matches!(&kind[..], b"Type1" | b"TrueType" | b"MMType1") {
        return None;
    }
    let base = String::from_utf8_lossy(&object.get("BaseFont")?.name()?).into_owned();
    if matches!(base.as_str(), "ZapfDingbats" | "Symbol") {
        return None;
    }
    let embedded = object.get("FontDescriptor").is_some_and(|descriptor| {
        ["FontFile", "FontFile2", "FontFile3"]
            .iter()
            .any(|key| descriptor.get(key).is_some())
    });
    let mut latin = false;
    match object.get("Encoding") {
        Some(encoding) if encoding.is_dict() => {
            let base = encoding.get("BaseEncoding").and_then(|base| base.name());
            latin = base.as_deref() == Some(b"WinAnsiEncoding");
            let mut code = 0;
            let differences = encoding.get("Differences").map(|list| list.items());
            for item in differences.unwrap_or_default() {
                if let Some(start) = item.int() {
                    code = start;
                    continue;
                }
                // Quotes and grave accents differ harmlessly.
                if (32..127).contains(&code) && !matches!(code, 39 | 96) && embedded {
                    return None;
                }
                latin |= item.name().as_deref() == Some(b"breve");
                code += 1;
            }
        }
        Some(encoding) => latin = encoding.name()? == b"WinAnsiEncoding",
        // The font's own, which only a font that comes with it knows.
        None if embedded => return None,
        None => {}
    }
    let mut widths = vec![0.0; 256];
    match object.get("Widths") {
        Some(list) => {
            let first = object.get("FirstChar").and_then(|first| first.int());
            let first = first.unwrap_or(0).max(0) as usize;
            for (width, known) in widths.iter_mut().skip(first).zip(list.all_numbers()) {
                *width = known as f32 / 1000.0;
            }
        }
        None => {
            widths = measure::widths(&object).ok()?;
        }
    }
    Some(OwnFont {
        name: name.to_owned(),
        object,
        widths: Arc::new(widths),
        latin,
    })
}
