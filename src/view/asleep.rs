//! The note over the terminal of a sleeping tab.

use iced::widget::{button, container, row, text};
use iced::{Alignment, Background, Border, Element, Length};

use crate::app::Message;
use crate::data::tabs::tree::NodeId;
use crate::theme::ui;

/// A note at the top of the terminal of tab `id`, with a button that wakes
/// it up. The last text of the tab stays visible below it.
pub fn note<'a>(id: NodeId) -> Element<'a, Message> {
    let wake = button(text("Acordar").size(13))
        .padding([4, 12])
        .style(|_, status| {
            let background = match status {
                button::Status::Hovered | button::Status::Pressed => ui::ACTIVE,
                _ => ui::BACKGROUND,
            };

            button::Style {
                background: Some(Background::Color(background)),
                text_color: ui::TEXT,
                border: Border::default().rounded(4).color(ui::ACCENT).width(1),
                ..button::Style::default()
            }
        })
        .on_press(Message::Wake(id));

    let content = row![
        text("Esta aba está dormindo. O Claude volta na mesma conversa.").size(13),
        wake,
    ]
    .spacing(14)
    .align_y(Alignment::Center);

    let panel = container(content).padding([8, 14]).style(|_| {
        container::Style::default()
            .background(ui::HOVER)
            .border(Border::default().rounded(6).color(ui::BORDER).width(1))
    });

    container(panel)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .padding(12)
        .into()
}
