//! The settings that matter on a phone or tablet, a screen of their own.

use iced::widget::container;
use iced::{Center, Element, Fill, Padding, Subscription, Task};
use prev::fl;
use prev::look;
use prev::recents;
use prev::recognition::settings::{self as recognizing, Downloads};
use prev::ui::appearance::Appearance;
use prev::ui::assistant::{self, Assistant};
use prev::ui::button::{self, Kind};
use prev::ui::following::{self, Accent};
use prev::ui::font::Type;
use prev::ui::icon::{self, Icon};
use prev::ui::phone;
use prev::ui::settings::{Amount, accent_row, appearance_row, footnote, slider_row, switch_row};
use prev::ui::{self, component, shape, style};
use prev::{column, row};
use prev_store::settings::{self, SYSTEM_LANGUAGE, Settings};

const ROW: f32 = 56.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Main,
    Languages,
    Assistant,
}

#[derive(Debug, Clone)]
pub enum Message {
    Show(Option<Page>),
    Back,
    Language(String),
    Appearance(Appearance),
    SystemAccent(bool),
    Accent(String),
    CornerRadius(f32),
    /// The slider was let go.
    Settled,
    Animations(bool),
    RememberFiles(bool),
    Recognition(recognizing::Message),
    Models(assistant::Message),
    /// The languages scans are read in changed.
    Reread,
}

pub struct State {
    pub settings: Settings,
    pub page: Option<Page>,
    pub assistant: Assistant,
    /// The assistant beside a document opened its page.
    from_panel: bool,
    downloads: Downloads,
    error: Option<String>,
}

impl State {
    pub fn load() -> Self {
        let path = settings::default_path();
        let loaded = path.map(|path| Settings::load_or_create(&path, None));
        let (settings, error) = match loaded {
            Some(Ok((settings, _))) => (settings, None),
            Some(Err(error)) => (
                Settings::default(),
                Some(prev::i18n::Describe::describe(&error)),
            ),
            None => (Settings::default(), None),
        };
        prev_store::paths::set_locations(settings.locations());
        recents::set_remembering(settings.remember_files);
        prev::i18n::set_language(settings.chosen_language());
        prev::pdf::colors::choose(settings.page_colors);
        shape::set_surface(settings.corner_radius);
        let state = Self {
            assistant: crate::assistant::models(settings.assistant_model.clone()),
            from_panel: false,
            settings,
            page: None,
            downloads: Downloads::default(),
            error,
        };
        state.speak();
        state
    }

    /// An iPhone draws the letters that Chinese and Japanese share as the language has them.
    fn speak(&self) {
        let shown = prev::i18n::language().tag;
        ui::mobile::prefer_languages(&[shown]);
        ui::dir::set_input_right_to_left(prev::i18n::right_to_left());
    }

    pub fn save(&mut self) {
        let Some(path) = settings::default_path() else {
            return;
        };
        let failed = self.settings.save_to(&path).err();
        self.error = failed.map(|error| fl!("settings-save-failed", error = error.to_string()));
    }

    pub fn start_recognition(&mut self) -> Task<Message> {
        self.downloads
            .start(&self.settings)
            .map(Message::Recognition)
    }

    /// Closes a page; false if none is open.
    pub fn back(&mut self) -> bool {
        match self.page {
            Some(Page::Assistant) if std::mem::take(&mut self.from_panel) => self.page = None,
            Some(Page::Languages | Page::Assistant) => self.page = Some(Page::Main),
            Some(Page::Main) => self.page = None,
            None => return false,
        }
        true
    }

    pub fn subscription(&self) -> Subscription<Message> {
        self.assistant.subscription().map(Message::Models)
    }

    /// Keeps which model is in use, if that changed.
    pub fn keep_model(&mut self) {
        if self.settings.assistant_model.as_deref() != self.assistant.used() {
            self.settings.assistant_model = self.assistant.used().map(str::to_owned);
            self.save();
        }
    }

