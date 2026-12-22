//! The left side of the window: the tab tree, and below it the line that
//! opens the settings page.

use iced::widget::text::Wrapping;
use iced::widget::{
    button, column, container, mouse_area, opaque, row, scrollable, space, text, text_input,
    tooltip,
};
use iced::{Alignment, Background, Border, Color, Element, Length, mouse};

use crate::app::{Message, settings, workspace};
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
/// One line of the tree.
pub struct Entry {
    pub id: NodeId,
    pub depth: usize,
    pub title: String,
    pub marker: Marker,
    pub active: bool,
    /// The tab is on screen together with the active tab.
    pub shown: bool,
    /// The other tabs of the split of this tab. They are on screen with it
    /// when the user selects one of them. Empty: the tab has no split.
    pub beside: Vec<NodeId>,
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

/// The field where the user types the name of a new workspace.
pub fn workspace_field() -> iced::widget::Id {
    "workspace-name".into()
}

/// The top of the tree: the workspace of the window, and the field for the
/// name of a new one.
#[derive(Debug, Clone, Default)]
pub struct Header {
    /// `None`: the window has no workspace.
    pub workspace: Option<String>,
    /// The name typed so far, and why the last one was refused.
    pub naming: Option<(String, Option<&'static str>)>,
}

/// The mark on the line of a tab that has a split.
pub fn split_mark(tab: NodeId) -> iced::widget::Id {
    format!("split-mark-{tab}").into()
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
    /// Its Claude asks the user for something.
    Asking,
    /// Its Claude finished, and the user did not see it yet.
    Finished,
    /// The program was ended to free the memory. It starts again when the
    /// user opens the tab.
    Sleeping,
}

/// `width` is the width of the tree. `resizing` is true while the user drags
/// its edge. `moving` is the tab that the user moves to another place with
/// two presses. `dragged` is the tab that the user drags.
///
/// The tree is a layer over the terminal. During a drag it is wider or
/// narrower than the space the terminal left for it.
pub fn view<'a>(
    entries: Vec<Entry>,
    width: f32,
    resizing: bool,
    settings_open: bool,
    moving: Option<NodeId>,
    dragged: Option<NodeId>,
    top: Header,
) -> Element<'a, Message> {
    let header = row![
        workspace_button(top.workspace),
        space().width(Length::Fill),
        action(
            "+",
            "Nova aba (Ctrl+Shift+T)".to_string(),
            tooltip::Position::Bottom,
            Message::New {
                profile: None,
                child: false
            }
        ),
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

    // The part of the tree below the last line is a place too: a tab that
    // the user lets go there goes to the end of the top level.
    let mut tabs = drag_area(scrollable(tabs).height(Length::Fill));
    if dragged.is_some() {
        tabs = tabs.on_over(|zone| Message::DragOverTree(zone.is_some()));
    }
    let panel = column![header]
        .push(top.naming.map(|(text, error)| naming(text, error)))
        .push(moving.map(move_hint))
        .push(tabs);
    let panel = column![
        panel.height(Length::Fill),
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

/// The name of the workspace, or "abas" when the window has none. A press
/// opens the menu of the workspaces.
fn workspace_button<'a>(workspace: Option<String>) -> Element<'a, Message> {
    let (name, color) = match workspace {
        Some(name) => (name, ui::TEXT),
        None => ("abas".to_string(), ui::TEXT_DIM),
    };
    let content = row![
        text(name).size(12).color(color).wrapping(Wrapping::None),
        text("▾").size(10).color(ui::TEXT_DIM),
    ]
    .spacing(4)
    .align_y(Alignment::Center);

    hinted(
        button(content)
            .padding([2, 4])
            .style(|_, status| {
                let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                button::Style {
                    background: hovered.then_some(Background::Color(ui::HOVER)),
                    border: Border::default().rounded(3),
                    text_color: ui::TEXT,
                    ..button::Style::default()
                }
            })
            .on_press(Message::Workspace(workspace::Message::Menu)),
        "Workspaces".to_string(),
        tooltip::Position::Bottom,
    )
}

/// The field for the name of a new workspace. Enter accepts it. Esc or a
/// press elsewhere closes it.
fn naming<'a>(name: String, error: Option<&'static str>) -> Element<'a, Message> {
    let field = text_input("nome do workspace", &name)
        .id(workspace_field())
        .on_input(|text| Message::Workspace(workspace::Message::Input(text)))
        .on_submit(Message::Workspace(workspace::Message::Submit))
        .size(13)
        .padding([2, 4])
        .style(|_, _| rename_style());
    let note = error.unwrap_or("Enter cria. Esc cancela.");
    let color = if error.is_some() {
        ui::RED
    } else {
        ui::TEXT_DIM
    };

    column![field, text(note).size(11).color(color)]
        .spacing(4)
        .padding([4.0, SIDE])
        .into()
}

/// The mark of a tab that has a split: a small window with two parts. The
/// user sees it also when the split is not on screen. The font of the user
/// may not have a symbol for this, so the mark is made of boxes.
fn split_sign<'a>(tab: NodeId, beside: &[NodeId], color: Color) -> Element<'a, Message> {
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
fn split_hint(beside: &[NodeId]) -> String {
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

/// The look of a field where the user types a name or a search.
pub fn rename_style() -> text_input::Style {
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

    hinted(control, hint, position)
}

/// Shows `hint` near `content` while the mouse is over it.
fn hinted<'a>(
    content: impl Into<Element<'a, Message>>,
    hint: String,
    position: tooltip::Position,
) -> Element<'a, Message> {
    let hint = container(text(hint).size(12).color(ui::TEXT))
        .padding([3, 6])
        .style(|_| {
            container::Style::default()
                .background(ui::HOVER)
                .border(Border::default().rounded(3).color(ui::BORDER).width(1))
        });

    tooltip(content, hint, position).into()
}

/// A thin line between two parts. The caller sets its size.
fn line<'a>(color: Color) -> container::Container<'a, Message> {
    container(space()).style(move |_| container::Style::default().background(color))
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
