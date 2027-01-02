//! The assistant panel: a window's chat with the model in use, on the
//! right. The model's tool calls run one at a time through the same
//! registry as an outside agent's, on the panel's window unless they name
//! another. The models Settings adds are shared with the other Scramble
//! Tools apps.

use iced::Task;
use prev::assistant::{APP, Beside};
use prev::tools::Running;
use prev::ui::assistant::{self, Ask, Assistant, Model, Panel, PanelMessage, Place};

use super::{Message, Prev, TabId, settings_view};

pub(super) fn models(used: Option<String>) -> Assistant {
    let file = if prev::dialog::ON_PHONE {
        prev_store::settings::default_path().map(|path| path.with_file_name("assistant.toml"))
    } else {
        assistant::file(prev_store::APP.is_production())
    };
    Assistant::new(APP, file, used)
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
        let (task, ask) = panel.update(message, &self.assistant, &Beside { desk: self, id });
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
}
