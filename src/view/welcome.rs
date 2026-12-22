//! What the window shows when no tab is open.

use iced::widget::{button, column, container, row, space, text};
use iced::{Alignment, Background, Border, Element, Length};

use crate::app::Message;
use crate::data::shell::profile::{Profile, SHORTCUTS as PROFILE_SHORTCUTS};
use crate::theme::ui;

/// Width of the buttons, so that all of them have the same size.
const BUTTON_WIDTH: f32 = 280.0;

pub fn view<'a>(profiles: &'a [Profile]) -> Element<'a, Message> {
    let buttons = profiles
        .iter()
        .enumerate()
        .map(|(index, profile)| open_button(index, profile));

    let content = column![
        text("Nenhuma aba aberta").size(16),
        text("Abra uma aba para continuar.")
            .size(13)
            .color(ui::TEXT_DIM),
        space().height(8),
    ]
    .extend(buttons)
    .spacing(6)
    .align_x(Alignment::Center);

    container(content).center(Length::Fill).into()
}

/// A button that opens a tab with one profile.
fn open_button<'a>(index: usize, profile: &'a Profile) -> Element<'a, Message> {
    let shortcut = if index < PROFILE_SHORTCUTS {
        format!("Ctrl+Shift+{}", index + 1)
    } else {
        String::new()
    };
    let content = row![
        text(format!("Nova aba {}", profile.name)).size(13),
        space().width(Length::Fill),
        text(shortcut).size(12).color(ui::TEXT_DIM),
    ]
    .align_y(Alignment::Center);

    button(content)
        .width(BUTTON_WIDTH)
        .padding([7, 12])
        .style(|_, status| {
            let background = match status {
                button::Status::Hovered | button::Status::Pressed => ui::ACTIVE,
                _ => ui::HOVER,
            };

            button::Style {
                background: Some(Background::Color(background)),
                text_color: ui::TEXT,
                border: Border::default().rounded(4).color(ui::BORDER).width(1),
                ..button::Style::default()
            }
        })
        .on_press(Message::New {
            profile: Some(index),
            child: false,
        })
        .into()
}
