//! The window on a phone or tablet: the document to read and edit, or its Markdown, with a format bar above the keyboard.

use iced::{Point, Size};

use super::ends::{End, Ends, Touched};
use super::*;
use crate::ui::dropdown::{self, Entry};
use crate::ui::phone::{self, Find};
use crate::ui::touch::{Gesture, Gestures, Through};

/// How much a pinch changes the text's size by at a time.
const STEP: f32 = 1.15;
const TOOL: f32 = 44.0;

#[derive(Debug, Clone)]
pub enum TouchMessage {
    Gesture(Gesture),
    /// On the bars and panels, which scroll by themselves.
    Ignored,
    Finger(Touched),
    /// Edits the document, from the top of what shows, or from the place found there.
    Begin,
    Begun(Option<leaf::Spot>),
    /// The place a finger that pressed beside the text was nearest to.
    Beside(Option<leaf::Spot>),
    /// The word a finger rests on, and where it then goes.
    Held(Option<leaf::Spot>),
    HeldTo(Option<leaf::Spot>),
    Done,
    /// Edits the Markdown's source, or goes back to the document.
    Edit(bool),
    Undo(bool),
    Search,
    Find(Find),
    More(bool),
    Style(inline::Toggle),
    Format(block::Format),
    Rule,
    InsertTable,
    Table(table::Edit),
    Link,
    LinkEdit(LinkEdit),
}

pub(super) struct Touch {
    room: Size,
    insets: Padding,
    /// What a pinch has yet to change the text's size by.
    pinched: f32,
    searching: bool,
    more: bool,
    /// The address being typed for a link.
    linking: Option<String>,
    /// Where a finger last went down, in the window.
    down: Point,
    /// Where a finger began to rest, in the page.
    rested: Option<Point>,
    /// The end of the selection that stays as a finger drags the other, or the word it began at.
    fixed: Option<(usize, std::ops::Range<usize>)>,
}

impl Touch {
    pub(super) fn screen(&self) -> (Size, Padding) {
        (self.room, self.insets)
    }
}

fn touch(message: TouchMessage) -> Message {
    Message::Touch(message)
}

fn ignored(_: Gesture) -> Message {
    touch(TouchMessage::Ignored)
}

/// What a style puts around text.
fn marks(toggle: inline::Toggle) -> &'static str {
    match toggle {
        inline::Toggle::Strong => "**",
        inline::Toggle::Emphasis => "*",
        inline::Toggle::Strikethrough => "~~",
        inline::Toggle::Code => "`",
    }
}

/// What starts an empty line in a format, and what follows the caret there.
fn start_of(format: block::Format) -> (String, &'static str) {
    let start = match format {
        block::Format::Heading(level) => match level {
            Some(level) => format!("{} ", "#".repeat(usize::from(level))),
            None => String::new(),
        },
        block::Format::List(block::List::Bullet) => "- ".to_owned(),
        block::Format::List(block::List::Numbered) => "1. ".to_owned(),
        block::Format::List(block::List::Task) => "- [ ] ".to_owned(),
        block::Format::Quote => "> ".to_owned(),
        block::Format::Code => return ("```\n".to_owned(), "\n```"),
    };
    (start, "")
}

/// The word of `text` at byte `at`.
fn word(text: &str, at: usize) -> std::ops::Range<usize> {
    let letter = |letter: &char| letter.is_alphanumeric() || matches!(letter, '\'' | '’');
    let length = |letters: &mut dyn Iterator<Item = char>| -> usize {
        letters.take_while(letter).map(char::len_utf8).sum()
    };
    let before = length(&mut text[..at].chars().rev());
    let after = length(&mut text[at..].chars());
    at - before..at + after
}

/// The link or else the word of `leaf` at its shown byte `at`.
fn link_around(leaf: &inline::Leaf, markdown: &str, at: usize) -> std::ops::Range<usize> {
    if leaf.is_empty() {
        return at..at;
    }
    let text = &leaf.text;
    let word = word(text, at.min(text.len()));
    let Some(link) = leaf.link_of(markdown, word.clone()) else {
        return word;
    };
    let same = |range: &std::ops::Range<usize>| {
        leaf.link_of(markdown, range.clone()).as_ref() == Some(&link)
    };
    let mut around = word;
    loop {
        let before = leaf::previous(text, around.start, false)..around.end;
        if before == around || !same(&before) {
            break;
        }
        around = before;
    }
    loop {
        let after = around.start..leaf::next(text, around.end, false);
        if after == around || !same(&after) {
            break;
        }
        around = after;
    }
    around
}

fn find(
    find: leaf::Find,
    then: impl Fn(Option<leaf::Spot>) -> Message + Send + 'static,
) -> Task<Message> {
    iced::advanced::widget::operate(find).map(then)
}

impl MarkdownWindow {
    /// Shows the window for fingers, in a screen of `room` with `insets` covered by the system.
    pub fn set_room(&mut self, room: Size, insets: Padding) -> Task<Message> {
        let now = self.touch.get_or_insert(Touch {
            room,
            insets,
            pinched: 1.0,
            searching: false,
            more: false,
            linking: None,
            down: Point::ORIGIN,
            rested: None,
            fixed: None,
        });
        let changed = (now.room, now.insets) != (room, insets);
        (now.room, now.insets) = (room, insets);
        if changed {
            self.show_caret()
        } else {
            Task::none()
        }
    }

    /// Closes what is open over the text; `None` once nothing is.
    pub fn back(&mut self) -> Option<Task<Message>> {
        let touch = self.touch.as_mut()?;
        if std::mem::take(&mut touch.more) {
            return Some(Task::none());
        }
        let linking = |inline: &Inline| inline.linking.is_some();
        if touch.linking.is_some() || self.inline.as_ref().is_some_and(linking) {
            return Some(self.touch_update(TouchMessage::LinkEdit(LinkEdit::Cancel)));
        }
        if touch.searching {
            return Some(self.touch_update(TouchMessage::Find(Find::Close)));
        }
        if self.export_open() {
            return Some(self.update(Message::ExportCancel));
        }
        if self.inspector {
            return Some(self.update(Message::ToggleInspector));
        }
        if self.inline.is_some() {
            return Some(self.touch_update(TouchMessage::Done));
        }
        self.source_shown
            .then(|| self.touch_update(TouchMessage::Edit(false)))
    }

