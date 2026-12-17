//! The left side of the window: the tab tree, and below it the profiles a
//! new tab can start with.

use iced::widget::text::Wrapping;
use iced::widget::{
    button, column, container, mouse_area, opaque, row, scrollable, space, text, text_input,
    tooltip,
};
use iced::{Alignment, Background, Border, Color, Element, Length, mouse};

use crate::app::{Message, settings};
use crate::data::profile::Profile;
use crate::data::tree::NodeId;
use crate::theme::ui;
use crate::widget::context_area::context_area;
use crate::widget::drag_area::{Zone, drag_area};

/// Width of the edge that the user drags to resize the tree. One pixel of
/// it is the visible line. The rest is the gap before the terminal.
pub const EDGE: f32 = 6.0;
/// Horizontal space for each level of the tree.
const INDENT: f32 = 14.0;
/// Space between the side of the tree and the content of a line.
const SIDE: f32 = 8.0;
/// The shortcut Ctrl+Shift+<digit> exists for this number of profiles.
pub const PROFILE_SHORTCUTS: usize = 9;

/// One line of the tree.
pub struct Entry {
    pub id: NodeId,
    pub depth: usize,
    pub title: String,
    pub marker: Marker,
    pub active: bool,
    /// The tab is on screen together with the active tab.
    pub shown: bool,
    /// The menu of the right mouse button is open for this tab.
    pub targeted: bool,
    /// The user types a new title for this tab: the text so far.
    pub rename: Option<String>,
    /// The user moves this tab to another place of the tree.
    pub moving: bool,
    /// The tab that the user drags would go to this place.
    pub drop: Option<DropMark>,
}

/// The place where a dragged tab would go, shown on the line under the
/// mouse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DropMark {
    /// The middle: the dragged tab becomes a child of this tab. An edge: it
    /// goes above or below this line.
    pub zone: Zone,
    /// The level of the tree where the dragged tab would be.
    pub depth: usize,
}

/// The field where the user types the title of a tab.
pub fn rename_field() -> iced::widget::Id {
    "rename-tab".into()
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
/// its edge. `moving` is the tab that the user moves to another place with
/// two presses. `dragged` is the tab that the user drags.
///
/// The tree is a layer over the terminal. During a drag it is wider or
/// narrower than the space the terminal left for it.
pub fn view<'a>(
    entries: Vec<Entry>,
    profiles: &'a [Profile],
    width: f32,
    resizing: bool,
    settings_open: bool,
    moving: Option<NodeId>,
    dragged: Option<NodeId>,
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

    let tabs = column(entries.into_iter().map(|entry| item(entry, dragged))).spacing(1);

    let launchers = profiles
        .iter()
        .enumerate()
        .map(|(index, profile)| launcher(index, profile));
    let new_tab = column![container(label("nova aba")).padding([6, 8])]
        .extend(launchers)
        .padding(iced::padding::bottom(6));

    // The part of the tree below the last line is a place too: a tab that
    // the user lets go there goes to the end of the top level.
    let mut tabs = drag_area(scrollable(tabs).height(Length::Fill));
    if dragged.is_some() {
        tabs = tabs.on_over(|zone| Message::DragOverTree(zone.is_some()));
    }
    let panel = column![header].push(moving.map(move_hint)).push(tabs);
    let panel = column![
        panel.height(Length::Fill),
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

fn item<'a>(entry: Entry, dragged: Option<NodeId>) -> Element<'a, Message> {
    let (symbol, color) = match entry.marker {
        Marker::Running if entry.active => ("●", ui::ACCENT),
        Marker::Running => ("●", ui::PURPLE),
        Marker::Unread => ("●", ui::GREEN),
        Marker::Done => ("✓", ui::GRAY),
        Marker::Failed => ("✗", ui::RED),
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
            let content = start.push(text(entry.title).size(13).wrapping(Wrapping::None));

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

/// How one line of the tree looks.
#[derive(Clone, Copy)]
struct Look {
    active: bool,
    lit: bool,
    moving: bool,
}

fn item_style(look: Look, status: button::Status) -> button::Style {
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

fn rename_style() -> text_input::Style {
    text_input::Style {
        background: Background::Color(ui::BACKGROUND),
        border: Border::default().rounded(3).color(ui::ACCENT).width(1),
        icon: ui::TEXT_DIM,
        placeholder: ui::GRAY,
        value: ui::TEXT,
        selection: ui::PURPLE,
    }
}

/// What the user does next while a tab moves, and the two ways out.
fn move_hint<'a>(tab: NodeId) -> Element<'a, Message> {
    let choice = |label: &'a str, message: Message| {
        button(text(label).size(12))
            .padding([2, 7])
            .style(|_, status| {
                let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);

                button::Style {
                    background: Some(Background::Color(if hovered {
                        ui::ACTIVE
                    } else {
                        ui::BACKGROUND
                    })),
                    text_color: ui::TEXT,
                    border: Border::default().rounded(3).color(ui::BORDER).width(1),
                    ..button::Style::default()
                }
            })
            .on_press(message)
    };
    let to_top_level = Message::MoveTo { tab, parent: None };

    container(
        column![
            text(format!("Mover a aba {tab}")).size(13),
            text("Clique na aba que vai ser a mãe.")
                .size(12)
                .color(ui::TEXT_DIM),
            row![
                choice("aba principal", to_top_level),
                choice("cancelar", Message::Cancel),
            ]
            .spacing(6),
        ]
        .spacing(5),
    )
    .width(Length::Fill)
    .padding([7, 8])
    .style(|_| container::Style::default().background(ui::HOVER))
    .into()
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
