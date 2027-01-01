//! The settings for scans: whether text is recognized in scanned PDFs,
//! and the languages it is recognized in, which prev downloads.

use std::collections::{BTreeMap, VecDeque};

use iced::futures::channel::mpsc;
use iced::widget::{progress_bar, space};
use iced::{Center, Element, Fill, Task};
use prev_pdf::worker::Ticket;
use prev_store::settings::Settings;

use crate::i18n::Describe;
use crate::info::human_size;
use crate::recognition::{self, DownloadError, Language, Languages};
use crate::ui::button::Kind;
use crate::ui::{self, Icon, Type, component, style};
use crate::{column, row};

#[derive(Debug, Clone)]
pub enum Message {
    Toggled(bool),
    Add(&'static Language),
    Remove(&'static Language),
    /// Download a language again that failed.
    Retry(&'static Language),
    /// Bytes received so far, by the download's number.
    Received(u64, u64),
    Downloaded(u64, Result<(), DownloadError>),
}

/// What a message asks of the app.
#[must_use]
#[derive(Default)]
pub struct Asks {
    pub task: Option<Task<Message>>,
    /// The settings changed, and are to be saved.
    pub save: bool,
    /// The languages scans are read in changed, and open documents are to take them up.
    pub reread: bool,
}

/// The languages being downloaded, one at a time.
#[derive(Default)]
pub struct Downloads {
    running: Option<Download>,
    waiting: VecDeque<&'static Language>,
    failed: BTreeMap<&'static str, DownloadError>,
    /// The number of the last download.
    last: u64,
}

struct Download {
    id: u64,
    language: &'static Language,
    received: u64,
    ticket: Ticket,
}

impl Downloads {
    fn wait_for(&mut self, language: &'static Language) {
        if recognition::BUNDLED {
            return;
        }
        self.failed.remove(language.code);
        let known = self.waiting.contains(&language)
            || self
                .running
                .as_ref()
                .is_some_and(|running| running.language == language);
        if !known {
            self.waiting.push_back(language);
        }
    }

    fn forget(&mut self, language: &Language) {
        self.failed.remove(language.code);
        self.waiting.retain(|waiting| *waiting != language);
        if let Some(running) = self.running.take_if(|running| running.language == language) {
            running.ticket.cancel();
        }
    }

    fn forget_all(&mut self) {
        if let Some(running) = self.running.take() {
            running.ticket.cancel();
        }
        self.waiting.clear();
        self.failed.clear();
    }

    /// Notes how download `id` went, and gives its language, unless it was
    /// cancelled.
    fn finished(
        &mut self,
        id: u64,
        result: Result<(), DownloadError>,
    ) -> Option<&'static Language> {
        let running = self.running.take_if(|running| running.id == id)?;
        if let Err(error) = result {
            self.failed.insert(running.language.code, error);
        }
        Some(running.language)
    }

    fn is_done(&self) -> bool {
        self.running.is_none() && self.waiting.is_empty()
    }

    fn start_next(&mut self) -> Task<Message> {
        if self.running.is_some() {
            return Task::none();
        }
        let Some(language) = self.waiting.pop_front() else {
            return Task::none();
        };
        self.last += 1;
        let id = self.last;
        let ticket = Ticket::new();
        self.running = Some(Download {
            id,
            language,
            received: 0,
            ticket: ticket.clone(),
        });
        let (sender, messages) = mpsc::unbounded();
        std::thread::spawn(move || {
            let send = |message| {
                let _ = sender.unbounded_send(message);
            };
            // A message for each percent is enough.
            let mut shown = 0;
            let result = match recognition::folder() {
                Some(folder) => recognition::download(language, &folder, &ticket, |received| {
                    let percent = received * 100 / language.size;
                    if percent != shown {
                        shown = percent;
                        send(Message::Received(id, received));
                    }
                }),
                None => Err(DownloadError::Save(crate::fl!("settings-no-location"))),
            };
            send(Message::Downloaded(id, result));
        });
        Task::run(messages, |message| message)
    }
}

/// An entry of the list of languages to add, with what it downloads.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Choice(&'static Language);

impl std::fmt::Display for Choice {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{} · {}", self.0.name, human_size(self.0.size))
    }
}

/// The languages in the settings that prev knows, each once.
fn chosen(codes: &[String]) -> Vec<&'static Language> {
    let mut languages = Vec::new();
    for language in codes.iter().filter_map(|code| recognition::language(code)) {
        if !languages.contains(&language) {
            languages.push(language);
        }
    }
    languages
}