    pub(super) fn touch_update(&mut self, message: TouchMessage) -> Task<Message> {
        let in_place = self.edits_in_place();
        let Some(touch) = &mut self.touch else {
            return Task::none();
        };
        let edited = match message {
            TouchMessage::Ignored => return Task::none(),
            TouchMessage::Gesture(Gesture::Pinch { factor, .. }) => {
                touch.pinched *= factor;
                let closer = touch.pinched >= STEP;
                if !closer && touch.pinched > 1.0 / STEP {
                    return Task::none();
                }
                touch.pinched = 1.0;
                return self.zoom_reading(closer);
            }
            TouchMessage::Gesture(Gesture::HoldStart(at)) if in_place => {
                touch.rested = Some(at);
                let held = |spot| self::touch(TouchMessage::Held(spot));
                return find(leaf::Find::near(touch.down), held);
            }
            TouchMessage::Gesture(Gesture::HoldMove(at)) => {
                let (Some(rested), Some(_)) = (touch.rested, &touch.fixed) else {
                    return Task::none();
                };
                let held = |spot| self::touch(TouchMessage::HeldTo(spot));
                return find(leaf::Find::near(touch.down + (at - rested)), held);
            }
            TouchMessage::Gesture(_) => return Task::none(),
            TouchMessage::Finger(Touched::Down(at)) => {
                touch.down = at;
                return Task::none();
            }
            TouchMessage::Finger(Touched::Grabbed { first }) => {
                let fixed = self.selected_ends().map(|[start, end]| {
                    let (index, at) = if first { end } else { start };
                    (index, at..at)
                });
                if let Some(touch) = &mut self.touch {
                    touch.fixed = fixed;
                }
                return Task::none();
            }
            TouchMessage::Finger(Touched::Dragged(spot)) | TouchMessage::HeldTo(Some(spot)) => {
                return self.drag_to(&spot);
            }
            TouchMessage::Finger(Touched::Released(line)) => {
                (touch.fixed, touch.rested) = (None, None);
                let at = line.unwrap_or(touch.down);
                let selects = self.selected_ends().is_some();
                if self.inline.is_some() {
                    ui::mobile::show_edit_menu(at, selects);
                }
                return Task::none();
            }
            TouchMessage::Held(Some(spot)) => return self.hold(spot),
            TouchMessage::Begin if in_place => {
                let top = leaf::Find::first_shown(self.scroll_id.clone());
                return find(top, |spot| self::touch(TouchMessage::Begun(spot)));
            }
            TouchMessage::Begun(Some(spot)) => {
                return self.place_caret(spot.index, spot.offset);
            }
            // A document without a paragraph has nowhere for a caret.
            TouchMessage::Begin | TouchMessage::Begun(None) => {
                return self.touch_update(TouchMessage::Edit(true));
            }
            TouchMessage::Beside(Some(spot)) if self.inline.is_some() => {
                return self.place_caret(spot.index, spot.offset);
            }
            TouchMessage::Beside(_) | TouchMessage::Held(None) | TouchMessage::HeldTo(None) => {
                return Task::none();
            }
            TouchMessage::Done => {
                let stop = self.stop_inline();
                return Task::batch([stop, self.save()]);
            }
            TouchMessage::More(open) => {
                touch.more = open;
                return Task::none();
            }
            TouchMessage::Edit(edit) => {
                (touch.searching, touch.linking) = (false, None);
                let stop = self.stop_inline();
                let clear = self.update(Message::SearchChanged(String::new()));
                return Task::batch([stop, clear, self.edit_reading(edit)]);
            }
            TouchMessage::Undo(redo) => self.undo(redo),
            TouchMessage::Search => {
                touch.searching = true;
                let stop = self.stop_inline();
                return Task::batch([stop, operation::focus(self.search_id.clone())]);
            }
            TouchMessage::Find(find) => {
                let message = match find {
                    Find::Typed(query) => Message::SearchChanged(query),
                    Find::Next => Message::NextMatch,
                    Find::Previous => Message::PreviousMatch,
                    Find::Close => {
                        touch.searching = false;
                        Message::SearchChanged(String::new())
                    }
                };
                return self.update(message);
            }
            edit if self.inline.is_some() => {
                return Task::batch([self.edit_in_place(edit), self.show_caret()]);
            }
            TouchMessage::Style(toggle) => self.style_source(toggle),
            TouchMessage::Format(format) => self.format_source(format),
            TouchMessage::Rule => self.insert_lines("---", None),
            TouchMessage::InsertTable => {
                let (written, _) = table::Table::empty(3, 2).write();
                self.insert_lines(&written, Some(2))
            }
            TouchMessage::Table(edit) => self.on_selection(false, |window| window.edit_table(edit)),
            TouchMessage::Link => {
                let mut address = None;
                let task = self.on_selection(true, |window| {
                    let _ = window.open_link();
                    let inline = window.inline.as_mut();
                    address = inline.and_then(|inline| inline.linking.take());
                    Task::none()
                });
                if let Some(touch) = &mut self.touch {
                    touch.linking = address.or_else(|| Some(String::new()));
                }
                return Task::batch([task, operation::focus(self.link_id.clone())]);
            }
            TouchMessage::LinkEdit(LinkEdit::Typed(address)) => {
                touch.linking = Some(address);
                return Task::none();
            }
            TouchMessage::LinkEdit(edit) => {
                let typed = touch.linking.take().unwrap_or_default();
                match edit {
                    LinkEdit::Cancel => Task::none(),
                    edit => self.link_source(typed, edit),
                }
            }
        };
        // Pressing a button took the keyboard from the text.
        Task::batch([edited, operation::focus(self.editor_id.clone())])
    }

    /// Whether the document's own text can be edited, and not only its source.
    fn edits_in_place(&self) -> bool {
        self.kind == Kind::Markdown && !self.source_shown && self.is_readable()
    }

    /// Does what a button of the bar says to the paragraph being edited.
    fn edit_in_place(&mut self, message: TouchMessage) -> Task<Message> {
        match message {
            TouchMessage::Style(toggle) => self.inline_edit(leaf::Edit::Style(toggle)),
            TouchMessage::Format(format) => self.reformat(format),
            TouchMessage::Rule if self.make_room() => self.insert_rule(),
            TouchMessage::InsertTable if self.make_room() => self.insert_table(),
            TouchMessage::Table(edit) => self.edit_table(edit),
            TouchMessage::Link => {
                let markdown = self.markdown();
                let Some(inline) = &mut self.inline else {
                    return Task::none();
                };
                if inline.reach.is_none() && inline.selection().is_empty() {
                    let around = link_around(&inline.leaf, &markdown, inline.caret);
                    inline.anchor = (!around.is_empty()).then_some(around.start);
                    inline.caret = around.end;
                }
                let link = self.touch_formats().link.flatten();
                if let Some(inline) = &mut self.inline {
                    inline.linking = Some(link.unwrap_or_default());
                }
                operation::focus(self.link_id.clone())
            }
            TouchMessage::LinkEdit(LinkEdit::Apply) => {
                let Some(inline) = &mut self.inline else {
                    return Task::none();
                };
                let typed = inline.linking.clone().unwrap_or_default();
                let bare = inline.reach.is_none() && inline.selection().is_empty();
                if !bare || typed.trim().is_empty() {
                    return self.link_edit(LinkEdit::Apply);
                }
                let shown = typed.trim().to_owned();
                let length = shown.len();
                let insert = self.inline_edit(leaf::Edit::Insert(shown));
                if let Some(inline) = &mut self.inline {
                    inline.anchor = inline.caret.checked_sub(length);
                    inline.linking = Some(typed);
                }
                let link = self.link_edit(LinkEdit::Apply);
                if let Some(inline) = &mut self.inline {
                    inline.anchor = None;
                }
                Task::batch([insert, link])
            }
            TouchMessage::LinkEdit(edit) => self.link_edit(edit),
            _ => Task::none(),
        }
    }

