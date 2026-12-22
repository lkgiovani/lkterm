//! One line of the tree.

use iced::widget::text::Wrapping;
use iced::widget::{button, container, row, space, text, text_input, tooltip};
use iced::{Alignment, Background, Border, Color, Element, Length};

use super::{Entry, Marker, SIDE, hinted, line, rename_field, rename_style, split_mark};
use crate::app::Message;
use crate::data::tabs::tree::NodeId;
use crate::theme::ui;
use crate::widget::context_area::context_area;
use crate::widget::drag_area::drag_area;

/// Horizontal space for each level of the tree.
pub(super) const INDENT: f32 = 14.0;

pub(super) fn item<'a>(entry: Entry, dragged: Option<NodeId>) -> Element<'a, Message> {
    let (symbol, color) = match entry.marker {
        Marker::Running if entry.active => ("●", ui::ACCENT),
        Marker::Running => ("●", ui::PURPLE),
        Marker::Unread => ("●", ui::GREEN),
        Marker::Done => ("✓", ui::GRAY),
        Marker::Failed => ("✗", ui::RED),
        Marker::Asking => ("!", ui::YELLOW),
        Marker::Finished => ("◆", ui::GREEN),
        Marker::Sleeping => ("z", ui::TEXT_DIM),
    };
    let id = entry.id;
    let renaming = entry.rename.is_some();
    let look = Look {
        active: entry.active,
        // A tab that is on screen, or that has the menu, looks like a tab
        // under the mouse.
        lit: entry.shown || entry.targeted,
        moving: entry.moving,
    };

    let start = row![
        space().width(entry.depth as f32 * INDENT),
        text(symbol).size(11).color(color),
        text(entry.id.to_string()).size(12).color(ui::TEXT_DIM),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let line: Element<'a, Message> = match entry.rename {
        Some(title) => {
            let field = text_input("título da aba", &title)
                .id(rename_field())
                .on_input(Message::RenameInput)
                .on_submit(Message::RenameSubmit)
                .size(13)
                .padding([1, 4])
                .style(|_, _| rename_style());

            container(start.push(field))
                .width(Length::Fill)
                .padding([3.0, SIDE])
                .style(|_| container::Style::default().background(ui::HOVER))
                .into()
        }
        None => {
            // The title has the width that the mark does not use. A long
            // title does not push the mark out of the line.
            let title = container(text(entry.title).size(13).wrapping(Wrapping::None))
                .width(Length::Fill)
                .clip(true);
            let mut content = start.push(title);
            if !entry.beside.is_empty() {
                // Brighter while the split is on screen.
                let color = if entry.active || entry.shown {
                    ui::TEXT
                } else {
                    ui::TEXT_DIM
                };
                content = content.push(split_sign(id, &entry.beside, color));
            }

            button(content)
                .width(Length::Fill)
                .padding([5.0, SIDE])
                .clip(true)
                .style(move |_, status| item_style(look, status))
                .on_press(Message::Select(id))
                .into()
        }
    };

    // A press on the line and a move of the mouse start a drag. During a
    // drag, each line tells when the mouse is over it, and the dragged
    // line tells when the user lets go.
    let mut line = drag_area(line);
    if !renaming {
        line = line.on_grab(Message::DragStart(id));
    }
    if dragged.is_some() {
        line = line.on_over(move |zone| Message::DragOver { tab: id, zone });
    }
    if dragged == Some(id) {
        line = line.on_drop(Message::DragEnd);
    }
    if let Some(drop) = entry.drop {
        let inset = SIDE + drop.depth as f32 * INDENT;
        line = line.mark(drop.zone, inset, ui::ACCENT);
    }

    context_area(line, move |position| Message::TreeMenu {
        tab: Some(id),
        position,
    })
}

/// The mark of a tab that has a split: a small window with two parts. The
/// user sees it also when the split is not on screen. The font of the user
/// may not have a symbol for this, so the mark is made of boxes.
pub(super) fn split_sign<'a>(tab: NodeId, beside: &[NodeId], color: Color) -> Element<'a, Message> {
    let sign = container(line(color).width(1).height(Length::Fill))
        .id(split_mark(tab))
        .center_x(13)
        .height(10)
        .style(move |_| {
            container::Style::default().border(Border::default().rounded(2).color(color).width(1))
        });

    // Some space around the sign: a place for the mouse to stop.
    hinted(
        container(sign).padding([2, 3]),
        split_hint(beside),
        tooltip::Position::Bottom,
    )
}

/// Tells which tabs are on screen together with the tab of the mark.
pub(super) fn split_hint(beside: &[NodeId]) -> String {
    let mut tabs: Vec<NodeId> = beside.to_vec();
    tabs.sort_unstable();
    let names: Vec<String> = tabs.iter().map(NodeId::to_string).collect();

    match names.as_slice() {
        [] => String::new(),
        [one] => format!("Divide a tela com a aba {one}"),
        [first @ .., last] => {
            format!("Divide a tela com as abas {} e {last}", first.join(", "))
        }
    }
}

/// How one line of the tree looks.
#[derive(Clone, Copy)]
pub(super) struct Look {
    active: bool,
    lit: bool,
    moving: bool,
}

pub(super) fn item_style(look: Look, status: button::Status) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    let background = match (look.active, look.lit || hovered) {
        (true, _) => Some(ui::ACTIVE),
        (false, true) => Some(ui::HOVER),
        (false, false) => None,
    };

    button::Style {
        background: background.map(Background::Color),
        // The tab that moves is gray: it is not a place to move it to.
        text_color: if look.moving { ui::GRAY } else { ui::TEXT },
        ..button::Style::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hint_of_a_split_names_the_other_tabs_in_order() {
        assert_eq!(split_hint(&[4]), "Divide a tela com a aba 4");
        assert_eq!(split_hint(&[7, 2]), "Divide a tela com as abas 2 e 7");
        assert_eq!(split_hint(&[9, 3, 5]), "Divide a tela com as abas 3, 5 e 9");
    }
}
