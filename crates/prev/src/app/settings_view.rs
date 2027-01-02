//! The Settings dialog: a fixed header with the title, close button and
//! tabs, and below it the chosen tab's settings, which scroll.

use iced::widget::space;
use iced::{Element, Size};
use prev::column;
use prev::shortcuts::{self, Action};
use prev::ui::following::Accent;
use prev::ui::settings::{
    Amount, Dialog, accent_row, appearance_row, dialog, field_row, footnote, slider_row, switch_row,
};
use prev::ui::{self, Icon, Type, component, style};

use iced::window;

use prev::look::{chosen_accent, shown_appearance, wanted_look};

use super::{Message, Prev};

/// The tabs Settings is split into.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum SettingsTab {
    #[default]
    General,
    Appearance,
    Assistant,
    Agents,
    Storage,
}

/// One size for every tab, so the dialog does not jump when the tab changes.
const DIALOG_SIZE: Size = Size::new(520.0, 720.0);

impl Prev {
    pub(super) fn settings_dialog(&self, id: window::Id) -> Element<'_, Message> {
        // Icons, named in their tooltips.
        let tab = |icon: Icon, label: String, which: SettingsTab| component::Tab {
            label: prev::i18n::lasting(label),
            icon: Some(icon),
            selected: self.settings_tab == which,
            on_press: Message::SettingsTab(which),
        };
        let mut tabs = vec![
            tab(
                Icon::Tune,
                prev::fl!("settings-tab-general"),
                SettingsTab::General,
            ),
            tab(
                Icon::DarkMode,
                prev::fl!("settings-appearance"),
                SettingsTab::Appearance,
            ),
            tab(
                Icon::SmartToy,
                prev::fl!("settings-tab-assistant"),
                SettingsTab::Assistant,
            ),
            tab(
                Icon::Hub,
                prev::fl!("settings-tab-agents"),
                SettingsTab::Agents,
            ),
            tab(
                Icon::FolderOpen,
                prev::fl!("settings-storage"),
                SettingsTab::Storage,
            ),
        ];
        if self.one_window {
            tabs.pop();
        }
        let mut content = match self.settings_tab {
            SettingsTab::General => self.general_settings(),
            SettingsTab::Appearance => self.appearance_settings(),
            SettingsTab::Assistant => column![self.assistant.view().map(Message::ModelSettings)],
            SettingsTab::Agents => self.agent_settings(),
            SettingsTab::Storage => self.storage_settings(),
        };
        if let Some(error) = &self.settings_error {
            content = content.push(ui::aligned(
                ui::styled(error, Type::BodyMedium).style(style::error_text),
            ));
        }
        let version = env!("CARGO_PKG_VERSION");
        let build = if prev_store::APP.is_production() {
            prev::fl!(
                "settings-version",
                version = version,
                build = env!("PREV_COMMIT")
            )
        } else {
            let build = concat!(env!("PREV_COMMIT"), ", ", env!("PREV_BUILT"), " UTC");
            prev::fl!(
                "settings-version-development",
                version = version,
                build = build
            )
        };
        dialog(Dialog {
            title: prev::fl!("settings-title"),
            tabs,
            content: content.into(),
            footer: footnote(build),
            on_close: Message::CloseSettings(id),
            size: DIALOG_SIZE,
            scroll: None,
        })
    }

    /// Languages, the default app, scans, the text editor's keys and updates.
    fn general_settings(&self) -> iced::widget::Column<'_, Message> {
        let mut general = column![
            component::section(prev::fl!("settings-language")),
            self.language_field(),
            component::section(prev::fl!("settings-input-language")),
            self.input_language_field(),
            ui::aligned(
                ui::styled(prev::fl!("settings-input-language-note"), Type::BodySmall)
                    .style(style::on_surface_variant)
            ),
        ]
        .spacing(12);
        // macOS lets no sandboxed app change the default app.
        if !prev_store::sandbox::active() && !self.one_window {
            general = general
                .push(component::section(prev::fl!("settings-default-app")))
                .push(self.default_app_view());
        }
        let mut general = general.extend([
            component::section(prev::fl!("app-recent")),
            switch_row(
                prev::fl!("settings-remember"),
                prev::fl!("settings-remember-note"),
                self.settings.remember_files,
                Message::RememberFilesToggled,
            ),
            component::section(prev::fl!("settings-scans")),
            self.downloads
                .view(&self.settings, prev::fl!("settings-recognize-note"))
                .map(Message::Recognition),
            component::section(prev::fl!("settings-text-editor")),
            switch_row(
                prev::fl!("settings-vim"),
                prev::fl!("settings-vim-note"),
                self.settings.vim_mode,
                Message::VimModeToggled,
            ),
        ]);
        if self.updater.shown() && !self.one_window {
            general = general.push(
                column![
                    component::section(self.updater.title()),
                    self.updater.view(Message::Update),
                ]
                .spacing(12),
            );
        }
        general
    }

    /// Light or dark, colors, fonts, and how windows look and move.
    fn appearance_settings(&self) -> iced::widget::Column<'_, Message> {
        let accent = self.system.accent(&wanted_look(&self.settings));
        let accent_note = match accent {
            Accent::Picked => prev::fl!("settings-accent-chosen-note"),
            Accent::Omarchy(theme) => prev::fl!("settings-omarchy-note", theme = theme),
            _ => prev::fl!("settings-system-accent-note"),
        };
        let follows = self.system.has_accent().then(|| {
            switch_row(
                prev::fl!("settings-system-accent"),
                accent_note,
                self.settings.system_accent,
                Message::SystemAccentToggled,
            )
        });
        let swatches = accent
            .is_picked()
            .then(|| accent_row(&[], chosen_accent(&self.settings), Message::AccentPicked));
        let animations_note = if self.system.look.animations != Some(false) {
            prev::fl!("settings-animations-note")
        } else {
            prev::fl!("settings-animations-reduced")
        };
        column![
            appearance_row(
                shown_appearance(self.settings.appearance),
                [
                    prev::fl!("settings-appearance-system"),
                    prev::fl!("settings-appearance-light"),
                    prev::fl!("settings-appearance-dark"),
                ],
                Message::AppearanceSelected,
            ),
            component::section(prev::fl!("settings-colors")),
            follows.unwrap_or_else(|| space().into()),
            swatches.unwrap_or_else(|| space().into()),
            component::section(prev::fl!("settings-fonts")),
            field_row(
                prev::fl!("settings-document-font"),
                prev::fl!("settings-document-font-note"),
                self.document_font_field(),
            ),
            field_row(
                prev::fl!("settings-raw-font"),
                prev::fl!("settings-raw-font-note"),
                self.editor_font_field(),
            ),
            component::section(prev::fl!("settings-windows")),
            switch_row(
                prev::fl!("settings-open-in-tabs"),
                prev::fl!(
                    "settings-open-in-tabs-note",
                    shortcut = shortcuts::label(Action::NewTab).unwrap_or_default()
                ),
                self.settings.open_in_tabs,
                Message::OpenInTabsToggled,
            ),
            switch_row(
                prev::fl!("settings-auto-hide"),
                prev::fl!("settings-auto-hide-note"),
                self.settings.auto_hide_toolbar,
                Message::AutoHideToolbarToggled,
            ),
            switch_row(
                prev::fl!("settings-animations"),
                animations_note,
                self.settings.animations,
                Message::AnimationsToggled,
            ),
            slider_row(
                Amount {
                    title: prev::fl!("settings-corner-radius"),
                    note: prev::fl!("settings-corner-radius-note"),
                    shown: prev::fl!(
                        "settings-corner-radius-value",
                        radius = format!("{:.0}", self.settings.corner_radius)
                    ),
                    value: self.settings.corner_radius,
                    range: 0.0..=32.0,
                    step: 1.0,
                },
                Message::CornerRadius,
                Message::SliderReleased,
            ),
            slider_row(
                Amount {
                    title: prev::fl!("settings-overlay"),
                    note: prev::fl!("settings-overlay-note"),
                    shown: prev::fl!(
                        "settings-overlay-value",
                        percent = format!("{:.0}", self.settings.overlay_transparency)
                    ),
                    value: self.settings.overlay_transparency,
                    range: 0.0..=90.0,
                    step: 5.0,
                },
                Message::OverlayTransparency,
                Message::SliderReleased,
            ),
        ]
        .spacing(12)
    }

    /// Outside control: whether agents may control prev, and what prev
    /// asks about first.
    fn agent_settings(&self) -> iced::widget::Column<'_, Message> {
        if self.one_window {
            return column![self.ask_before_view()];
        }
        column![
            switch_row(
                prev::fl!("settings-allow-outside-control"),
                prev::fl!("settings-allow-outside-control-note"),
                self.settings.outside_control,
                Message::OutsideControlToggled,
            ),
            self.allowed_agents_view(),
            self.ask_before_view(),
        ]
        .spacing(12)
    }

    /// Where prev keeps its files.
    fn storage_settings(&self) -> iced::widget::Column<'_, Message> {
        column![self.storage_view()].spacing(12)
    }
}