    /// Makes the paragraph being edited, or a new one after it, empty for something else to take its place.
    fn make_room(&mut self) -> bool {
        let Some(inline) = self.inline.as_mut().filter(|inline| inline.reach.is_none()) else {
            return false;
        };
        if !inline.leaf.is_empty() {
            inline.caret = inline.leaf.text.len();
            inline.anchor = None;
            let _ = self.inline_edit(leaf::Edit::Split { hard: false });
        }
        let markdown = self.markdown();
        (self.inline.as_ref()).is_some_and(|inline| inline.leaf.to_rule(&markdown).is_some())
    }

    fn place_caret(&mut self, index: usize, offset: usize) -> Task<Message> {
        if self.source.is_none() {
            self.source = Some(source::Source::new(&self.text, self.editing.vim));
        }
        let task = self.enter(index, |leaf| offset.min(leaf.text.len()), None);
        Task::batch([task, self.show_caret()])
    }

    /// A finger pressed between the paragraphs or below them.
    pub(super) fn touch_beside(&mut self) -> Task<Message> {
        let Some(touch) = &self.touch else {
            return Task::none();
        };
        let beside = |spot| self::touch(TouchMessage::Beside(spot));
        find(leaf::Find::near(touch.down), beside)
    }

    /// Selects the word a finger rests on.
    fn hold(&mut self, spot: leaf::Spot) -> Task<Message> {
        let task = self.place_caret(spot.index, spot.offset);
        let Some(inline) = &mut self.inline else {
            return task;
        };
        // An empty paragraph may have gone as this one was come to, and its place with it.
        if inline.index == spot.index && spot.word.end <= inline.leaf.text.len() {
            inline.anchor = Some(spot.word.start).filter(|start| *start != spot.word.end);
            inline.caret = spot.word.end;
        }
        let word = match inline.anchor {
            Some(start) => start..inline.caret,
            None => inline.caret..inline.caret,
        };
        let fixed = Some((inline.index, word));
        if let Some(touch) = &mut self.touch {
            touch.fixed = fixed;
        }
        task
    }

    /// Takes the selection from its fixed end to `spot`.
    fn drag_to(&mut self, spot: &leaf::Spot) -> Task<Message> {
        let Some((index, fixed)) = self.touch.as_ref().and_then(|touch| touch.fixed.clone()) else {
            return Task::none();
        };
        let to = (spot.index, spot.offset);
        if to == (index, fixed.start) && fixed.is_empty() {
            return Task::none();
        }
        let after = to >= (index, fixed.start);
        let from = if after { fixed.start } else { fixed.end };
        let offset = if spot.index == index && after {
            spot.offset.max(fixed.end)
        } else {
            spot.offset
        };
        let enter = match &self.inline {
            Some(inline) if inline.index == index => Task::none(),
            _ => self.enter(index, |leaf| from.min(leaf.text.len()), None),
        };
        let reach = self.swept(spot.index, offset);
        let Some(inline) = self.inline.as_mut().filter(|inline| inline.index == index) else {
            return enter;
        };
        let length = inline.leaf.text.len();
        if spot.index == index {
            inline.reach = None;
            inline.caret = offset.min(length);
        } else if reach.is_some() {
            inline.reach = reach;
            inline.caret = if spot.index > index { length } else { 0 };
        } else {
            return enter;
        }
        inline.anchor = Some(from.min(length)).filter(|from| *from != inline.caret);
        inline.typing = None;
        enter
    }

    /// The selection's ends in the document, the first of them first.
    fn selected_ends(&self) -> Option<[End; 2]> {
        let inline = self.inline.as_ref()?;
        if inline.leaf.place.whole {
            return None;
        }
        if let Some((first, last)) = inline.ends() {
            return Some([first, last]);
        }
        let selection = inline.selection();
        (!selection.is_empty()).then_some([
            (inline.index, selection.start),
            (inline.index, selection.end),
        ])
    }

    /// What the bar says of the selection, or of the caret's place.
    fn touch_formats(&self) -> Formats {
        let none = Formats {
            styles: None,
            link: None,
            kinds: Vec::new(),
            linking: None,
            rule: false,
        };
        let Some(inline) = &self.inline else {
            return none;
        };
        let markdown = self.markdown();
        if self.selected_ends().is_some() {
            return self.selected_formats(&markdown).unwrap_or(none);
        }
        let kinds: Vec<_> = (block::kinds(&self.items).get(inline.index).copied())
            .into_iter()
            .collect();
        let bare =
            |kind: &block::Kind| kind.list.is_none() && !(kind.table || kind.code || kind.whole);
        let rule = kinds.iter().all(bare);
        if inline.leaf.place.code || inline.leaf.place.whole {
            return Formats {
                kinds,
                rule,
                ..none
            };
        }
        let typing = inline.typing.clone();
        let style = typing.unwrap_or_else(|| inline.leaf.style_at(inline.caret));
        let around = link_around(&inline.leaf, &markdown, inline.caret);
        Formats {
            styles: Some(inline::Toggle::ALL.map(|toggle| toggle.get(&style))),
            link: Some(inline.leaf.link_of(&markdown, around)),
            kinds,
            linking: None,
            rule,
        }
    }

    /// Where the editor's selection starts and ends, in bytes of its text. The editor tells only where the caret is, so
    /// the other end is where the caret lands when a selection on to the end of the text is dropped.
    fn source_selection(&mut self) -> Option<std::ops::Range<usize>> {
        use iced::widget::text_editor::{Action, Motion};
        let editor = &mut self.source.as_mut()?.editor;
        let text = editor.text();
        let caret = offset_of(&text, editor.position());
        let back = if ui::dir::text_is_rtl(text.split('\n').next_back().unwrap_or_default()) {
            Motion::Right
        } else {
            Motion::Left
        };
        for action in [Action::Select(Motion::DocumentEnd), Action::Move(back)] {
            editor.update(source_editor::Message::Action(action));
        }
        let landed = offset_of(&text, editor.position());
        // From the very end it landed a character before it.
        let last =
            (text[landed..].chars().next()).filter(|last| landed + last.len_utf8() == text.len());
        let other = match last {
            Some(last) if caret != landed && (last != '\n' || caret == text.len()) => text.len(),
            _ => landed,
        };
        let selection = caret.min(other)..caret.max(other);
        self.select_source(&text, selection.clone());
        Some(selection)
    }

    fn select_source(&mut self, markdown: &str, range: std::ops::Range<usize>) {
        if let Some(source) = &mut self.source {
            source.editor.select(
                position_of(markdown, range.start.min(markdown.len())),
                position_of(markdown, range.end.min(markdown.len())),
            );
        }
    }

