//! The window on a phone or tablet: the document to read, and its Markdown to edit with a format bar above the keyboard.

use iced::Size;

use super::*;
use crate::ui::dropdown::{self, Entry};
use crate::ui::phone::{self, Find};
use crate::ui::touch::{Gesture, Gestures, Through};

/// How much a pinch changes the text's size by at a time.
const STEP: f32 = 1.15;

#[derive(Debug, Clone)]
pub enum TouchMessage {
    Gesture(Gesture),
    /// On the bars and panels, which scroll by themselves.
    Ignored,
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

impl MarkdownWindow {
    /// Shows the window for fingers, in a screen of `room` with `insets` covered by the system.
    pub fn set_room(&mut self, room: Size, insets: Padding) {
        let now = self.touch.get_or_insert(Touch {
            room,
            insets,
            pinched: 1.0,
            searching: false,
            more: false,
            linking: None,
        });
        (now.room, now.insets) = (room, insets);
    }

    /// Closes what is open over the text; `None` once nothing is.
    pub fn back(&mut self) -> Option<Task<Message>> {
        let touch = self.touch.as_mut()?;
        if std::mem::take(&mut touch.more) {
            return Some(Task::none());
        }
        if touch.linking.is_some() {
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
        self.source_shown
            .then(|| self.touch_update(TouchMessage::Edit(false)))
    }

    pub(super) fn touch_update(&mut self, message: TouchMessage) -> Task<Message> {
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
            TouchMessage::Gesture(_) => return Task::none(),
            TouchMessage::More(open) => {
                touch.more = open;
                return Task::none();
            }
            TouchMessage::Edit(edit) => {
                (touch.searching, touch.linking) = (false, None);
                let clear = self.update(Message::SearchChanged(String::new()));
                return Task::batch([clear, self.edit_reading(edit)]);
            }
            TouchMessage::Undo(redo) => self.undo(redo),
            TouchMessage::Search => {
                touch.searching = true;
                return operation::focus(self.search_id.clone());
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
            Gestures::new(self.reading_view(theme, room), |gesture| {
                self::touch(TouchMessage::Gesture(gesture))
            })
            .through(Through::Everything)
            .into()
        };
        let bottom = if self.source_shown && !self.inspector {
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
        if self.source_shown {
            let undo = |glyph, label, redo| {
                let works = self.can_undo(redo);
                phone::tool(
                    glyph,
                    label,
                    works.then_some(touch(TouchMessage::Undo(redo))),
                )
            };
            return vec![
                phone::tool(
                    Icon::Check,
                    crate::fl!("markup-note-done"),
                    touch(TouchMessage::Edit(false)),
                ),
                phone::title(name),
                undo(Icon::Undo, crate::fl!("pdf-undo"), false),
                undo(Icon::Redo, crate::fl!("pdf-redo"), true),
                search,
            ];
        }
        let edit = phone::tool(
            Icon::Edit,
            crate::fl!("menu-edit"),
            self.is_readable()
                .then_some(touch(TouchMessage::Edit(true))),
        );
        let mut entries = vec![
            Entry::item(crate::fl!("markdown-larger-text"), Message::ZoomIn).icon(Icon::ZoomIn),
            Entry::item(crate::fl!("markdown-smaller-text"), Message::ZoomOut).icon(Icon::ZoomOut),
            Entry::divider(),
            Entry::item(crate::fl!("markdown-inspector"), Message::ToggleInspector)
                .icon(Icon::Info),
        ];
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
        if let Some(address) = &now.linking {
            return self.link_tools(address, now.insets);
        }
        if self.kind == Kind::Text {
            return space_below(now.insets);
        }
        if let Some(here) = self.source_table() {
            let tools = table_tools(here, |edit| touch(TouchMessage::Table(edit)));
            return phone::bottom(tools, None, now.insets, ignored);
        }
        let tool = |glyph, label, message| phone::tool(glyph, label, touch(message));
        let style = |glyph, label, toggle| tool(glyph, label, TouchMessage::Style(toggle));
        let levels = [None, Some(1), Some(2), Some(3)].map(|level| {
            let name = match level {
                Some(level) => crate::fl!("markdown-format-heading", level = level),
                None => crate::fl!("markdown-format-body"),
            };
            let format = block::Format::Heading(level);
            Entry::item(name, touch(TouchMessage::Format(format)))
        });
        let mut tools = vec![
            dropdown::menu(crate::fl!("markup-text-style"), levels.into()).into(),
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
            ),
            component::toolbar_divider(),
        ];
        for (format, glyph, label) in BLOCKS {
            tools.push(tool(glyph, label(), TouchMessage::Format(format)));
        }
        tools.push(component::toolbar_divider());
        tools.push(tool(
            Icon::GridOn,
            crate::fl!("markdown-table-insert"),
            TouchMessage::InsertTable,
        ));
        tools.push(tool(
            Icon::HorizontalRule,
            crate::fl!("markdown-format-rule"),
            TouchMessage::Rule,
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
        let tools = iced::widget::row![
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
        window.set_room(Size::new(390.0, 844.0), Padding::ZERO);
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
}
