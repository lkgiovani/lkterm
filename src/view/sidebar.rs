//! The left side of the window: the tab tree, and below it the profiles a
//! new tab can start with.

use iced::widget::text::Wrapping;
use iced::widget::{
    button, column, container, mouse_area, opaque, row, scrollable, space, text, tooltip,
};
use iced::{Alignment, Background, Border, Color, Element, Length, mouse};

use crate::app::{Message, settings};
use crate::data::profile::Profile;
use crate::data::tree::NodeId;
use crate::theme::ui;
use crate::widget::context_area::context_area;

/// Width of the edge that the user drags to resize the tree. One pixel of
/// it is the visible line. The rest is the gap before the terminal.
pub const EDGE: f32 = 6.0;
/// Horizontal space for each level of the tree.
const INDENT: f32 = 14.0;
/// The shortcut Ctrl+Shift+<digit> exists for this number of profiles.
pub const PROFILE_SHORTCUTS: usize = 9;

/// One line of the tree.
pub struct Entry {
    pub id: NodeId,
    pub depth: usize,
    pub title: String,
    pub marker: Marker,
    pub active: bool,
    /// The menu of the right mouse button is open for this tab.
    pub targeted: bool,
}

/// What the program of a tab is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Marker {
    /// Running, and its output was seen.
    Running,
    /// Running, with output that was not seen yet.
    Unread,
    /// Ended with exit code 0, or without a code.
    Done,
    /// Ended with another exit code.
    Failed,
}

/// `width` is the width of the tree. `resizing` is true while the user drags
/// its edge.
///
/// The tree is a layer over the terminal. During a drag it is wider or
/// narrower than the space the terminal left for it.
pub fn view<'a>(
    entries: Vec<Entry>,
    profiles: &'a [Profile],
    width: f32,
    resizing: bool,
    settings_open: bool,
) -> Element<'a, Message> {
    let header = row![
        label("abas"),
        space().width(Length::Fill),
        action(
            "×",
            "Fechar a aba e as filhas (Ctrl+Shift+W)".to_string(),
            tooltip::Position::Bottom,
            Message::CloseActive
        ),
    ]
    .align_y(Alignment::Center)
    .padding([6, 8]);

    let tabs = column(entries.into_iter().map(item)).spacing(1);

    let launchers = profiles
        .iter()
        .enumerate()
        .map(|(index, profile)| launcher(index, profile));
    let new_tab = column![container(label("nova aba")).padding([6, 8])]
        .extend(launchers)
        .padding(iced::padding::bottom(6));

    let panel = column![
        header,
        scrollable(tabs).height(Length::Fill),
        line(ui::BORDER).width(Length::Fill).height(1),
        new_tab,
        line(ui::BORDER).width(Length::Fill).height(1),
        settings_row(settings_open),
    ]
    .width(width)
    .height(Length::Fill);

    let edge_color = if resizing { ui::ACCENT } else { ui::BORDER };
    let edge = mouse_area(row![
        line(edge_color).width(1).height(Length::Fill),
        space().width(EDGE - 1.0).height(Length::Fill),
    ])
    .interaction(mouse::Interaction::ResizingHorizontally)
    .on_press(Message::SidebarResizeStart)
    .on_double_click(Message::SidebarResizeReset);

    let panel = container(panel).style(|_| container::Style::default().background(ui::BACKGROUND));
    // The right button on a tab opens the menu of that tab. Here it is for
    // the rest of the tree.
    let panel = context_area(panel, |position| Message::TreeMenu {
        tab: None,
        position,
    });

    // Opaque: the mouse does not reach the terminal below the tree.
    opaque(row![panel, edge])
}