    /// Does `act` with the editor's selection, or the word at its caret, selected in the document. With `stays`, what
    /// was selected is selected again.
    fn on_selection(
        &mut self,
        stays: bool,
        act: impl FnOnce(&mut Self) -> Task<Message>,
    ) -> Task<Message> {
        let Some(selection) = self.source_selection() else {
            return Task::none();
        };
        let catch_up = self.show(&self.markdown(), false);
        let markdown = self.markdown();
        let Some((index, leaf)) = self.locate(&markdown, selection.start) else {
            return catch_up;
        };
        let (from, to) = (leaf.to_shown(selection.start), leaf.to_shown(selection.end));
        let last = self
            .locate(&markdown, selection.end)
            .filter(|(last, _)| *last > index);
        let chosen = match &last {
            Some(_) => from..leaf.text.len(),
            None if selection.is_empty() => word(&leaf.text, from),
            None => from..to,
        };
        self.sessions += 1;
        self.inline = Some(Inline {
            index,
            leaf,
            caret: chosen.end,
            anchor: Some(chosen.start).filter(|start| *start != chosen.end),
            arrive: None,
            session: self.sessions,
            typing: None,
            reach: last.map(|(last, leaf)| (last, leaf.to_shown(selection.end))),
            dragging: false,
            linking: None,
            describing: None,
            bar: false,
        });
        let task = act(self);
        let markdown = self.markdown();
        if let Some(inline) = self.inline.take() {
            let place = |at: usize| inline.leaf.to_source(at.min(inline.leaf.text.len()));
            let selected = if !stays {
                let at = place(inline.caret);
                at..at
            } else if selection.is_empty() {
                let at = place(from);
                at..at
            } else {
                let leaf = &inline.leaf;
                let shown = from.min(leaf.text.len());
                let mut start = place(from);
                // Marks right before the text stay out of the selection.
                while leaf.text[shown..].chars().next().is_some()
                    && markdown.is_char_boundary(start + 1)
                    && leaf.to_shown(start + 1) == shown
                {
                    start += 1;
                }
                let end = match inline.reach {
                    Some((last, offset)) => self
                        .paragraph(&markdown, last)
                        .map_or(start, |leaf| leaf.to_source(offset)),
                    None => place(to),
                };
                start..end.max(start)
            };
            self.select_source(&markdown, selected);
        }
        Task::batch([catch_up, task])
    }

    /// The caret's byte, if its line has no text.
    fn empty_line(&self) -> Option<usize> {
        let source = self.source.as_ref()?;
        let at = source.editor.position();
        (source.editor.line(at.line).trim().is_empty())
            .then(|| offset_of(&source.editor.text(), at))
    }

    /// Puts `text` at byte `at`, with the caret `caret` bytes into it.
    fn insert_source(&mut self, at: usize, text: String, caret: usize) -> Task<Message> {
        let change = inline::Change {
            range: at..at,
            text,
            caret: at + caret,
            leaf: None,
        };
        let Some(markdown) = self.splice(&change) else {
            return Task::none();
        };
        self.select_source(&markdown, change.caret..change.caret);
        Task::batch([self.redraw(), self.schedule()])
    }

    fn style_source(&mut self, toggle: inline::Toggle) -> Task<Message> {
        let Some(selection) = self.source_selection() else {
            return Task::none();
        };
        let markdown = self.markdown();
        if selection.is_empty() && word(&markdown, selection.start).is_empty() {
            let marks = marks(toggle);
            return self.insert_source(selection.start, marks.repeat(2), marks.len());
        }
        self.on_selection(true, |window| window.inline_edit(leaf::Edit::Style(toggle)))
    }

    fn format_source(&mut self, format: block::Format) -> Task<Message> {
        if let Some(at) = self.empty_line() {
            let (start, end) = start_of(format);
            let caret = start.len();
            return self.insert_source(at, start + end, caret);
        }
        self.on_selection(true, |window| window.reformat(format))
    }

    fn link_source(&mut self, typed: String, edit: LinkEdit) -> Task<Message> {
        let Some(selection) = self.source_selection() else {
            return Task::none();
        };
        let markdown = self.markdown();
        let bare = selection.is_empty() && word(&markdown, selection.start).is_empty();
        let address = typed.trim();
        if bare && !address.is_empty() && matches!(edit, LinkEdit::Apply) {
            let link = format!("[{address}](<{address}>)");
            let caret = link.len();
            return self.insert_source(selection.start, link, caret);
        }
        self.on_selection(true, |window| {
            if let Some(inline) = &mut window.inline {
                inline.linking = Some(typed);
            }
            window.link_edit(edit)
        })
    }

    /// Puts `lines` after the line the caret is on, with the caret `caret` bytes into them or else on a line after them.
    fn insert_lines(&mut self, lines: &str, caret: Option<usize>) -> Task<Message> {
        let Some(source) = &self.source else {
            return Task::none();
        };
        let markdown = source.editor.text();
        let at = block::line_end(&markdown, offset_of(&markdown, source.editor.position()));
        let before = &markdown[..at];
        let gap = match before.trim_end_matches(' ') {
            "" => "",
            before if before.ends_with("\n\n") => "",
            before if before.ends_with('\n') => "\n",
            _ => "\n\n",
        };
        let end = if markdown[at..].starts_with("\n\n") {
            ""
        } else {
            "\n"
        };
        let lines = lines.trim_end();
        let caret = gap.len() + caret.unwrap_or(lines.len() + 1);
        let text = format!("{gap}{lines}{end}");
        self.insert_source(at, text, caret)
    }

    /// What the bar of the table the editor's caret is in offers.
    fn source_table(&self) -> Option<TableBar> {
        let source = self.source.as_ref()?;
        let at = source.editor.position();
        if self.kind != Kind::Markdown || !source.editor.line(at.line).contains('|') {
            return None;
        }
        let markdown = source.editor.text();
        let at = offset_of(&markdown, at);
        let found = table::Table::find(&markdown, at)?;
        let (row, column) = found.spot(at)?;
        Some(TableBar {
            session: 0,
            align: found.aligns.get(column).copied().unwrap_or_default(),
            header: row == 0,
        })
    }

    // What is shown.

