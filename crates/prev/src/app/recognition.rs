//! Settings > General > Scans: whether text is recognized in scanned PDFs,
//! and the languages it is recognized in, which prev downloads.

use std::collections::{BTreeMap, VecDeque};

use iced::futures::channel::mpsc;
use iced::widget::{progress_bar, space};
use iced::{Center, Element, Fill, Task};
use prev::i18n::Describe;
use prev::info::human_size;
use prev::recognition::{self, DownloadError, Language, Languages};
use prev::ui::button::Kind;
use prev::ui::{self, Icon, Type, component, style};
use prev::{column, row};
use prev_pdf::worker::Ticket;

use super::{Message, Prev, TabId};

#[derive(Debug, Clone)]
pub enum RecognitionMessage {
    Toggled(bool),
    Add(&'static Language),
    Remove(&'static Language),
    /// Download a language again that failed.
    Retry(&'static Language),
    /// Bytes received so far, by the download's number.
    Received(u64, u64),
    Downloaded(u64, Result<(), DownloadError>),
}

/// The languages being downloaded, one at a time.
#[derive(Default)]
pub(super) struct Downloads {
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
                let _ = sender.unbounded_send(Message::Recognition(message));
            };
            // A message for each percent is enough.
            let mut shown = 0;
            let result = match recognition::folder() {
                Some(folder) => recognition::download(language, &folder, &ticket, |received| {
                    let percent = received * 100 / language.size;
                    if percent != shown {
                        shown = percent;
                        send(RecognitionMessage::Received(id, received));
                    }
                }),
                None => Err(DownloadError::Save(prev::fl!("settings-no-location"))),
            };
            send(RecognitionMessage::Downloaded(id, result));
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

impl Prev {
    /// Takes up recognition as the settings have it when prev starts:
    /// downloads what is missing and deletes what is not in use.
    pub(super) fn start_recognition(&mut self) -> Task<Message> {
        let Some(folder) = recognition::folder() else {
            return Task::none();
        };
        let mut languages = Vec::new();
        if self.settings.recognize_text {
            languages = chosen(&self.settings.recognize_languages);
        }
        recognition::tidy(&folder, &languages);
        for language in languages {
            if !recognition::is_downloaded(&folder, language) {
                self.downloads.wait_for(language);
            }
        }
        Task::batch([self.downloads.start_next(), self.use_languages()])
    }

    pub(super) fn recognition_update(&mut self, message: RecognitionMessage) -> Task<Message> {
        match message {
            RecognitionMessage::Toggled(on) => {
                self.downloads.forget_all();
                self.settings.recognize_text = on;
                self.settings.recognize_languages = if on {
                    recognition::first_languages(&prev::i18n::language().to_string())
                        .into_iter()
                        .map(|language| language.code.to_owned())
                        .collect()
                } else {
                    Vec::new()
                };
                self.save_settings();
                self.start_recognition()
            }
            RecognitionMessage::Add(language) => {
                let codes = &mut self.settings.recognize_languages;
                if !codes.iter().any(|code| code == language.code) {
                    codes.push(language.code.to_owned());
                    self.save_settings();
                }
                if recognition::BUNDLED {
                    return self.use_languages();
                }
                self.downloads.wait_for(language);
                self.downloads.start_next()
            }
            RecognitionMessage::Retry(language) => {
                self.downloads.wait_for(language);
                self.downloads.start_next()
            }
            RecognitionMessage::Remove(language) => {
                self.settings
                    .recognize_languages
                    .retain(|code| code != language.code);
                self.save_settings();
                self.downloads.forget(language);
                if let Some(folder) = recognition::folder() {
                    recognition::delete(&folder, language);
                }
                Task::batch([self.downloads.start_next(), self.use_languages()])
            }
            RecognitionMessage::Received(id, received) => {
                if let Some(running) = &mut self.downloads.running
                    && running.id == id
                {
                    running.received = received;
                }
                Task::none()
            }
            RecognitionMessage::Downloaded(id, result) => {
                if self.downloads.finished(id, result).is_none() {
                    return Task::none();
                }
                // Once, with all of them, so pages are not read twice.
                if self.downloads.is_done() {
                    self.use_languages()
                } else {
                    self.downloads.start_next()
                }
            }
        }
    }

    /// Reads scans in the languages that are downloaded, in every window.
    fn use_languages(&mut self) -> Task<Message> {
        let languages = recognition::folder().and_then(|folder| {
            let names: Vec<String> = chosen(&self.settings.recognize_languages)
                .into_iter()
                .filter(|language| recognition::is_downloaded(&folder, language))
                .map(|language| language.code.to_owned())
                .collect();
            let on = self.settings.recognize_text && !names.is_empty();
            on.then_some(Languages { folder, names })
        });
        recognition::set_languages(languages);
        let windows: Vec<TabId> = self.tabs.keys().copied().collect();
        Task::batch(
            windows
                .into_iter()
                .map(|id| self.with_pdf(id, |pdf| pdf.recognize_text())),
        )
    }

    /// The switch, and while it is on, the languages.
    pub(super) fn recognition_settings(&self) -> Element<'_, Message> {
        let send = Message::Recognition;
        let small = |text: String| {
            ui::aligned(ui::styled(text, Type::BodySmall).style(style::on_surface_variant))
        };
        let on = self.settings.recognize_text;
        let mut rows = column![super::settings_view::switch_row(
            prev::fl!("settings-recognize"),
            prev::fl!("settings-recognize-note"),
            on,
            |on| Message::Recognition(RecognitionMessage::Toggled(on)),
        )]
        .spacing(12);
        if !on {
            let first = recognition::first_languages(&prev::i18n::language().to_string());
            let size = first.iter().map(|language| language.size).sum();
            let names: Vec<&str> = first.iter().map(|language| language.name).collect();
            if recognition::BUNDLED {
                return rows.into();
            }
            return rows
                .push(small(prev::fl!(
                    "settings-recognize-download",
                    languages = names.join(", "),
                    size = human_size(size)
                )))
                .into();
        }
        let languages = chosen(&self.settings.recognize_languages);
        if languages.is_empty() {
            rows = rows.push(small(prev::fl!("settings-recognize-none")));
        }
        for &language in &languages {
            rows = rows.push(self.language_row(language));
        }
        let others: Vec<Choice> = recognition::offered()
            .filter(|language| !languages.contains(language))
            .map(Choice)
            .collect();
        rows.push(
            ui::dropdown::pick(others, None, move |choice: Choice| {
                send(RecognitionMessage::Add(choice.0))
            })
            .placeholder(prev::i18n::lasting(prev::fl!("settings-recognize-add")))
            .width(Fill),
        )
        .into()
    }

    /// A language with its size, or how its download goes.
    fn language_row(&self, language: &'static Language) -> Element<'_, Message> {
        let size = human_size(language.size);
        let running = self
            .downloads
            .running
            .as_ref()
            .filter(|running| running.language == language);
        let failed = self.downloads.failed.get(language.code);
        let detail = match (running, failed) {
            (Some(running), _) => prev::fl!(
                "settings-recognize-progress",
                done = human_size(running.received),
                size = size
            ),
            (None, Some(error)) => error.describe(),
            (None, None) if self.downloads.waiting.contains(&language) => {
                prev::fl!("settings-recognize-waiting", size = size)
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
            ui::button(Kind::Text, prev::fl!("settings-recognize-retry"))
                .on_press(Message::Recognition(RecognitionMessage::Retry(language)))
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
                ui::icon_button(Icon::Delete)
                    .on_press(Message::Recognition(RecognitionMessage::Remove(language))),
                prev::fl!("settings-recognize-remove", language = language.name)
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
