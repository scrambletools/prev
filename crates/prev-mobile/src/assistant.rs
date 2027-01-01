//! The assistant beside a document, and its tools, which act on the one shown.

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use iced::widget::{container, row};
use iced::{Element, Fill, Padding, Task};
use prev::assistant::{APP, Beside};
use prev::fl;
use prev::tools::{self, Act, Desk, Later, Running, Showing, TabId, Tool};
use prev::ui::assistant::{Ask, Assistant, PanelMessage, Place};
use prev::ui::{phone, spoken, style};
use prev_store::settings::{self, AskBefore};
use scramble_control::{Answer, Error, Request, code};
use serde_json::{Value, json};

use crate::{Message, Mobile, Shown};

/// Those that need other windows, a path on the device, or panels a phone has in other places.
const LEFT_OUT: [&str; 12] = [
    "list_windows",
    "focus_window",
    "open_file",
    "set_window",
    "close_window",
    "show_panel",
    "hide_panel",
    "export",
    "print",
    "list_printers",
    "place_image",
    "replace_image",
];

pub fn models(used: Option<String>) -> Assistant {
    let file = settings::default_path().map(|path| path.with_file_name("assistant.toml"));
    Assistant::new(APP, file, used)
}

impl Mobile {
    pub fn toggle_assistant(&mut self) -> Task<Message> {
        self.panel.open = !self.panel.open;
        self.tell_assistant();
        let focus = if self.panel.open && !self.settings.assistant.models().is_empty() {
            self.panel.focus()
        } else {
            Task::none()
        };
        Task::batch([self.fit(), focus])
    }

    fn tell_assistant(&mut self) {
        let open = self.panel.open;
        match &mut self.shown {
            Shown::Pdf(window) => window.set_assistant_shown(open),
            Shown::Image(window) => window.set_assistant_shown(open),
            Shown::Text(window) => window.set_assistant_shown(open),
            Shown::Start(_) => {}
        }
    }

    /// Closes the assistant where the document opened a panel in its place.
    pub fn yield_side(&mut self) -> Task<Message> {
        let taken = match &self.shown {
            Shown::Pdf(window) => window.has_side_panel(),
            Shown::Image(window) => window.has_side_panel(),
            Shown::Text(window) => window.has_side_panel(),
            Shown::Start(_) => false,
        };
        if self.panel.open && taken {
            self.toggle_assistant()
        } else {
            Task::none()
        }
    }

    pub fn panel_update(&mut self, message: PanelMessage) -> Task<Message> {
        let mut panel = std::mem::take(&mut self.panel);
        let width = panel.width();
        let beside = Beside {
            desk: self,
            id: self.id,
        };
        let (task, ask) = panel.update(message, &self.settings.assistant, &beside);
        let resized = panel.width() != width;
        self.panel = panel;
        let asked = match ask {
            Some(Ask::Run(call, model)) => self.run_tool_for_user(self.id, call, model),
            Some(Ask::Use(model)) => {
                self.settings.assistant.choose(model);
                self.settings.keep_model();
                Task::none()
            }
            Some(Ask::Settings) => self.settings.open_assistant().map(Message::Settings),
            Some(Ask::Close) => self.toggle_assistant(),
            None => Task::none(),
        };
        let fitted = if resized { self.fit() } else { Task::none() };
        let id = self.id;
        let task = task.map(move |message| Message::Assistant(id, message));
        Task::batch([task, asked, fitted])
    }

    pub fn has_room_beside(&self) -> bool {
        self.room.width >= phone::WIDE
    }

    /// The room the panel takes beside the document.
    pub fn taken(&self) -> f32 {
        if self.panel.open && self.has_room_beside() {
            self.panel.width() + self.insets.right
        } else {
            0.0
        }
    }

    /// The document with the assistant beside it, or under it on a phone.
    pub fn with_assistant<'a>(&'a self, window: Element<'a, Message>) -> Element<'a, Message> {
        let window = container(window).width(Fill);
        if !self.panel.open {
            return iced::widget::stack![row![window]].into();
        }
        let wide = self.has_room_beside();
        let place = if wide { Place::Beside } else { Place::Below };
        let question = prev::i18n::lasting(fl!("assistant-ask"));
        let id = self.id;
        let panel = self
            .panel
            .view(&self.settings.assistant, question, place, &self.theme)
            .map(move |message| Message::Assistant(id, message));
        let left = if wide { 0.0 } else { self.insets.left };
        let panel = container(panel).height(Fill).style(style::chrome);
        let panel = panel.padding(Padding {
            left,
            ..self.insets_below()
        });
        if wide {
            iced::widget::stack![row![window, panel]].into()
        } else {
            over(row![window].into(), panel.width(Fill).into())
        }
    }
}

/// Keeps what is covered, and with it where it is scrolled to.
pub fn over<'a>(below: Element<'a, Message>, page: Element<'a, Message>) -> Element<'a, Message> {
    let page = spoken::spoken(spoken::Meaning::covering(), iced::widget::opaque(page));
    iced::widget::stack![below, page].into()
}

impl Desk for Mobile {
    type Message = Message;

    fn tools() -> &'static [Tool<Self>] {
        static TOOLS: LazyLock<Vec<Tool<Mobile>>> = LazyLock::new(tools::all);
        &TOOLS
    }

    fn later(later: Later) -> Message {
        Message::Tool(later)
    }

    fn offers(&self, name: &str) -> bool {
        !LEFT_OUT.contains(&name)
    }

    fn windows(&self) -> Vec<TabId> {
        vec![self.id]
    }

    fn in_front(&self) -> Option<TabId> {
        Some(self.id)
    }

    fn showing(&self, id: TabId) -> Option<Showing<'_>> {
        (id == self.id).then_some(match &self.shown {
            Shown::Start(_) => Showing::Start,
            Shown::Pdf(window) => Showing::Pdf(window),
            Shown::Image(window) => Showing::Image(window),
            Shown::Text(window) => Showing::Markdown(window),
        })
    }

    fn shown_path(&self, id: TabId) -> Option<PathBuf> {
        let copy = self.copy.as_ref().filter(|_| id == self.id)?;
        Some(copy.path.clone())
    }

    fn listed(&self, id: TabId) -> Value {
        let kind = match &self.shown {
            Shown::Start(_) => "start",
            Shown::Pdf(_) => "pdf",
            Shown::Image(_) => "image",
            Shown::Text(_) => "markdown",
        };
        json!({ "window": id.number(), "kind": kind })
    }

    fn act(&mut self, id: TabId, act: Act) -> Task<Message> {
        if id != self.id {
            return Task::none();
        }
        let turn = self.turn;
        self.act(match act {
            Act::Pdf(message) => Message::Pdf(turn, message),
            Act::Image(message) => Message::Image(turn, message),
            Act::Markdown(message) => Message::Text(turn, message),
        })
    }

    fn ask_before(&self) -> &AskBefore {
        &self.settings.settings.ask_before
    }

    fn signatures(&self) -> &Path {
        &self.settings.settings.signatures
    }

    fn exports(&mut self) -> &mut Vec<(TabId, Answer)> {
        &mut self.exports
    }

    fn ask_to_run(&mut self, _: TabId, _: &'static Tool<Self>, request: Request) -> Task<Message> {
        let refused = Error::new(code::INVALID_PARAMS, "prev does not do this on a phone.");
        request.answer.send(Err(refused));
        Task::none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_phone_leaves_out_exists() {
        for name in LEFT_OUT {
            assert!(tools::find::<Mobile>(name).is_some(), "{name}");
        }
    }
}