    pub(super) fn touch_view(&self, theme: &Theme) -> Option<Element<'_, Message>> {
        let touch = self.touch.as_ref()?;
        *self.theme.borrow_mut() = Some(theme.clone());
        let insets = touch.insets;
        // Made before the bar, which counts the matches.
        let page: Element<'_, Message> = if self.inspector {
            let content = container(self.inspector_view()).padding(20);
            phone::list(component::scroll(content).height(Fill), ignored)
        } else if self.source_shown {
            self.editing_view(Padding {
                top: 20.0,
                right: 20.0 + insets.right,
                bottom: 20.0,
                left: 20.0 + insets.left,
            })
        } else {
            let room = Padding {
                top: 20.0,
                right: 20.0 + insets.right,
                bottom: 20.0 + insets.bottom,
                left: 20.0 + insets.left,
            };
            let page = Gestures::new(self.reading_view(theme, room), |gesture| {
                self::touch(TouchMessage::Gesture(gesture))
            })
            .through(Through::Everything);
            Ends::new(page, ui::Scheme::of(theme).primary, |touched| {
                self::touch(TouchMessage::Finger(touched))
            })
            .selection(self.selected_ends())
            .holding(touch.rested.is_some())
            .into()
        };
        let edits = self.source_shown || self.inline.is_some();
        let bottom = if edits && !self.inspector {
            self.format_tools(touch)
        } else {
            phone::nothing()
        };
        let page = iced::widget::column![
            phone::top(self.touch_bar(touch), insets),
            container(page).height(Fill),
            bottom
        ];
        let page = container(page)
            .width(Fill)
            .height(Fill)
            .style(style::surface);
        let page: Element<'_, Message> = match &self.notice {
            Some(notice) => component::snackbar(page, notice, Message::DismissNotice),
            None => page.into(),
        };
        Some(match self.export.as_ref().filter(|choice| choice.open) {
            Some(choice) => self.export_dialog(page, choice),
            None => page,
        })
    }

    fn touch_bar<'a>(&'a self, now: &Touch) -> Vec<Element<'a, Message>> {
        let back = |message| phone::tool(Icon::ArrowBack, crate::fl!("menu-back"), message);
        if self.inspector {
            return vec![
                back(Message::ToggleInspector),
                phone::title(crate::fl!("markdown-inspector")),
            ];
        }
        if now.searching {
            let found = self.found.get();
            let count = match self.current {
                _ if self.query.trim().is_empty() => String::new(),
                Some(current) if found > 0 => crate::fl!(
                    "markdown-match",
                    current = (current.min(found - 1) + 1),
                    total = found
                ),
                _ => crate::fl!("markdown-not-found"),
            };
            return phone::search(self.search_id.clone(), &self.query, count, |find| {
                touch(TouchMessage::Find(find))
            });
        }
        let name = self
            .path
            .file_stem()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let search = phone::tool(
            Icon::Search,
            crate::fl!("markdown-search"),
            touch(TouchMessage::Search),
        );
        if self.source_shown || self.inline.is_some() {
            let done = if self.source_shown {
                TouchMessage::Edit(false)
            } else {
                TouchMessage::Done
            };
            let undo = |glyph, label, redo| {
                let works = self.can_undo(redo);
                phone::tool(
                    glyph,
                    label,
                    works.then_some(touch(TouchMessage::Undo(redo))),
                )
            };
            return vec![
                phone::tool(Icon::Check, crate::fl!("markup-note-done"), touch(done)),
                phone::title(name),
                undo(Icon::Undo, crate::fl!("pdf-undo"), false),
                undo(Icon::Redo, crate::fl!("pdf-redo"), true),
                search,
            ];
        }
        let edit = phone::tool(
            Icon::Edit,
            crate::fl!("menu-edit"),
            self.is_readable().then_some(touch(TouchMessage::Begin)),
        );
        let mut entries = vec![
            Entry::item(crate::fl!("assistant-title"), Message::ToggleAssistant)
                .icon(Icon::SmartToy),
            Entry::item(crate::fl!("settings-title"), Message::Settings).icon(Icon::Settings),
            Entry::divider(),
            Entry::item(crate::fl!("markdown-larger-text"), Message::ZoomIn).icon(Icon::ZoomIn),
            Entry::item(crate::fl!("markdown-smaller-text"), Message::ZoomOut).icon(Icon::ZoomOut),
            Entry::divider(),
        ];
        if self.edits_in_place() {
            let source = touch(TouchMessage::Edit(true));
            entries.push(
                Entry::item(crate::fl!("markdown-edit-source"), source).icon(Icon::EditDocument),
            );
        }
        entries.push(
            Entry::item(crate::fl!("markdown-inspector"), Message::ToggleInspector)
                .icon(Icon::Info),
        );
        if self.kind == Kind::Markdown && !self.items.is_empty() {
            entries.push(
                Entry::item(crate::fl!("markdown-export"), Message::Export).icon(Icon::FileExport),
            );
        }
        if self.is_readable() {
            entries
                .push(Entry::item(crate::fl!("common-share"), Message::Share).icon(Icon::Upload));
        }
        if !self.items.is_empty() {
            entries.push(Entry::item(crate::fl!("menu-print"), Message::Print).icon(Icon::Print));
        }
        entries.push(Entry::divider());
        entries.push(Entry::item(crate::fl!("action-open"), Message::Open).icon(Icon::FolderOpen));
        let more = dropdown::icon_menu(Icon::MoreVert, entries)
            .size(button::Size::Small)
            .tip(crate::fl!("app-toolbar-more"))
            .open(now.more, |open| touch(TouchMessage::More(open)));
        vec![
            back(Message::CloseWindow),
            phone::title(name),
            search,
            edit,
            more.into(),
        ]
    }

    /// The bar above the keyboard: formats, or the table the caret is in.
    fn format_tools<'a>(&'a self, now: &'a Touch) -> Element<'a, Message> {
        let _fixed = ui::dir::fixed();
        let linking = self
            .inline
            .as_ref()
            .and_then(|inline| inline.linking.as_ref());
        if let Some(address) = now.linking.as_ref().or(linking) {
            return self.link_tools(address, now.insets);
        }
        if self.kind == Kind::Text {
            return space_below(now.insets);
        }
        if let Some(here) = self.picture_bar() {
            return picture_tools(here, now.insets);
        }
        let here = match &self.inline {
            Some(_) if self.selected_ends().is_some() => None,
            Some(_) => self.table_bar(),
            None => self.source_table(),
        };
        if let Some(here) = here {
            let tools = table_tools(here, |edit| touch(TouchMessage::Table(edit)));
            return phone::bottom(tools, None, now.insets, ignored);
        }
        let here = self.inline.as_ref().map(|_| self.touch_formats());
        let tool = |glyph, label: String, message, works: bool, on: bool| -> Element<'a, Message> {
            button::icon_button(glyph)
                .named(label)
                .width(TOOL)
                .height(TOOL)
                .selected(on)
                .on_press_maybe(works.then_some(touch(message)))
                .into()
        };
        let styles = here.as_ref().map(|here| here.styles);
        let style = |glyph, label, toggle: inline::Toggle| {
            let on = styles.flatten().is_some_and(|on| {
                on[inline::Toggle::ALL
                    .iter()
                    .position(|it| *it == toggle)
                    .unwrap_or(0)]
            });
            let works = styles.is_none_or(|styles| styles.is_some());
            tool(glyph, label, TouchMessage::Style(toggle), works, on)
        };
        let allowed =
            |format| (here.as_ref()).is_none_or(|here| block::allowed(&here.kinds, format));
        let all = |format| (here.as_ref()).is_some_and(|here| block::all(&here.kinds, format));
        let levels = [None, Some(1), Some(2), Some(3)].map(|level| {
            let name = match level {
                Some(level) => crate::fl!("markdown-format-heading", level = level),
                None => crate::fl!("markdown-format-body"),
            };
            let format = block::Format::Heading(level);
            Entry::item(name, touch(TouchMessage::Format(format))).checked(all(format))
        });
        let headings = allowed(block::Format::Heading(None));
        let mut tools = Vec::new();
        if headings {
            let levels = dropdown::menu(crate::fl!("markup-text-style"), levels.into());
            tools.push(levels.into());
        }
        tools.extend([
            style(
                Icon::FormatBold,
                crate::fl!("markup-text-bold"),
                inline::Toggle::Strong,
            ),
            style(
                Icon::FormatItalic,
                crate::fl!("markup-text-italic"),
                inline::Toggle::Emphasis,
            ),
            style(
                Icon::FormatStrikethrough,
                crate::fl!("markup-style-strikethrough"),
                inline::Toggle::Strikethrough,
            ),
            style(
                Icon::Code,
                crate::fl!("markdown-format-code"),
                inline::Toggle::Code,
            ),
            tool(
                Icon::Link,
                crate::fl!("markdown-format-link"),
                TouchMessage::Link,
                here.as_ref().is_none_or(|here| here.link.is_some()),
                (here.as_ref()).is_some_and(|here| matches!(here.link, Some(Some(_)))),
            ),
            component::toolbar_divider(),
        ]);
        for (format, glyph, label) in BLOCKS {
            let format_it = TouchMessage::Format(format);
            tools.push(tool(
                glyph,
                label(),
                format_it,
                allowed(format),
                all(format),
            ));
        }
        tools.push(component::toolbar_divider());
        let inserts = here.as_ref().is_none_or(|here| here.rule);
        tools.push(tool(
            Icon::GridOn,
            crate::fl!("markdown-table-insert"),
            TouchMessage::InsertTable,
            inserts,
            false,
        ));
        tools.push(tool(
            Icon::HorizontalRule,
            crate::fl!("markdown-format-rule"),
            TouchMessage::Rule,
            inserts,
            false,
        ));
        let row = iced::widget::row(tools).spacing(4).align_y(Center);
        phone::bottom(row, None, now.insets, ignored)
    }

    fn link_tools<'a>(&'a self, address: &'a str, insets: Padding) -> Element<'a, Message> {
        let link = |edit| touch(TouchMessage::LinkEdit(edit));
        let field = text_input(&crate::fl!("markdown-format-link-address"), address)
            .id(self.link_id.clone())
            .align_x(ui::dir::input_align(address))
            .on_input(move |typed| link(LinkEdit::Typed(typed)))
            .on_submit(link(LinkEdit::Apply))
            .style(style::bare_field)
            .padding([12, 12])
            .size(Type::BodyLarge.size())
            .font(Type::BodyLarge.font(false));
        let follow = (!address.trim().is_empty() && self.inline.is_some()).then(|| {
            phone::tool(
                Icon::OpenInNew,
                crate::fl!("markdown-link-go"),
                Message::LinkClicked(address.trim().to_owned()),
            )
        });
        let tools = iced::widget::row![
            follow,
            phone::tool(
                Icon::Check,
                crate::fl!("markup-apply"),
                link(LinkEdit::Apply)
            ),
            phone::tool(
                Icon::LinkOff,
                crate::fl!("markdown-format-unlink"),
                link(LinkEdit::Remove)
            ),
            phone::tool(
                Icon::Close,
                crate::fl!("common-cancel"),
                link(LinkEdit::Cancel)
            ),
        ];
        phone::field_bar(field, tools, insets)
    }
}

