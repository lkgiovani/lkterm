//! The command palette, over the whole window.

use iced::widget::text::Wrapping;
use iced::widget::{button, column, container, mouse_area, opaque, row, space, text, text_input};
use iced::{Alignment, Background, Border, Color, Element, Length};

use crate::app::Message;
use crate::app::palette::{Message as PaletteMessage, Palette};
use crate::theme::ui;
use crate::view::sidebar::rename_style;

const WIDTH: f32 = 520.0;
/// The number of lines on screen. The marked line is always one of them.
const LINES: usize = 12;

pub fn field() -> iced::widget::Id {
    "palette-text".into()
}

pub fn view<'a>(palette: &Palette) -> Element<'a, Message> {
    let field = text_input("ir para uma aba, um workspace ou uma ação", &palette.text)
        .id(field())
        .on_input(|text| Message::Palette(PaletteMessage::Input(text)))
        .size(14)
        .padding([6, 8])
        .style(|_, _| rename_style());

    let first = first_line(palette.selected);
    let lines = palette
        .lines()
        .enumerate()
        .skip(first)
        .take(LINES)
        .map(|(index, entry)| {
            let marked = index == palette.selected;
            let content = row![
                container(text(entry.label.clone()).size(13).wrapping(Wrapping::None))
                    .width(Length::Fill)
                    .clip(true),
                text(if entry.shortcut.is_empty() {
                    entry.kind.clone()
                } else {
                    entry.shortcut.clone()
                })
                .size(12)
                .color(ui::TEXT_DIM),
            ]
            .spacing(12)
            .align_y(Alignment::Center);

            button(content)
                .width(Length::Fill)
                .padding([5, 8])
                .style(move |_, status| {
                    let hovered =
                        matches!(status, button::Status::Hovered | button::Status::Pressed);
                    let background = match (marked, hovered) {
                        (true, _) => Some(ui::ACTIVE),
                        (false, true) => Some(ui::BACKGROUND),
                        (false, false) => None,
                    };
                    button::Style {
                        background: background.map(Background::Color),
                        text_color: ui::TEXT,
                        border: Border::default().rounded(3),
                        ..button::Style::default()
                    }
                })
                .on_press(Message::Palette(PaletteMessage::Run(Some(index))))
                .into()
        });
    let mut list = column(lines).spacing(1);
    if palette.lines().next().is_none() {
        list = list.push(
            container(text("Nada com esse nome.").size(13).color(ui::TEXT_DIM)).padding([5, 8]),
        );
    }

    let panel = container(column![field, list].spacing(6))
        .width(WIDTH)
        .padding(8)
        .style(|_| {
            container::Style::default()
                .background(ui::HOVER)
                .border(Border::default().rounded(8).color(ui::BORDER).width(1))
        });
    let shade = mouse_area(
        container(space())
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| {
                container::Style::default().background(Color {
                    a: 0.35,
                    ..Color::BLACK
                })
            }),
    )
    .on_press(Message::Palette(PaletteMessage::Close));
    let place = container(opaque(panel))
        .width(Length::Fill)
        .align_x(Alignment::Center)
        .padding([60, 12]);

    opaque(iced::widget::stack![shade, place])
}

/// The first line on screen: the marked one is the last when it is far down.
fn first_line(selected: usize) -> usize {
    (selected + 1).saturating_sub(LINES)
}