    pub fn open_assistant(&mut self) -> Task<Message> {
        self.from_panel = true;
        self.update(Message::Show(Some(Page::Assistant)))
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        let settings = &mut self.settings;
        match message {
            Message::Show(page) => {
                self.page = page;
                if page == Some(Page::Assistant) {
                    return self.assistant.shown().map(Message::Models);
                }
                return Task::none();
            }
            Message::Back => {
                self.back();
                return Task::none();
            }
            Message::Models(message) => {
                let task = self.assistant.update(message).map(Message::Models);
                self.keep_model();
                return task;
            }
            Message::Recognition(message) => {
                let asks = self.downloads.update(settings, message);
                if asks.save {
                    self.save();
                }
                let task = asks.task.unwrap_or_else(Task::none);
                let reread = asks.reread.then(|| Task::done(Message::Reread));
                return Task::batch([
                    task.map(Message::Recognition),
                    reread.unwrap_or_else(Task::none),
                ]);
            }
            Message::Reread => return Task::none(),
            Message::CornerRadius(radius) => {
                settings.corner_radius = radius;
                shape::set_surface(radius);
                return Task::none();
            }
            Message::Language(tag) => {
                settings.language = tag;
                prev::i18n::set_language(settings.chosen_language());
                self.page = Some(Page::Main);
                self.speak();
            }
            Message::Appearance(chosen) => {
                settings.appearance = match chosen {
                    Appearance::System => settings::Appearance::System,
                    Appearance::Light => settings::Appearance::Light,
                    Appearance::Dark => settings::Appearance::Dark,
                };
            }
            Message::SystemAccent(on) => settings.system_accent = on,
            Message::Accent(color) => {
                settings.accent_color = Some(color);
                settings.system_accent = false;
            }
            Message::Animations(on) => settings.animations = on,
            Message::RememberFiles(on) => {
                settings.remember_files = on;
                recents::set_remembering(on);
            }
            Message::Settled => {}
        }
        self.save();
        Task::none()
    }