/// Reads scans in the languages that are downloaded.
fn use_languages(settings: &Settings) {
    let languages = recognition::folder().and_then(|folder| {
        let names: Vec<String> = chosen(&settings.recognize_languages)
            .into_iter()
            .filter(|language| recognition::is_downloaded(&folder, language))
            .map(|language| language.code.to_owned())
            .collect();
        let on = settings.recognize_text && !names.is_empty();
        on.then_some(Languages { folder, names })
    });
    recognition::set_languages(languages);
}

impl Downloads {
    /// Takes up recognition as the settings have it when prev starts:
    /// downloads what is missing and deletes what is not in use.
    pub fn start(&mut self, settings: &Settings) -> Task<Message> {
        let Some(folder) = recognition::folder() else {
            return Task::none();
        };
        let mut languages = Vec::new();
        if settings.recognize_text {
            languages = chosen(&settings.recognize_languages);
        }
        recognition::tidy(&folder, &languages);
        for language in languages {
            if !recognition::is_downloaded(&folder, language) {
                self.wait_for(language);
            }
        }
        use_languages(settings);
        self.start_next()
    }

    pub fn update(&mut self, settings: &mut Settings, message: Message) -> Asks {
        match message {
            Message::Toggled(on) => {
                self.forget_all();
                settings.recognize_text = on;
                settings.recognize_languages = if on {
                    recognition::first_languages(&crate::i18n::language().tag)
                        .into_iter()
                        .map(|language| language.code.to_owned())
                        .collect()
                } else {
                    Vec::new()
                };
                Asks {
                    task: Some(self.start(settings)),
                    save: true,
                    reread: true,
                }
            }
            Message::Add(language) => {
                let codes = &mut settings.recognize_languages;
                let save = !codes.iter().any(|code| code == language.code);
                if save {
                    codes.push(language.code.to_owned());
                }
                self.wait_for(language);
                if recognition::BUNDLED {
                    use_languages(settings);
                }
                Asks {
                    task: Some(self.start_next()),
                    save,
                    reread: recognition::BUNDLED,
                }
            }
            Message::Retry(language) => {
                self.wait_for(language);
                Asks {
                    task: Some(self.start_next()),
                    ..Asks::default()
                }
            }
            Message::Remove(language) => {
                settings
                    .recognize_languages
                    .retain(|code| code != language.code);
                self.forget(language);
                if let Some(folder) = recognition::folder() {
                    recognition::delete(&folder, language);
                }
                use_languages(settings);
                Asks {
                    task: Some(self.start_next()),
                    save: true,
                    reread: true,
                }
            }
            Message::Received(id, received) => {
                if let Some(running) = &mut self.running
                    && running.id == id
                {
                    running.received = received;
                }
                Asks::default()
            }
            Message::Downloaded(id, result) => {
                if self.finished(id, result).is_none() {
                    return Asks::default();
                }
                // Once, with all of them, so pages are not read twice.
                if self.is_done() {
                    use_languages(settings);
                    Asks {
                        reread: true,
                        ..Asks::default()
                    }
                } else {
                    Asks {
                        task: Some(self.start_next()),
                        ..Asks::default()
                    }
                }
            }
        }
    }