/// The bar of the selected picture: its description, and a button that takes it out.
fn picture_tools<'a>(here: PictureBar, insets: Padding) -> Element<'a, Message> {
    let session = here.session;
    let field = text_input(&crate::fl!("markdown-image-description"), &here.description)
        .align_x(ui::dir::input_align(&here.description))
        .on_input(move |typed| Message::Picture(session, PictureEdit::Describe(typed)))
        .on_submit(Message::Picture(session, PictureEdit::Described))
        .style(style::bare_field)
        .padding([12, 12])
        .size(Type::BodyLarge.size())
        .font(Type::BodyLarge.font(false));
    let apply = here.typing.then(|| {
        phone::tool(
            Icon::Check,
            crate::fl!("markup-apply"),
            Message::Picture(session, PictureEdit::Described),
        )
    });
    let delete = phone::tool(
        Icon::Delete,
        crate::fl!("markdown-image-delete"),
        Message::Inline(session, leaf::Edit::Delete(0..0)),
    );
    phone::field_bar(field, iced::widget::row![apply, delete], insets)
}

/// Keeps the text clear of the keyboard where no bar does.
fn space_below<'a>(insets: Padding) -> Element<'a, Message> {
    iced::widget::space().height(insets.bottom).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn editing(markdown: &str) -> MarkdownWindow {
        let path = PathBuf::from("/nowhere/notes.md");
        let (mut window, _) =
            MarkdownWindow::open_to_read(path, Kind::Markdown, Editing::default());
        window.text = markdown.to_owned();
        window.source = Some(source::Source::new(markdown, false));
        window.source_shown = true;
        let _ = window.set_room(Size::new(390.0, 844.0), Padding::ZERO);
        let _ = window.show(markdown, false);
        window
    }

    /// Presses a button with what is between the brackets selected, and gives the text with what then is.
    fn press(text: &str, message: TouchMessage) -> String {
        let start = text.find('«').unwrap();
        let end = text.find('»').unwrap() - '«'.len_utf8();
        let mut window = editing(&text.replace(['«', '»'], ""));
        window.select_source(&window.markdown(), start..end);
        let _ = window.touch_update(message);
        let mut text = window.markdown();
        let selected = window.source_selection().unwrap();
        text.insert(selected.end, '»');
        text.insert(selected.start, '«');
        text
    }

    #[test]
    fn the_selection_is_found() {
        let text = "One two.\n\nThree four";
        let mut window = editing(text);
        for range in [
            0..3,
            4..4,
            0..text.len(),
            12..text.len(),
            5..15,
            text.len()..text.len(),
        ] {
            window.select_source(text, range.clone());
            assert_eq!(window.source_selection(), Some(range.clone()));
            let (start, end) = (position_of(text, range.start), position_of(text, range.end));
            window.source.as_mut().unwrap().editor.select(end, start);
            assert_eq!(window.source_selection(), Some(range));
        }
        assert!(!window.can_undo(false) && !window.can_undo(true));
    }

    #[test]
    fn styles_go_around_the_selection_or_the_word() {
        let bold = || TouchMessage::Style(inline::Toggle::Strong);
        assert_eq!(
            press("One «two» three.\n", bold()),
            "One **«two»** three.\n"
        );
        assert_eq!(
            press("One t«»wo three.\n", bold()),
            "One **t«»wo** three.\n"
        );
        assert_eq!(
            press("One **«two»** three.\n", bold()),
            "One «two» three.\n"
        );
        assert_eq!(press("One \n\n«»\n", bold()), "One \n\n**«»**\n");
    }

    #[test]
    fn formats_apply_to_lines_with_and_without_text() {
        let list = || TouchMessage::Format(block::Format::List(block::List::Task));
        assert_eq!(press("One «»two\n", list()), "- [ ] One «»two\n");
        assert_eq!(press("One\n\n«»\n", list()), "One\n\n- [ ] «»\n");
        let heading = TouchMessage::Format(block::Format::Heading(Some(2)));
        assert_eq!(press("One «»two\n", heading), "## One «»two\n");
    }

    #[test]
    fn a_table_goes_after_the_line_and_is_edited() {
        let text = press("One «»two\n\nThree\n", TouchMessage::InsertTable);
        assert!(text.starts_with("One two\n\n| «»"), "{text}");
        assert!(text.contains("|\n\nThree"), "{text}");
        let table = "| A | B |\n| --- | --- |\n| c«» | d |\n";
        let text = press(table, TouchMessage::Table(table::Edit::Delete));
        assert!(!text.contains('|'), "{text}");
    }

    #[test]
    fn a_rule_goes_after_the_line() {
        assert_eq!(
            press("One «»two\n\nThree\n", TouchMessage::Rule),
            "One two\n\n---\n«»\nThree\n",
        );
    }

    use crate::stage::{Play, Stage, down, lifted, moved};
    use iced::Event;
    use iced::keyboard::{self, Key, key};

    impl Play for MarkdownWindow {
        type Message = Message;

        fn view(&self) -> Element<'_, Message> {
            let theme = ui::scheme::theme("test".into(), iced::color!(0x0000ff), false);
            self.touch_view(&theme).unwrap()
        }

        fn update(&mut self, message: Message) -> Task<Message> {
            MarkdownWindow::update(self, message)
        }
    }

    fn stage(markdown: &str, size: Size) -> (Stage<MarkdownWindow>, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("notes.md");
        std::fs::write(&path, markdown).unwrap();
        let (mut window, _) =
            MarkdownWindow::open_to_read(path, Kind::Markdown, Editing::default());
        let _ = window.set_room(size, Padding::ZERO);
        let mut stage = Stage::new(window, size);
        let loaded = stage.play.update(Message::Loaded(Ok(markdown.to_owned())));
        stage.run(vec![loaded]);
        stage.send(Vec::new());
        (stage, dir)
    }

    fn phone(markdown: &str) -> (Stage<MarkdownWindow>, tempfile::TempDir) {
        stage(markdown, Size::new(390.0, 844.0))
    }

    fn typed(text: &str) -> Event {
        Event::InputMethod(iced::advanced::input_method::Event::Commit(text.to_owned()))
    }

    fn pressed(named: key::Named) -> Event {
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: Key::Named(named),
            modified_key: Key::Named(named),
            physical_key: key::Physical::Unidentified(key::NativeCode::Unidentified),
            location: keyboard::Location::Standard,
            modifiers: keyboard::Modifiers::empty(),
            text: None,
            repeat: false,
        })
    }

    /// The middle of the caret's line of a paragraph, at a byte of it.
    fn place(stage: &mut Stage<MarkdownWindow>, index: usize, at: usize) -> Point {
        let places = std::sync::Arc::new(std::sync::Mutex::new(None));
        let found = places.clone();
        stage.run(vec![
            iced::advanced::widget::operate(leaf::Places::of((index, at), found)).discard(),
        ]);
        let line: iced::Rectangle = places.lock().unwrap().unwrap();
        line.center()
    }

    fn caret(stage: &Stage<MarkdownWindow>) -> (usize, usize, Option<usize>) {
        let inline = stage.play.inline.as_ref().expect("a caret");
        (inline.index, inline.caret, inline.anchor)
    }

    fn rest(stage: &mut Stage<MarkdownWindow>, at: Point) {
        stage.finger(down, at.x, at.y);
        std::thread::sleep(std::time::Duration::from_millis(470));
        stage.send(Vec::new());
        stage.send(Vec::new());
    }

    const ODD: &str = "Title\n=====\n\nOne   *two*  \nthree\\\nfour &amp; five\n\n\n+ a\n+ b\n\n<div>\n raw\n</div>\n\n| a|b |\n|--|:-:|\n|1 | 2|\n\n[^1]: note\n\nLast one";

    #[test]
    fn a_tap_edits_there_and_leaves_the_rest() {
        let (mut stage, dir) = phone(ODD);
        let at = place(&mut stage, 0, 5);
        stage.tap(at.x, at.y);
        assert_eq!(caret(&stage), (0, 5, None));
        stage.send(vec![typed("s")]);
        let wanted = ODD.replacen("Title", "Titles", 1);
        assert_eq!(stage.play.markdown(), wanted);
        let done = stage.play.touch_update(TouchMessage::Done);
        stage.run(vec![done]);
        assert!(stage.play.inline.is_none());
        let saved = std::fs::read_to_string(dir.path().join("notes.md")).unwrap();
        assert_eq!(saved, wanted);
    }

    #[test]
    fn opening_and_closing_changes_nothing() {
        let (mut stage, dir) = phone(ODD);
        let begin = stage.play.touch_update(TouchMessage::Begin);
        stage.run(vec![begin]);
        assert_eq!(caret(&stage), (0, 0, None));
        let done = stage.play.touch_update(TouchMessage::Done);
        stage.run(vec![done]);
        let saved = std::fs::read_to_string(dir.path().join("notes.md")).unwrap();
        assert_eq!(saved, ODD);
    }

    #[test]
    fn keys_that_come_together_each_count() {
        let (mut stage, _dir) = phone("One two three\n\nFour\n");
        let at = place(&mut stage, 0, 13);
        stage.tap(at.x, at.y);
        stage.send(vec![pressed(key::Named::Backspace); 3]);
        assert_eq!(stage.play.markdown(), "One two th\n\nFour\n");
        stage.send(vec![
            pressed(key::Named::Backspace),
            typed("is"),
            typed("!"),
        ]);
        assert_eq!(stage.play.markdown(), "One two tis!\n\nFour\n");
    }

    #[test]
    fn a_resting_finger_selects_words_across_paragraphs() {
        let (mut stage, _dir) = phone("One two three\n\nFour five\n");
        let at = place(&mut stage, 0, 5);
        rest(&mut stage, at);
        assert_eq!(caret(&stage), (0, 7, Some(4)));
        let to = place(&mut stage, 0, 1);
        stage.finger(moved, to.x, to.y);
        assert_eq!(caret(&stage), (0, 1, Some(7)));
        let to = place(&mut stage, 1, 4);
        stage.finger(moved, to.x, to.y);
        stage.finger(lifted, to.x, to.y);
        assert_eq!(stage.play.selected_ends(), Some([(0, 4), (1, 4)]));
        let bold = TouchMessage::Style(inline::Toggle::Strong);
        let bold = stage.play.touch_update(bold);
        stage.run(vec![bold]);
        assert_eq!(
            stage.play.markdown(),
            "One **two three**\n\n**Four** five\n"
        );
        // The knob at the end takes the selection back into its first paragraph.
        stage.send(Vec::new());
        let end = place(&mut stage, 1, 4);
        stage.finger(down, end.x, end.y + 17.0);
        let to = place(&mut stage, 0, 7);
        stage.finger(moved, to.x, to.y + 17.0);
        stage.finger(lifted, to.x, to.y + 17.0);
        assert_eq!(stage.play.selected_ends(), Some([(0, 4), (0, 7)]));
    }

    #[test]
    fn typing_starts_at_the_top_of_what_shows() {
        let (mut stage, dir) = phone("# Edited\n\nMore\n");
        let begin = stage.play.touch_update(TouchMessage::Begin);
        stage.run(vec![begin]);
        stage.send(vec![typed("Typed")]);
        stage.send(vec![pressed(key::Named::Enter)]);
        stage.send(vec![typed("here ")]);
        // It saves as it is typed.
        let saved = std::fs::read_to_string(dir.path().join("notes.md")).unwrap();
        assert_eq!(saved, "# Typed\n\nhere Edited\n\nMore\n");
    }

    #[test]
    fn a_link_opens_while_reading_and_is_edited_after() {
        let (mut stage, _dir) = phone("See [here](#here) now\n");
        let link = place(&mut stage, 0, 6);
        stage.tap(link.x, link.y);
        assert!(stage.play.inline.is_none());
        let at = place(&mut stage, 0, 1);
        stage.tap(at.x, at.y);
        stage.tap(link.x, link.y);
        assert_eq!(caret(&stage), (0, 6, None));
    }

    #[test]
    fn the_page_moves_to_keep_the_caret_above_the_keyboard() {
        let (mut stage, _dir) = phone(&"Line\n\n".repeat(40));
        let at = place(&mut stage, 18, 2);
        assert!(at.y > 600.0 && at.y < 800.0, "{at:?}");
        stage.tap(at.x, at.y);
        let keyboard = Padding::ZERO.bottom(340.0);
        let shown = (stage.play).set_room(Size::new(390.0, 844.0), keyboard);
        stage.run(vec![shown]);
        stage.send(Vec::new());
        let at = place(&mut stage, 18, 2);
        assert!(at.y > 60.0 && at.y < 844.0 - 340.0 - 56.0, "{at:?}");
    }

    #[test]
    fn going_back_leaves_the_link_and_then_the_text() {
        let (mut stage, _dir) = phone("One two\n");
        let at = place(&mut stage, 0, 1);
        stage.tap(at.x, at.y);
        let link = stage.play.touch_update(TouchMessage::Link);
        stage.run(vec![link]);
        let back = stage.play.back().unwrap();
        stage.run(vec![back]);
        assert!(stage.play.inline.as_ref().unwrap().linking.is_none());
        let back = stage.play.back().unwrap();
        stage.run(vec![back]);
        assert!(stage.play.inline.is_none() && stage.play.back().is_none());
    }

    #[test]
    fn a_tap_beside_the_text_goes_to_the_nearest() {
        let (mut stage, _dir) = phone("One\n\nTwo\n");
        let at = place(&mut stage, 0, 1);
        stage.tap(at.x, at.y);
        stage.tap(200.0, 700.0);
        assert_eq!(caret(&stage), (1, 3, None));
        stage.send(vec![typed("!")]);
        assert_eq!(stage.play.markdown(), "One\n\nTwo!\n");
    }

    #[test]
    fn enter_in_an_empty_item_ends_the_list() {
        let (mut stage, _dir) = phone("- one\n- two\n\nEnd\n");
        let at = place(&mut stage, 1, 3);
        stage.tap(at.x, at.y);
        stage.send(vec![pressed(key::Named::Enter)]);
        stage.send(vec![pressed(key::Named::Enter)]);
        stage.send(vec![typed("After")]);
        assert_eq!(stage.play.markdown(), "- one\n- two\n\nAfter\n\nEnd\n");
    }

    #[test]
    fn the_bar_changes_the_paragraph_at_the_caret() {
        let edit = |markdown: &str, index, offset, messages: Vec<TouchMessage>| {
            let (mut stage, _dir) = phone(markdown);
            let begin = stage.play.touch_update(TouchMessage::Begin);
            stage.run(vec![begin]);
            stage.send(Vec::new());
            let at = place(&mut stage, index, offset);
            stage.tap(at.x, at.y);
            for message in messages {
                let task = stage.play.touch_update(message);
                stage.run(vec![task]);
            }
            let done = stage.play.touch_update(TouchMessage::Done);
            stage.run(vec![done]);
            stage.play.markdown()
        };
        let heading = TouchMessage::Format(block::Format::Heading(Some(2)));
        assert_eq!(edit("One\n\nTwo\n", 1, 1, vec![heading]), "One\n\n## Two\n");
        let task = TouchMessage::Format(block::Format::List(block::List::Task));
        assert_eq!(edit("One\n\nTwo\n", 1, 1, vec![task]), "One\n\n- [ ] Two\n");
        let rule = edit("One\n\nTwo\n", 0, 1, vec![TouchMessage::Rule]);
        assert_eq!(rule, "One\n\n---\n\nTwo\n");
        let table = edit("One\n\nTwo\n", 0, 1, vec![TouchMessage::InsertTable]);
        assert!(
            table.starts_with("One\n\n|") && table.ends_with("|\n\nTwo\n"),
            "{table}"
        );
        let link = |typed: &str| {
            vec![
                TouchMessage::Link,
                TouchMessage::LinkEdit(LinkEdit::Typed(typed.to_owned())),
                TouchMessage::LinkEdit(LinkEdit::Apply),
            ]
        };
        assert_eq!(
            edit("See one here\n", 0, 5, link("https://prev.run")),
            "See [one](https://prev.run) here\n"
        );
        assert_eq!(
            edit(
                "See [one two](https://a.b) here\n",
                0,
                5,
                link("https://prev.run")
            ),
            "See [one two](https://prev.run) here\n"
        );
    }

    #[test]
    fn the_document_looks_right() {
        let Some(folder) = std::env::var_os("PREV_PICTURES") else {
            return;
        };
        let text = "# A trip to the coast\n\nWe leave on **Friday** and come back on Sunday. See [the map](https://prev.run) for the way.\n\n- [x] Book the train\n- [ ] Pack the bags\n\n| Day | Plan |\n| --- | --- |\n| Friday | Travel |\n| Saturday | Walk |\n\n> Bring a raincoat.\n\n```\nlet x = 1;\n```\n";
        for (name, size) in [
            ("phone", Size::new(390.0, 844.0)),
            ("tablet", Size::new(1024.0, 768.0)),
        ] {
            let (mut stage, _dir) = stage(text, size);
            let theme = ui::scheme::theme("test".into(), iced::color!(0x3366cc), false);
            let save = |stage: &mut Stage<MarkdownWindow>, step: &str| {
                let path = Path::new(&folder).join(format!("{name}-{step}.png"));
                stage.picture(&theme, 2.0).save(path).unwrap();
            };
            save(&mut stage, "reading");
            let at = place(&mut stage, 1, 15);
            stage.tap(at.x, at.y);
            save(&mut stage, "caret");
            rest(&mut stage, at);
            let to = place(&mut stage, 2, 4);
            stage.finger(moved, to.x, to.y);
            stage.finger(lifted, to.x, to.y);
            save(&mut stage, "selection");
            let at = place(&mut stage, 6, 2);
            stage.tap(at.x, at.y);
            save(&mut stage, "table");
            let at = place(&mut stage, 1, 52);
            stage.tap(at.x, at.y);
            let link = stage.play.touch_update(TouchMessage::Link);
            stage.run(vec![link]);
            stage.send(Vec::new());
            save(&mut stage, "link");
        }
    }
}