    pub fn view(
        &self,
        page: Page,
        system: &following::System,
        insets: Padding,
    ) -> Element<'_, Message> {
        let (title, content) = match page {
            Page::Main => (fl!("settings-title"), self.main(system)),
            Page::Languages => (fl!("settings-language"), self.languages()),
            Page::Assistant => (
                fl!("assistant-title"),
                self.assistant.view().map(Message::Models),
            ),
        };
        let bar = vec![
            phone::tool(Icon::ArrowBack, fl!("menu-back"), Message::Back),
            phone::title(title),
        ];
        let room = Padding {
            top: 16.0,
            right: 20.0 + insets.right,
            bottom: 24.0 + insets.bottom,
            left: 20.0 + insets.left,
        };
        let content = container(content).max_width(560).width(Fill);
        let content = container(content).center_x(Fill).padding(room);
        column![
            phone::top(bar, insets),
            component::scroll(content).height(Fill)
        ]
        .into()
    }

    fn main(&self, system: &following::System) -> Element<'_, Message> {
        let settings = &self.settings;
        let language = match settings.chosen_language() {
            Some(_) => prev::i18n::languages()
                .iter()
                .find(|(tag, _)| *tag == settings.language)
                .map(|(_, name)| name.clone()),
            None => None,
        };
        let language = language.unwrap_or_else(system_language);
        let accent = system.accent(&look::wanted_look(settings));
        let follows = system.look.accent.is_some().then(|| {
            let note = match accent {
                Accent::Picked => fl!("settings-accent-chosen-note"),
                _ => fl!("settings-system-accent-note"),
            };
            switch_row(
                fl!("settings-system-accent"),
                note,
                settings.system_accent,
                Message::SystemAccent,
            )
        });
        let swatches = accent
            .is_picked()
            .then(|| accent_row(&[], look::chosen_accent(settings), Message::Accent));
        let animations = if system.look.animations == Some(false) {
            fl!("settings-animations-reduced")
        } else {
            fl!("settings-animations-note")
        };
        let radius = Amount {
            title: fl!("settings-corner-radius"),
            note: fl!("settings-corner-radius-note"),
            shown: fl!(
                "settings-corner-radius-value",
                radius = format!("{:.0}", settings.corner_radius)
            ),
            value: settings.corner_radius,
            range: 0.0..=32.0,
            step: 1.0,
        };
        let version = fl!(
            "settings-version",
            version = env!("CARGO_PKG_VERSION"),
            build = option_env!("PREV_BUILD_NUMBER").unwrap_or("dev")
        );
        let error = self.error.as_deref().map(ui::settings::error);
        column![
            error,
            component::section(fl!("settings-language")),
            choice(
                language,
                Icon::Language,
                Message::Show(Some(Page::Languages))
            ),
            component::section(fl!("settings-appearance")),
            appearance_row(
                look::shown_appearance(settings.appearance),
                [
                    fl!("settings-appearance-system"),
                    fl!("settings-appearance-light"),
                    fl!("settings-appearance-dark"),
                ],
                Message::Appearance,
            ),
            component::section(fl!("settings-colors")),
            follows,
            swatches,
            slider_row(radius, Message::CornerRadius, Message::Settled),
            switch_row(
                fl!("settings-animations"),
                animations,
                settings.animations,
                Message::Animations,
            ),
            component::section(fl!("assistant-title")),
            choice(
                self.assistant
                    .used()
                    .and_then(|used| {
                        let models = self.assistant.models();
                        models.iter().find(|model| model.id == used)
                    })
                    .map_or_else(|| fl!("settings-tab-assistant"), |model| model.shown_name()),
                Icon::SmartToy,
                Message::Show(Some(Page::Assistant))
            ),
            component::section(fl!("settings-scans")),
            self.downloads
                .view(settings, fl!("phone-recognize-note"))
                .map(Message::Recognition),
            component::section(fl!("app-recent")),
            switch_row(
                fl!("settings-remember"),
                fl!("settings-remember-note"),
                settings.remember_files,
                Message::RememberFiles,
            ),
            footnote(version),
        ]
        .spacing(12)
        .into()
    }

    fn languages(&self) -> Element<'_, Message> {
        let chosen = self
            .settings
            .chosen_language()
            .filter(|tag| {
                prev::i18n::languages()
                    .iter()
                    .any(|(known, _)| known == tag)
            })
            .unwrap_or(SYSTEM_LANGUAGE);
        let system = (SYSTEM_LANGUAGE.to_owned(), system_language());
        let all = std::iter::once(system).chain(prev::i18n::languages().iter().cloned());
        let rows = all.map(|(tag, name)| {
            let mark = if tag == chosen {
                icon::icon(Icon::Check, 24)
            } else {
                icon::icon(Icon::Check, 24).style(|_| iced::widget::text::Style {
                    color: Some(iced::Color::TRANSPARENT),
                })
            };
            button::custom(
                Kind::Row,
                row![mark, filling(name)].spacing(16).align_y(Center),
            )
            .height(ROW)
            .width(Fill)
            .on_press(Message::Language(tag))
            .into()
        });
        ui::dir::column(rows).into()
    }
}

fn system_language() -> String {
    fl!(
        "settings-language-system",
        language = prev::i18n::system_language_name()
    )
}

fn filling<'a>(name: String) -> Element<'a, Message> {
    container(ui::styled(name, Type::BodyLarge))
        .width(Fill)
        .align_x(ui::dir::horizontal_start())
        .into()
}

/// A setting that opens a page of its own.
fn choice<'a>(value: String, glyph: Icon, message: Message) -> Element<'a, Message> {
    button::custom(
        Kind::Row,
        row![
            icon::icon(glyph, 24),
            filling(value),
            icon::icon(
                if ui::dir::rtl() {
                    Icon::ChevronLeft
                } else {
                    Icon::ChevronRight
                },
                24
            )
            .style(style::on_surface_variant),
        ]
        .spacing(16)
        .align_y(Center),
    )
    .height(ROW)
    .width(Fill)
    .on_press(message)
    .into()
}
