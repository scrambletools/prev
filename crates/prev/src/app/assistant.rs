//! The assistant panel: a window's chat with the model in use, on the
//! right. The model's tool calls run one at a time through the same
//! registry as an outside agent's, on the panel's window unless they name
//! another. The models Settings adds are shared with the other Scramble
//! Tools apps.

use iced::Task;
use prev::filetype::FileKind;
use prev::ui::assistant::{self, App, Ask, Assistant, Host, Model, Panel, PanelMessage, Place};
use scramble_control::chat::ToolSpec;
use scramble_system::secrets::Secrets;

use super::{Content, Message, Prev, TabId, settings_view, tools};

/// What the model is told about prev and the panel.
const INSTRUCTIONS: &str = "You are the assistant in prev, a PDF, image and Markdown viewer, \
chatting with the user in a panel beside their file. Use the tools to look at the file and act on \
it; they act on the user's window unless you give another window's number, so you need \
list_windows only when the user speaks of other windows. You get only what you \
ask for, so read the file with page_text, search or render_page before you answer about it. \
Positions on PDF pages are in points from the page's top-left corner, with y growing down; on an \
image's markup, in image pixels. Every change saves to the file by itself, as edits in prev do, \
and is one step of the user's Undo; there is nothing to save. Signing and applying redactions \
cannot be undone, so do them only when the user asks for them. Never repeat in your answers what \
you mark for redaction or redact; say where it was instead. Answer briefly, in the user's \
language; you may use Markdown.";

const PRODUCTION: bool = prev_store::APP.is_production();

const APP: App = App {
    name: "prev",
    secrets: Secrets {
        service: assistant::keychain_service(PRODUCTION),
        key: "prev",
        file: "keys",
    },
    // prev kept its keys here before the apps shared them.
    old_secrets: Some(Secrets {
        service: if PRODUCTION { "prev" } else { "prev-dev" },
        key: "prev",
        file: "keys",
    }),
};

pub(super) fn models(used: Option<String>) -> Assistant {
    Assistant::new(APP, assistant::file(PRODUCTION), used)
}

/// The window a panel is beside.
struct Beside<'a> {
    app: &'a Prev,
    id: TabId,
}

impl Host for Beside<'_> {
    fn instructions(&self) -> String {
        format!("{INSTRUCTIONS} {}", self.app.window_context(self.id))
    }

    fn tools(&self) -> Vec<ToolSpec> {
        tools::assistant_specs(self.app, self.id)
    }

    fn title(&self, tool: &str) -> String {
        tools::find(tool).map_or(tool, |tool| tool.title).to_owned()
    }

    fn before_them(&self) -> Option<String> {
        tools::view_note(self.app, self.id)
    }
}

impl Prev {
    /// Moves the models prev kept in its own settings to where the apps
    /// share them, with their keys.
    pub(super) fn share_models(&mut self) -> Task<Message> {
        let own: Vec<Model> = self
            .settings
            .assistant_models
            .iter()
            .filter_map(|table| toml::Value::Table(table.clone()).try_into().ok())
            .collect();
        if own.is_empty() {
            return Task::none();
        }
        match self.assistant.adopt(own) {
            Ok(moving) => {
                self.settings.assistant_models.clear();
                self.settings.assistant_model = self.assistant.used().map(str::to_owned);
                self.save_settings();
                moving.map(Message::ModelSettings)
            }
            Err(error) => {
                self.settings_error = Some(error);
                Task::none()
            }
        }
    }

    pub(super) fn model_settings(&mut self, message: assistant::Message) -> Task<Message> {
        let task = self.assistant.update(message).map(Message::ModelSettings);
        self.keep_model();
        task
    }

    fn keep_model(&mut self) {
        if self.settings.assistant_model.as_deref() != self.assistant.used() {
            self.settings.assistant_model = self.assistant.used().map(str::to_owned);
            self.save_settings();
        }
    }

    /// Looks for models to add when the Assistant tab shows.
    pub(super) fn assistant_tab_shown(&mut self) -> Task<Message> {
        if self.settings_tab == settings_view::SettingsTab::Assistant {
            self.assistant.shown().map(Message::ModelSettings)
        } else {
            Task::none()
        }
    }

    /// Opens window `id`'s panel, with its chat so far, or closes it.
    pub(crate) fn toggle_assistant(&mut self, id: TabId) -> Task<Message> {
        let Some(tab) = self.tabs.get_mut(&id) else {
            return Task::none();
        };
        let panel = tab.assistant.get_or_insert_with(Panel::default);
        panel.open = !panel.open;
        let open = panel.open;
        let focus = if open { panel.focus() } else { Task::none() };
        tab.show_assistant(open);
        focus
    }

    pub(crate) fn panel_update(&mut self, id: TabId, message: PanelMessage) -> Task<Message> {
        let Some(mut panel) = self.tabs.get_mut(&id).and_then(|tab| tab.assistant.take()) else {
            return Task::none();
        };
        let (task, ask) = panel.update(message, &self.assistant, &Beside { app: self, id });
        if let Some(tab) = self.tabs.get_mut(&id) {
            tab.assistant = Some(panel);
        }
        let asked = match ask {
            Some(Ask::Run(call, model)) => self.run_tool_for_user(id, call, model),
            Some(Ask::Use(model)) => {
                self.assistant.choose(model);
                self.keep_model();
                Task::none()
            }
            Some(Ask::Settings) => {
                self.settings_tab = settings_view::SettingsTab::Assistant;
                self.perform(id, super::Action::Settings)
            }
            Some(Ask::Close) => self.toggle_assistant(id),
            None => Task::none(),
        };
        let task = task.map(move |message| Message::Assistant(id, message));
        Task::batch([task, asked])
    }

    /// Window `id`'s panel, or nothing when it is closed.
    pub(crate) fn panel_view(&self, id: TabId) -> Option<iced::Element<'_, Message>> {
        let panel = self.tabs.get(&id)?.assistant.as_ref();
        let panel = panel.filter(|panel| panel.open)?.view(
            &self.assistant,
            prev::i18n::lasting(prev::fl!("assistant-ask")),
            Place::Beside,
            &self.theme,
        );
        Some(panel.map(move |message| Message::Assistant(id, message)))
    }

    /// What the model is told of the panel's window: its number and the
    /// file it shows, so it does not have to ask.
    fn window_context(&self, id: TabId) -> String {
        let number = tools::number(id);
        let file = self.tabs.get(&id).and_then(|tab| match &tab.content {
            Content::Document(document) => {
                let path = document
                    .images
                    .as_ref()
                    .map_or(document.path.as_path(), |images| images.current_path());
                let name = path.file_name()?.to_string_lossy().into_owned();
                let kind = match &document.kind {
                    Ok(Some(FileKind::Pdf)) => "a PDF",
                    Ok(Some(FileKind::Image(_) | FileKind::Svg)) => "an image",
                    Ok(Some(FileKind::Markdown)) => "a Markdown document",
                    Ok(Some(FileKind::Text)) => "a text file",
                    _ => "a file",
                };
                Some(format!("{name}, {kind}"))
            }
            Content::Start => None,
        });
        let summary = tools::summary(self, id)
            .map(|summary| format!(" {summary}"))
            .unwrap_or_default();
        match file {
            Some(file) => format!(
                "The user's window is number {number} and shows {file}; the user means it unless \
                 they say otherwise.{summary} A message from the user may start with what they see, in \
                 brackets."
            ),
            None => format!("The user's window is number {number}, with no file open yet."),
        }
    }
}