fn item<'a>(entry: Entry) -> Element<'a, Message> {
    let (symbol, color) = match entry.marker {
        Marker::Running if entry.active => ("●", ui::ACCENT),
        Marker::Running => ("●", ui::PURPLE),
        Marker::Unread => ("●", ui::GREEN),
        Marker::Done => ("✓", ui::GRAY),
        Marker::Failed => ("✗", ui::RED),
    };
    let (id, active, targeted) = (entry.id, entry.active, entry.targeted);

    let content = row![
        space().width(entry.depth as f32 * INDENT),
        text(symbol).size(11).color(color),
        text(entry.id.to_string()).size(12).color(ui::TEXT_DIM),
        text(entry.title).size(13).wrapping(Wrapping::None),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let button = button(content)
        .width(Length::Fill)
        .padding([5, 8])
        .clip(true)
        .style(move |_, status| item_style(active, targeted, status));

    context_area(button.on_press(Message::Select(id)), move |position| {
        Message::TreeMenu {
            tab: Some(id),
            position,
        }
    })
}

/// `targeted`: the menu of the right mouse button is open for the tab. The
/// tab then looks like a tab under the mouse, so the user sees which tab
/// the menu is for.
fn item_style(active: bool, targeted: bool, status: button::Status) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    let background = match (active, targeted || hovered) {
        (true, _) => Some(ui::ACTIVE),
        (false, true) => Some(ui::HOVER),
        (false, false) => None,
    };

    button::Style {
        background: background.map(Background::Color),
        text_color: ui::TEXT,
        ..button::Style::default()
    }
}

/// One profile: its name, a button for a new tab and one for a new child of
/// the tab on screen.
fn launcher<'a>(index: usize, profile: &'a Profile) -> Element<'a, Message> {
    let name = &profile.name;
    let (number, new_tab_hint) = if index < PROFILE_SHORTCUTS {
        let number = (index + 1).to_string();
        let hint = format!("Nova aba {name} (Ctrl+Shift+{number})");
        (number, hint)
    } else {
        (String::new(), format!("Nova aba {name}"))
    };

    row![
        text(number).size(12).color(ui::TEXT_DIM).width(10),
        // The name gives way when the tree is narrow. The buttons stay.
        container(text(name).size(13).wrapping(Wrapping::None))
            .width(Length::Fill)
            .clip(true),
        action(
            "+",
            new_tab_hint,
            tooltip::Position::Top,
            Message::New {
                profile: Some(index),
                child: false
            }
        ),
        action(
            "↳",
            format!("Nova filha {name} da aba atual"),
            tooltip::Position::Top,
            Message::New {
                profile: Some(index),
                child: true
            }
        ),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .padding([2, 8])
    .into()
}

/// The line that opens the settings page. `open`: the page is on screen.
fn settings_row<'a>(open: bool) -> Element<'a, Message> {
    let content = row![
        container(text("configurações").size(12).wrapping(Wrapping::None))
            .width(Length::Fill)
            .clip(true),
        text("Ctrl+,").size(12).color(ui::TEXT_DIM),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    button(content)
        .width(Length::Fill)
        .padding([6, 8])
        .style(move |_, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            let background = match (open, hovered) {
                (true, _) => Some(ui::ACTIVE),
                (false, true) => Some(ui::HOVER),
                (false, false) => None,
            };

            button::Style {
                background: background.map(Background::Color),
                text_color: if open || hovered {
                    ui::TEXT
                } else {
                    ui::TEXT_DIM
                },
                ..button::Style::default()
            }
        })
        .on_press(Message::Settings(settings::Message::Toggle))
        .into()
}

/// A small button with a tooltip.
fn action<'a>(
    symbol: &'a str,
    hint: String,
    position: tooltip::Position,
    message: Message,
) -> Element<'a, Message> {
    let control = button(text(symbol).size(14))
        .padding([1, 7])
        .style(|_, status| {
            let background = match status {
                button::Status::Hovered | button::Status::Pressed => Some(ui::HOVER),
                _ => None,
            };

            button::Style {
                background: background.map(Background::Color),
                text_color: ui::TEXT,
                border: Border::default().rounded(3),
                ..button::Style::default()
            }
        })
        .on_press(message);

    let hint = container(text(hint).size(12).color(ui::TEXT))
        .padding([3, 6])
        .style(|_| {
            container::Style::default()
                .background(ui::HOVER)
                .border(Border::default().rounded(3).color(ui::BORDER).width(1))
        });

    tooltip(control, hint, position).into()
}

/// The small gray title of a section.
fn label<'a>(name: &'a str) -> Element<'a, Message> {
    text(name).size(12).color(ui::TEXT_DIM).into()
}

/// A thin line between two parts. The caller sets its size.
fn line<'a>(color: Color) -> container::Container<'a, Message> {
    container(space()).style(move |_| container::Style::default().background(color))
}
