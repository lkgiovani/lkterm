//! The field of the search, over the terminal of its tab.

use iced::widget::{button, container, opaque, row, text, text_input};
use iced::{Alignment, Background, Border, Element, Length};
use iced_term::Step;

use crate::app::Message;
use crate::app::search::{Message as SearchMessage, Search};
use crate::theme::ui;
use crate::view::sidebar::rename_style;

pub fn field() -> iced::widget::Id {
    "search-text".into()
}

pub fn view<'a>(search: &Search) -> Element<'a, Message> {
    let field = text_input("buscar", &search.text)
        .id(field())
        .on_input(|text| Message::Search(SearchMessage::Input(text)))
        .size(13)
        .width(220)
        .padding([3, 6])
        .style(|_, _| rename_style());
    let nothing = search.found.total == 0 && !search.text.is_empty();
    let count = text(format!("{}/{}", search.found.current, search.found.total))
        .size(12)
        .color(if nothing { ui::RED } else { ui::TEXT_DIM });
    let control = |label: &'a str, message| {
        button(text(label).size(13))
            .padding([2, 7])
            .style(|_, status| {
                let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                button::Style {
                    background: hovered.then_some(Background::Color(ui::ACTIVE)),
                    text_color: ui::TEXT,
                    border: Border::default().rounded(3),
                    ..button::Style::default()
                }
            })
            .on_press(Message::Search(message))
    };

    let panel = container(
        row![
            field,
            count,
            control("↑", SearchMessage::Step(Step::Up)),
            control("↓", SearchMessage::Step(Step::Down)),
            control("×", SearchMessage::Close),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .padding([5, 8])
    .style(|_| {
        container::Style::default()
            .background(ui::HOVER)
            .border(Border::default().rounded(6).color(ui::BORDER).width(1))
    });

    container(opaque(panel))
        .width(Length::Fill)
        .align_x(Alignment::End)
        .padding(10)
        .into()
}
