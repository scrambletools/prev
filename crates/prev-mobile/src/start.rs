//! The screen with no file open: ways to open one, and those opened lately.

use iced::widget::{container, space, text};
use iced::{Center, Element, Fill, Padding, Size};
use prev::fl;
use prev::recents::PhoneRecent;
use prev::ui::button::{self, Kind};
use prev::ui::font::Type;
use prev::ui::icon::{self, Icon};
use prev::ui::{self, component, phone, style};
use prev::{column, row};

use crate::Message;
use crate::settings::{self, Page};

pub const RECENT_SHOWN: usize = 30;
const ROW: f32 = 56.0;

pub fn view<'a>(
    error: Option<&'a str>,
    recent: &'a [PhoneRecent],
    room: Size,
    insets: Padding,
) -> Element<'a, Message> {
    let settings = Message::Settings(settings::Message::Show(Some(Page::Main)));
    let bar = vec![
        container(phone::title("prev")).padding([0, 12]).into(),
        phone::tool(Icon::Settings, fl!("settings-title"), settings),
    ];
    let open = |kind, label: String, message| {
        ui::button(kind, label)
            .height(48.0)
            .on_press(message)
            .into()
    };
    let error = error.map(|error| {
        ui::styled(error, Type::BodyMedium)
            .center()
            .style(style::error_text)
    });
    let hint = ui::styled(fl!("phone-start-hint"), Type::BodyLarge)
        .center()
        .style(style::on_surface_variant);
    let mut ways: Vec<Element<'_, Message>> = vec![
        open(Kind::Filled, fl!("phone-open-document"), Message::Pick),
        open(Kind::Tonal, fl!("phone-open-image"), Message::PickImage),
    ];
    let sides = Padding {
        top: 0.0,
        bottom: 0.0,
        ..insets
    };
    let content: Element<'_, Message> = if recent.is_empty() {
        ways.push(open(Kind::Text, fl!("phone-open-sample"), Message::Sample));
        let logo = icon::icon(Icon::Draft, 56).style(style::primary_text);
        let welcome = column![logo, hint, error, space().height(8)]
            .extend(ways)
            .spacing(16)
            .align_x(Center)
            .max_width(360);
        container(welcome)
            .center(Fill)
            .padding(Padding {
                bottom: insets.bottom,
                ..sides
            })
            .padding(24)
            .into()
    } else {
        let wide = room.width >= phone::WIDE;
        let ways: Element<'_, Message> = if wide {
            ui::dir::row(ways).spacing(12).into()
        } else {
            ui::dir::column(ways)
                .spacing(12)
                .align_x(Center)
                .width(Fill)
                .into()
        };
        let heading = row![
            container(ui::styled(fl!("app-recent"), Type::TitleSmall).style(style::primary_text))
                .width(Fill)
                .align_x(ui::dir::horizontal_start()),
            ui::button(Kind::Text, fl!("app-recent-clear"))
                .height(44.0)
                .on_press(Message::ClearRecent),
        ]
        .align_y(Center);
        let files = ui::dir::column(recent.iter().enumerate().map(entry));
        let content = column![error, ways, column![heading, files]].spacing(20);
        let content = container(content).max_width(600).width(Fill);
        let content = container(content).center_x(Fill).padding(Padding {
            top: 20.0,
            right: 20.0 + insets.right,
            bottom: 20.0 + insets.bottom,
            left: 20.0 + insets.left,
        });
        phone::list(component::scroll(content).height(Fill), |_| {
            Message::Nothing
        })
    };
    column![phone::top(bar, insets), content].into()
}

fn entry((index, file): (usize, &PhoneRecent)) -> Element<'_, Message> {
    let name = ui::styled(file.name.as_str(), Type::BodyLarge).wrapping(text::Wrapping::None);
    button::custom(
        Kind::Row,
        row![
            icon::icon(file.icon(), 24).style(style::on_surface_variant),
            container(name)
                .width(Fill)
                .align_x(ui::dir::horizontal_start())
                .clip(true)
        ]
        .spacing(16)
        .align_y(Center),
    )
    .height(ROW)
    .width(Fill)
    .on_press(Message::OpenRecent(index))
    .into()
}