    /// The switch, and while it is on, the languages.
    pub fn view<'a>(&'a self, settings: &Settings, note: String) -> Element<'a, Message> {
        let small = |text: String| {
            ui::aligned(ui::styled(text, Type::BodySmall).style(style::on_surface_variant))
        };
        let on = settings.recognize_text;
        let mut rows = column![crate::ui::settings::switch_row(
            crate::fl!("settings-recognize"),
            note,
            on,
            Message::Toggled,
        )]
        .spacing(12);
        if !on {
            let first = recognition::first_languages(&crate::i18n::language().tag);
            let size = first.iter().map(|language| language.size).sum();
            let names: Vec<&str> = first.iter().map(|language| language.name).collect();
            if recognition::BUNDLED {
                return rows.into();
            }
            return rows
                .push(small(crate::fl!(
                    "settings-recognize-download",
                    languages = names.join(", "),
                    size = human_size(size)
                )))
                .into();
        }
        let languages = chosen(&settings.recognize_languages);
        if languages.is_empty() {
            rows = rows.push(small(crate::fl!("settings-recognize-none")));
        }
        for &language in &languages {
            rows = rows.push(self.language_row(language));
        }
        let others: Vec<Choice> = recognition::LANGUAGES
            .iter()
            .filter(|language| !languages.contains(language))
            .map(Choice)
            .collect();
        rows.push(
            ui::dropdown::pick(others, None, move |choice: Choice| Message::Add(choice.0))
                .placeholder(crate::i18n::lasting(crate::fl!("settings-recognize-add")))
                .width(Fill),
        )
        .into()
    }

    /// A language with its size, or how its download goes.
    fn language_row(&self, language: &'static Language) -> Element<'_, Message> {
        let size = human_size(language.size);
        let running = self
            .running
            .as_ref()
            .filter(|running| running.language == language);
        let failed = self.failed.get(language.code);
        let detail = match (running, failed) {
            (Some(running), _) => crate::fl!(
                "settings-recognize-progress",
                done = human_size(running.received),
                size = size
            ),
            (None, Some(error)) => error.describe(),
            (None, None) if self.waiting.contains(&language) => {
                crate::fl!("settings-recognize-waiting", size = size)
            }
            (None, None) => size,
        };
        let detail = ui::styled(detail, Type::BodyMedium).style(if failed.is_some() {
            style::error_text
        } else {
            style::on_surface_variant
        });
        let bar: Element<'_, Message> = match running {
            Some(running) => progress_bar(0.0..=language.size as f32, running.received as f32)
                .girth(4.0)
                .into(),
            None => space().into(),
        };
        let again: Element<'_, Message> = if failed.is_some() {
            ui::button(Kind::Text, crate::fl!("settings-recognize-retry"))
                .on_press(Message::Retry(language))
                .into()
        } else {
            space().into()
        };
        row![
            column![
                ui::styled(language.name, Type::BodyLarge),
                ui::aligned(detail),
                bar,
            ]
            .spacing(2)
            .width(Fill),
            again,
            component::tip(
                ui::icon_button(Icon::Delete).on_press(Message::Remove(language)),
                crate::fl!("settings-recognize-remove", language = language.name)
            ),
        ]
        .spacing(8)
        .align_y(Center)
        .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn language(code: &str) -> &'static Language {
        recognition::language(code).unwrap()
    }

    #[test]
    fn unknown_and_repeated_languages_are_left_out() {
        let codes = ["heb", "klingon", "eng", "heb"].map(str::to_owned);
        assert_eq!(chosen(&codes), [language("heb"), language("eng")]);
    }

    #[test]
    fn results_of_cancelled_downloads_are_ignored() {
        let mut downloads = Downloads::default();
        let ticket = Ticket::new();
        downloads.running = Some(Download {
            id: 1,
            language: language("heb"),
            received: 0,
            ticket: ticket.clone(),
        });
        downloads.wait_for(language("heb"));
        assert!(downloads.waiting.is_empty(), "it is on its way");
        downloads.wait_for(language("eng"));
        downloads.wait_for(language("eng"));
        assert_eq!(downloads.waiting.len(), 1);
        downloads.forget(language("heb"));
        assert!(ticket.is_cancelled());
        assert_eq!(downloads.finished(1, Err(DownloadError::Cancelled)), None);
        assert!(downloads.failed.is_empty());
        assert!(!downloads.is_done());
        downloads.forget_all();
        assert!(downloads.is_done());
    }

    #[test]
    fn a_failed_download_can_be_tried_again() {
        let mut downloads = Downloads {
            running: Some(Download {
                id: 7,
                language: language("eng"),
                received: 10,
                ticket: Ticket::new(),
            }),
            ..Downloads::default()
        };
        let failed = downloads.finished(7, Err(DownloadError::Mismatch));
        assert_eq!(failed, Some(language("eng")));
        assert_eq!(downloads.failed["eng"], DownloadError::Mismatch);
        downloads.wait_for(language("eng"));
        assert!(downloads.failed.is_empty());
        assert_eq!(downloads.waiting, [language("eng")]);
    }
}
