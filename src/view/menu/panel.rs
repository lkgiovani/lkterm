//! Draws the menu.

use iced::widget::text::Wrapping;
use iced::widget::{button, column, container, mouse_area, opaque, pin, row, space, stack, text};
use iced::{Alignment, Background, Border, Color, Element, Length, Point, Shadow, Size, Vector};

use super::items::Line;
use crate::app::Message;
use crate::theme::ui;

pub(super) const WIDTH: f32 = 300.0;

pub(super) const ITEM_HEIGHT: f32 = 26.0;

pub(super) const SEPARATOR_HEIGHT: f32 = 9.0;

pub(super) const PADDING: f32 = 4.0;

/// The menu keeps this distance from the border of the window.
pub(super) const MARGIN: f32 = 4.0;

pub(super) fn height(lines: &[Line]) -> f32 {
    let content: f32 = lines
        .iter()
        .map(|line| match line {
            Line::Item { .. } => ITEM_HEIGHT,
            Line::Separator => SEPARATOR_HEIGHT,
        })
        .sum();

    content + 2.0 * PADDING
}

/// The top left corner of the menu: at the cursor, or moved so that the
/// whole menu is inside the window.
pub(super) fn place(cursor: Point, menu: Size, window: Size) -> Point {
    let fit = |cursor: f32, menu: f32, window: f32| cursor.min(window - menu - MARGIN).max(MARGIN);

    Point::new(
        fit(cursor.x, menu.width, window.width),
        fit(cursor.y, menu.height, window.height),
    )
}

/// The menu at its place, and the area around it that closes it.
pub(super) fn layer<'a>(position: Point, lines: Vec<Line>, window: Size) -> Element<'a, Message> {
    let corner = place(position, Size::new(WIDTH, height(&lines)), window);

    let panel = container(column(lines.into_iter().map(line)))
        .width(WIDTH)
        .padding(PADDING)
        .style(|_| {
            container::Style::default()
                .background(ui::HOVER)
                .border(Border::default().rounded(6).color(ui::BORDER).width(1))
                .shadow(Shadow {
                    color: Color::from_rgba(0.0, 0.0, 0.0, 0.5),
                    offset: Vector::new(0.0, 4.0),
                    blur_radius: 14.0,
                })
        });
    // A press beside the menu closes it, and does nothing else.
    let outside = mouse_area(space().width(Length::Fill).height(Length::Fill))
        .on_press(Message::MenuClose)
        .on_right_press(Message::MenuClose)
        .on_middle_press(Message::MenuClose);

    stack![opaque(outside), pin(opaque(panel)).x(corner.x).y(corner.y)].into()
}

pub(super) fn line<'a>(line: Line) -> Element<'a, Message> {
    let (label, shortcut, message) = match line {
        Line::Item {
            label,
            shortcut,
            message,
        } => (label, shortcut, message),
        Line::Separator => {
            let rule = container(space())
                .width(Length::Fill)
                .height(1)
                .style(|_| container::Style::default().background(ui::BORDER));
            return container(rule)
                .padding([(SEPARATOR_HEIGHT - 1.0) / 2.0, 6.0])
                .into();
        }
    };

    let content = row![
        container(text(label).size(13).wrapping(Wrapping::None))
            .width(Length::Fill)
            .clip(true),
        text(shortcut).size(12).color(ui::TEXT_DIM),
    ]
    .spacing(12)
    .height(Length::Fill)
    .align_y(Alignment::Center);

    button(content)
        .width(Length::Fill)
        .height(ITEM_HEIGHT)
        .padding([0, 10])
        .style(|_, status| {
            let background = match status {
                button::Status::Hovered | button::Status::Pressed => Some(ui::ACTIVE),
                _ => None,
            };
            let text_color = match status {
                button::Status::Disabled => ui::GRAY,
                _ => ui::TEXT,
            };

            button::Style {
                background: background.map(Background::Color),
                text_color,
                border: Border::default().rounded(4),
                ..button::Style::default()
            }
        })
        .on_press_maybe(message)
        .into()
}
