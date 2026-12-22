//! The menu of the right mouse button: on the terminal, and on the tab tree.

use iced::widget::text::Wrapping;
use iced::widget::{
    button, column, container, mouse_area, opaque, pin, responsive, row, space, stack, text,
};
use iced::{Alignment, Background, Border, Color, Element, Length, Point, Shadow, Size, Vector};

use crate::app::{Message, search, workspace};
use crate::data::profile::{Profile, SHORTCUTS as PROFILE_SHORTCUTS};
use crate::data::split::Side;
use crate::data::tree::NodeId;
use crate::theme::ui;

const WIDTH: f32 = 300.0;
const ITEM_HEIGHT: f32 = 26.0;
const SEPARATOR_HEIGHT: f32 = 9.0;
const PADDING: f32 = 4.0;
/// The menu keeps this distance from the border of the window.
const MARGIN: f32 = 4.0;

/// An open menu.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Menu {
    /// Where the user pressed the button, in the window.
    pub position: Point,
    pub target: Target,
    pub page: Page,
}

/// A menu has two pages of items. The user sees one of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    /// What the user can do with the target.
    Main,
    /// One item for each profile: a new tab with that one, in the place of
    /// the default one.
    Profiles,
    /// One item for each Claude account: the account of the workspace.
    Accounts,
}

/// What the user pressed the button on. It decides the items of the menu.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Target {
    /// The terminal of the tab on screen: copy, paste, split, rename,
    /// close.
    Terminal {
        /// The tab has selected text.
        can_copy: bool,
        /// The tab has tabs below it. They close together with it.
        has_children: bool,
        /// The tab shares the screen with other tabs.
        in_split: bool,
    },
    /// A tab of the tree: new tabs, new children of this tab, its place on
    /// screen and in the tree, its title, close it.
    Tab {
        id: NodeId,
        /// The tab is the one on screen.
        active: bool,
        has_children: bool,
        /// The tab is below another tab.
        has_parent: bool,
        /// The tab shares the screen with other tabs.
        in_split: bool,
        /// A tab with the same parent is above this one in the tree.
        can_go_up: bool,
        /// A tab with the same parent is below this one in the tree.
        can_go_down: bool,
        /// What the tab can do about its sleep.
        sleep: Sleep,
        /// A tab below this one can sleep now.
        branch_can_sleep: bool,
    },
    /// The tree, beside the tabs: new tabs.
    Tree,
    /// The name of the workspace, at the top of the tree.
    Workspaces,
}

/// What the menu of the workspaces shows.
#[derive(Debug, Clone, Default)]
pub struct Workspaces {
    /// The workspace of the window.
    pub current: Option<String>,
    /// All workspaces.
    pub names: Vec<String>,
    /// The Claude account of the workspace of the window.
    pub account: Option<String>,
    /// The Claude accounts of the configuration file.
    pub accounts: Vec<String>,
}

/// The sleep of a tab: its program ends to free the memory, and its
/// Claude conversation starts again when the user opens it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sleep {
    /// The tab has no Claude session that lkterm knows.
    Never,
    /// Its Claude waits for the user: the tab can sleep.
    Can,
    /// Its Claude works: the tab cannot sleep now.
    Busy,
    /// The tab sleeps.
    Asleep,
}

/// One line of the menu.
#[derive(Debug, Clone)]
enum Line {
    Item {
        label: String,
        shortcut: String,
        /// `None`: the item is shown, but it cannot be used now.
        message: Option<Message>,
    },
    Separator,
}

fn item(label: impl Into<String>, shortcut: &str, message: Option<Message>) -> Line {
    Line::Item {
        label: label.into(),
        shortcut: shortcut.to_string(),
        message,
    }
}

fn lines(menu: &Menu, profiles: &[Profile]) -> Vec<Line> {
    if menu.page == Page::Profiles {
        return choose_profile(menu.target, profiles);
    }

    match menu.target {
        Target::Terminal {
            can_copy,
            has_children,
            in_split,
        } => {
            let mut lines = vec![
                item("Copiar", "Ctrl+Shift+C", can_copy.then_some(Message::Copy)),
                item("Colar", "Ctrl+Shift+V", Some(Message::Paste)),
                item(
                    "Buscar",
                    "Ctrl+Shift+F",
                    Some(Message::Search(search::Message::Open)),
                ),
                Line::Separator,
            ];
            lines.extend(split_new(None));
            if in_split {
                lines.push(item("Tirar da divisão", "", Some(Message::Unsplit(None))));
            }
            lines.push(Line::Separator);
            lines.push(item(
                "Renomear aba",
                "Ctrl+Shift+R",
                Some(Message::Rename(None)),
            ));
            lines.push(item(
                close_label(has_children),
                "Ctrl+Shift+W",
                Some(Message::CloseActive),
            ));
            lines
        }
        Target::Tab {
            id,
            active,
            has_children,
            has_parent,
            in_split,
            can_go_up,
            can_go_down,
            sleep,
            branch_can_sleep,
        } => {
            let shift = |step| Message::Shift {
                tab: Some(id),
                step,
            };
            // A shortcut is for the tab on screen, and for no other.
            let shortcut = |keys: &'static str| if active { keys } else { "" };
            // The child goes below the tab of the menu, with the profile of
            // that tab.
            let child = Message::NewChild {
                parent: id,
                profile: None,
            };
            let to_top_level = Message::MoveTo {
                tab: id,
                parent: None,
            };

            let mut lines = vec![
                new_tab(),
                item("Nova filha", shortcut("Ctrl+Shift+N"), Some(child)),
            ];
            lines.extend(to_profiles(profiles));
            lines.push(Line::Separator);
            if active {
                lines.extend(split_new(Some(id)));
            } else {
                lines.extend(show_with(id));
            }
            if in_split {
                lines.push(item(
                    "Tirar da divisão",
                    "",
                    Some(Message::Unsplit(Some(id))),
                ));
            }
            let rest = sleep_items(id, sleep, branch_can_sleep);
            if !rest.is_empty() {
                lines.push(Line::Separator);
                lines.extend(rest);
            }
            lines.push(Line::Separator);
            lines.push(item(
                "Renomear aba",
                shortcut("Ctrl+Shift+R"),
                Some(Message::Rename(Some(id))),
            ));
            lines.push(item(
                "Mover para outra aba…",
                shortcut("Ctrl+Shift+M"),
                Some(Message::Move(Some(id))),
            ));
            lines.push(item(
                "Tornar aba principal",
                "",
                has_parent.then_some(to_top_level),
            ));
            lines.push(item(
                "Mover para cima",
                shortcut("Ctrl+Shift+PgUp"),
                can_go_up.then_some(shift(-1)),
            ));
            lines.push(item(
                "Mover para baixo",
                shortcut("Ctrl+Shift+PgDn"),
                can_go_down.then_some(shift(1)),
            ));
            lines.push(Line::Separator);
            lines.push(item(
                close_label(has_children),
                shortcut("Ctrl+Shift+W"),
                Some(Message::Close(id)),
            ));
            lines
        }
        Target::Tree => {
            let mut lines = vec![new_tab()];
            lines.extend(to_profiles(profiles));
            lines
        }
        // The menu of the workspaces has its own lines.
        Target::Workspaces => Vec::new(),
    }
}

/// The menu of the workspaces: open one, make one, and on its second page
/// the Claude account of the workspace of the window.
fn workspace_lines(page: Page, workspaces: &Workspaces) -> Vec<Line> {
    let message = |message| Some(Message::Workspace(message));
    let current = workspaces.current.as_deref();

    if page == Page::Accounts {
        let mut lines = vec![
            item("‹ Voltar", "", Some(Message::MenuPage(Page::Main))),
            Line::Separator,
        ];
        let choices = std::iter::once(None).chain(workspaces.accounts.iter().cloned().map(Some));
        for account in choices {
            let label = account.clone().unwrap_or_else(|| "Nenhuma".to_string());
            let mark = if account == workspaces.account {
                "atual"
            } else {
                ""
            };
            lines.push(item(
                label,
                mark,
                message(workspace::Message::Account(account)),
            ));
        }
        return lines;
    }

    let mut lines: Vec<Line> = workspaces
        .names
        .iter()
        .map(|name| {
            if current == Some(name.as_str()) {
                item(name.as_str(), "atual", None)
            } else {
                item(
                    name.as_str(),
                    "",
                    message(workspace::Message::Open(name.clone())),
                )
            }
        })
        .collect();
    if !lines.is_empty() {
        lines.push(Line::Separator);
    }
    let new = if current.is_some() {
        "Novo workspace…"
    } else {
        "Salvar abas como workspace…"
    };
    lines.push(item(new, "", message(workspace::Message::New)));
    if current.is_some() && !workspaces.accounts.is_empty() {
        let account = workspaces.account.as_deref().unwrap_or("nenhuma");
        lines.push(item(
            "Conta do Claude…",
            account,
            Some(Message::MenuPage(Page::Accounts)),
        ));
    }

    lines
}

/// The items for the sleep of tab `id`. A tab without Claude, and without
/// a tab below it that can sleep, has none.
fn sleep_items(id: NodeId, sleep: Sleep, branch_can_sleep: bool) -> Vec<Line> {
    let nap = |branch| Message::Sleep { tab: id, branch };
    let mut lines = match sleep {
        Sleep::Never => Vec::new(),
        Sleep::Can => vec![item("Dormir", "", Some(nap(false)))],
        Sleep::Busy => vec![item("Dormir", "", None)],
        Sleep::Asleep => vec![item("Acordar", "", Some(Message::Wake(id)))],
    };
    if branch_can_sleep {
        let label = if sleep == Sleep::Can {
            "Dormir com as filhas"
        } else {
            "Dormir as filhas"
        };
        lines.push(item(label, "", Some(nap(true))));
    }

    lines
}

/// A new tab at the top level, with the default profile.
fn new_tab() -> Line {
    let message = Message::New {
        profile: None,
        child: false,
    };

    item("Nova aba", "Ctrl+Shift+T", Some(message))
}

/// The item that shows the page with the profiles. With one profile there
/// is nothing to choose, and no item.
fn to_profiles(profiles: &[Profile]) -> Option<Line> {
    (profiles.len() > 1).then(|| {
        item(
            "Escolher terminal…",
            "",
            Some(Message::MenuPage(Page::Profiles)),
        )
    })
}

/// The page with the profiles: a new tab with each one. The menu of a tab
/// also has a new child of that tab with each one.
fn choose_profile(target: Target, profiles: &[Profile]) -> Vec<Line> {
    let mut lines = vec![
        item("‹ Voltar", "", Some(Message::MenuPage(Page::Main))),
        Line::Separator,
    ];
    lines.extend(new_tabs(profiles));

    if let Target::Tab { id, .. } = target {
        lines.push(Line::Separator);
        lines.extend(profiles.iter().enumerate().map(|(profile, each)| {
            let message = Message::NewChild {
                parent: id,
                profile: Some(profile),
            };

            item(format!("Nova filha {}", each.name), "", Some(message))
        }));
    }

    lines
}

/// A new child of a tab, on screen together with it. `None`: the tab on
/// screen, which has the shortcuts.
fn split_new(tab: Option<NodeId>) -> [Line; 2] {
    let split = |side| Some(Message::Split { tab, side });

    [
        item("Dividir à direita", "Ctrl+Shift+E", split(Side::Right)),
        item("Dividir abaixo", "Ctrl+Shift+O", split(Side::Below)),
    ]
}

/// A tab that exists, on screen together with the tab on screen.
fn show_with(tab: NodeId) -> [Line; 2] {
    let show = |side| Some(Message::ShowWith { tab, side });

    [
        item("Mostrar à direita da aba atual", "", show(Side::Right)),
        item("Mostrar abaixo da aba atual", "", show(Side::Below)),
    ]
}

/// One item for each profile: a new tab at the top level.
fn new_tabs(profiles: &[Profile]) -> Vec<Line> {
    profiles
        .iter()
        .enumerate()
        .map(|(index, profile)| {
            let shortcut = if index < PROFILE_SHORTCUTS {
                format!("Ctrl+Shift+{}", index + 1)
            } else {
                String::new()
            };
            let message = Message::New {
                profile: Some(index),
                child: false,
            };
            item(
                format!("Nova aba {}", profile.name),
                &shortcut,
                Some(message),
            )
        })
        .collect()
}

fn close_label(has_children: bool) -> &'static str {
    if has_children {
        "Fechar aba e filhas"
    } else {
        "Fechar aba"
    }
}

fn height(lines: &[Line]) -> f32 {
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
fn place(cursor: Point, menu: Size, window: Size) -> Point {
    let fit = |cursor: f32, menu: f32, window: f32| cursor.min(window - menu - MARGIN).max(MARGIN);

    Point::new(
        fit(cursor.x, menu.width, window.width),
        fit(cursor.y, menu.height, window.height),
    )
}

/// The menu as a layer over the whole window.
pub fn view<'a>(menu: &Menu, profiles: &[Profile], workspaces: Workspaces) -> Element<'a, Message> {
    let position = menu.position;
    let lines = match menu.target {
        Target::Workspaces => workspace_lines(menu.page, &workspaces),
        _ => lines(menu, profiles),
    };

    // The menu must stay inside the window. The size of the window is known
    // only when the layout is made.
    responsive(move |window| layer(position, lines.clone(), window)).into()
}

/// The menu at its place, and the area around it that closes it.
fn layer<'a>(position: Point, lines: Vec<Line>, window: Size) -> Element<'a, Message> {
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

fn line<'a>(line: Line) -> Element<'a, Message> {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn profiles(names: &[&str]) -> Vec<Profile> {
        names.iter().map(|name| Profile::wsl(name)).collect()
    }

    fn menu(target: Target) -> Menu {
        Menu {
            position: Point::new(100.0, 100.0),
            target,
            page: Page::Main,
        }
    }

    /// The page of the same menu with one item for each profile.
    fn profile_page(target: Target) -> Menu {
        Menu {
            page: Page::Profiles,
            ..menu(target)
        }
    }

    /// The items as text: the label, and "-" when the item cannot be used.
    fn labels(lines: &[Line]) -> Vec<String> {
        lines
            .iter()
            .filter_map(|line| match line {
                Line::Item { label, message, .. } => {
                    let state = if message.is_some() { "" } else { " -" };
                    Some(format!("{label}{state}"))
                }
                Line::Separator => None,
            })
            .collect()
    }

    #[test]
    fn the_terminal_menu_has_the_clipboard_and_close() {
        let both = profiles(&["PowerShell", "Ubuntu"]);
        let with_selection = Target::Terminal {
            can_copy: true,
            has_children: false,
            in_split: false,
        };
        let without = Target::Terminal {
            can_copy: false,
            has_children: true,
            in_split: true,
        };

        assert_eq!(
            labels(&lines(&menu(with_selection), &both)),
            [
                "Copiar",
                "Colar",
                "Buscar",
                "Dividir à direita",
                "Dividir abaixo",
                "Renomear aba",
                "Fechar aba"
            ]
        );
        // Copy needs a selection. Close names the children it takes along.
        // A tab in a split can leave it.
        assert_eq!(
            labels(&lines(&menu(without), &both)),
            [
                "Copiar -",
                "Colar",
                "Buscar",
                "Dividir à direita",
                "Dividir abaixo",
                "Tirar da divisão",
                "Renomear aba",
                "Fechar aba e filhas"
            ]
        );
    }

    /// The menu of tab 7, which is not on screen. It is the last of the
    /// tabs with its parent.
    fn other_tab(has_parent: bool, in_split: bool) -> Target {
        Target::Tab {
            id: 7,
            active: false,
            has_children: false,
            has_parent,
            in_split,
            can_go_up: true,
            can_go_down: false,
            sleep: Sleep::Never,
            branch_can_sleep: false,
        }
    }

    #[test]
    fn the_menu_of_a_tab_sets_its_place_and_its_title() {
        let one = profiles(&["sh"]);
        let lines = lines(&menu(other_tab(true, true)), &one);

        assert_eq!(
            labels(&lines),
            [
                "Nova aba",
                "Nova filha",
                "Mostrar à direita da aba atual",
                "Mostrar abaixo da aba atual",
                "Tirar da divisão",
                "Renomear aba",
                "Mover para outra aba…",
                "Tornar aba principal",
                "Mover para cima",
                "Mover para baixo -",
                "Fechar aba",
            ]
        );
        let message = |label: &str| {
            lines.iter().find_map(|line| match line {
                Line::Item {
                    label: found,
                    message,
                    ..
                } if found == label => message.clone(),
                _ => None,
            })
        };
        assert!(matches!(
            message("Mostrar abaixo da aba atual"),
            Some(Message::ShowWith {
                tab: 7,
                side: Side::Below
            })
        ));
        assert!(matches!(
            message("Tirar da divisão"),
            Some(Message::Unsplit(Some(7)))
        ));
        assert!(matches!(
            message("Renomear aba"),
            Some(Message::Rename(Some(7)))
        ));
        assert!(matches!(
            message("Mover para outra aba…"),
            Some(Message::Move(Some(7)))
        ));
        assert!(matches!(
            message("Tornar aba principal"),
            Some(Message::MoveTo {
                tab: 7,
                parent: None
            })
        ));
    }

    #[test]
    fn a_tab_at_the_top_level_cannot_go_there_again() {
        let lines = lines(&menu(other_tab(false, false)), &profiles(&["sh"]));

        assert_eq!(
            labels(&lines),
            [
                "Nova aba",
                "Nova filha",
                "Mostrar à direita da aba atual",
                "Mostrar abaixo da aba atual",
                "Renomear aba",
                "Mover para outra aba…",
                "Tornar aba principal -",
                "Mover para cima",
                "Mover para baixo -",
                "Fechar aba",
            ]
        );
    }

    #[test]
    fn the_tab_on_screen_splits_with_a_new_child_and_shows_its_shortcuts() {
        let target = Target::Tab {
            id: 3,
            active: true,
            has_children: false,
            has_parent: false,
            in_split: false,
            can_go_up: false,
            can_go_down: false,
            sleep: Sleep::Never,
            branch_can_sleep: false,
        };
        let lines = lines(&menu(target), &profiles(&["sh"]));
        let shortcuts: Vec<(&str, &str)> = lines
            .iter()
            .filter_map(|line| match line {
                Line::Item {
                    label, shortcut, ..
                } if !shortcut.is_empty() => Some((label.as_str(), shortcut.as_str())),
                _ => None,
            })
            .collect();

        assert_eq!(
            shortcuts,
            [
                ("Nova aba", "Ctrl+Shift+T"),
                ("Nova filha", "Ctrl+Shift+N"),
                ("Dividir à direita", "Ctrl+Shift+E"),
                ("Dividir abaixo", "Ctrl+Shift+O"),
                ("Renomear aba", "Ctrl+Shift+R"),
                ("Mover para outra aba…", "Ctrl+Shift+M"),
                ("Mover para cima", "Ctrl+Shift+PgUp"),
                ("Mover para baixo", "Ctrl+Shift+PgDn"),
                ("Fechar aba", "Ctrl+Shift+W"),
            ]
        );
        assert!(lines.iter().any(|line| matches!(
            line,
            Line::Item {
                message: Some(Message::Split {
                    tab: Some(3),
                    side: Side::Right
                }),
                ..
            }
        )));
    }

    #[test]
    fn the_menu_of_a_tab_opens_tabs_and_children_and_closes_that_tab() {
        let both = profiles(&["PowerShell", "Ubuntu"]);
        let lines = lines(&menu(other_tab(false, false)), &both);

        assert_eq!(
            labels(&lines)[..3],
            ["Nova aba", "Nova filha", "Escolher terminal…"]
        );
        // The tab gets the default profile, which the menu does not know.
        assert!(matches!(
            &lines[0],
            Line::Item {
                message: Some(Message::New {
                    profile: None,
                    child: false
                }),
                ..
            }
        ));
        // The child goes below the tab of the menu, not below the tab on
        // screen. It gets the profile of its parent, and the shortcut is
        // not for it.
        assert!(matches!(
            &lines[1],
            Line::Item {
                shortcut,
                message: Some(Message::NewChild {
                    parent: 7,
                    profile: None
                }),
                ..
            } if shortcut.is_empty()
        ));
        assert!(matches!(
            &lines[2],
            Line::Item {
                message: Some(Message::MenuPage(Page::Profiles)),
                ..
            }
        ));
        assert!(matches!(
            lines.last(),
            Some(Line::Item {
                shortcut,
                message: Some(Message::Close(7)),
                ..
            }) if shortcut.is_empty()
        ));
    }

    #[test]
    fn the_page_of_profiles_has_a_tab_and_a_child_for_each_one() {
        let both = profiles(&["PowerShell", "Ubuntu"]);
        let lines = lines(&profile_page(other_tab(false, false)), &both);

        assert_eq!(
            labels(&lines),
            [
                "‹ Voltar",
                "Nova aba PowerShell",
                "Nova aba Ubuntu",
                "Nova filha PowerShell",
                "Nova filha Ubuntu",
            ]
        );
        assert!(matches!(
            &lines[0],
            Line::Item {
                message: Some(Message::MenuPage(Page::Main)),
                ..
            }
        ));
        assert!(matches!(
            &lines[3],
            Line::Item {
                shortcut,
                message: Some(Message::New {
                    profile: Some(1),
                    child: false
                }),
                ..
            } if shortcut == "Ctrl+Shift+2"
        ));
        assert!(matches!(
            lines.last(),
            Some(Line::Item {
                message: Some(Message::NewChild {
                    parent: 7,
                    profile: Some(1)
                }),
                ..
            })
        ));
    }

    /// Tab 7, with this sleep.
    fn sleepy_tab(sleep: Sleep, branch_can_sleep: bool) -> Target {
        let mut target = other_tab(false, false);
        if let Target::Tab {
            sleep: own,
            branch_can_sleep: branch,
            ..
        } = &mut target
        {
            *own = sleep;
            *branch = branch_can_sleep;
        }

        target
    }

    /// The items of tab 7 between the place on screen and the title.
    fn sleep_labels(sleep: Sleep, branch_can_sleep: bool) -> Vec<String> {
        let target = sleepy_tab(sleep, branch_can_sleep);
        let all = labels(&lines(&menu(target), &profiles(&["sh"])));
        let start = all
            .iter()
            .position(|label| label.starts_with("Mostrar abaixo"));
        let end = all.iter().position(|label| label == "Renomear aba");

        all[start.unwrap() + 1..end.unwrap()].to_vec()
    }

    #[test]
    fn a_tab_with_claude_can_sleep_and_wake_up_from_its_menu() {
        assert!(sleep_labels(Sleep::Never, false).is_empty());
        assert_eq!(sleep_labels(Sleep::Can, false), ["Dormir"]);
        // Claude works: the tab cannot sleep now.
        assert_eq!(sleep_labels(Sleep::Busy, false), ["Dormir -"]);
        assert_eq!(sleep_labels(Sleep::Asleep, false), ["Acordar"]);
        assert_eq!(
            sleep_labels(Sleep::Can, true),
            ["Dormir", "Dormir com as filhas"]
        );
        assert_eq!(sleep_labels(Sleep::Never, true), ["Dormir as filhas"]);

        let target = sleepy_tab(Sleep::Asleep, true);
        let lines = lines(&menu(target), &profiles(&["sh"]));
        let message = |wanted: &str| {
            lines.iter().find_map(|line| match line {
                Line::Item { label, message, .. } if label == wanted => message.clone(),
                _ => None,
            })
        };
        assert!(matches!(message("Acordar"), Some(Message::Wake(7))));
        assert!(matches!(
            message("Dormir as filhas"),
            Some(Message::Sleep {
                tab: 7,
                branch: true
            })
        ));
    }

    fn workspaces(current: Option<&str>, accounts: &[&str]) -> Workspaces {
        Workspaces {
            current: current.map(str::to_string),
            names: vec!["estudos".to_string(), "pessoal".to_string()],
            account: None,
            accounts: accounts.iter().map(|name| name.to_string()).collect(),
        }
    }

    #[test]
    fn the_workspace_menu_opens_and_makes_workspaces() {
        // A window without a workspace saves its tabs as one.
        let lines = workspace_lines(Page::Main, &workspaces(None, &["casa"]));
        assert_eq!(
            labels(&lines),
            ["estudos", "pessoal", "Salvar abas como workspace…"]
        );

        // The workspace of the window is marked, and it has an account.
        let lines = workspace_lines(Page::Main, &workspaces(Some("pessoal"), &["casa"]));
        assert_eq!(
            labels(&lines),
            [
                "estudos",
                "pessoal -",
                "Novo workspace…",
                "Conta do Claude…"
            ]
        );
        assert!(matches!(
            &lines[0],
            Line::Item {
                message: Some(Message::Workspace(workspace::Message::Open(name))),
                ..
            } if name == "estudos"
        ));

        // Without accounts in the configuration there is nothing to choose.
        let lines = workspace_lines(Page::Main, &workspaces(Some("pessoal"), &[]));
        assert!(!labels(&lines).contains(&"Conta do Claude…".to_string()));
    }

    #[test]
    fn the_account_page_lists_the_accounts_and_none() {
        let mut list = workspaces(Some("pessoal"), &["estudos", "casa"]);
        list.account = Some("casa".to_string());
        let lines = workspace_lines(Page::Accounts, &list);

        assert_eq!(labels(&lines), ["‹ Voltar", "Nenhuma", "estudos", "casa"]);
        assert!(matches!(
            lines.last(),
            Some(Line::Item { shortcut, message: Some(Message::Workspace(workspace::Message::Account(Some(name)))), .. })
                if shortcut == "atual" && name == "casa"
        ));
    }

    #[test]
    fn the_close_shortcut_shows_only_for_the_tab_on_screen() {
        let target = Target::Tab {
            id: 3,
            active: true,
            has_children: true,
            has_parent: false,
            in_split: false,
            can_go_up: false,
            can_go_down: false,
            sleep: Sleep::Never,
            branch_can_sleep: false,
        };
        let lines = lines(&menu(target), &profiles(&["sh"]));

        assert!(matches!(
            lines.last(),
            Some(Line::Item { label, shortcut, .. })
                if label == "Fechar aba e filhas" && shortcut == "Ctrl+Shift+W"
        ));
    }

    #[test]
    fn the_menu_of_the_tree_only_opens_tabs() {
        let both = profiles(&["PowerShell", "Ubuntu"]);

        assert_eq!(
            labels(&lines(&menu(Target::Tree), &both)),
            ["Nova aba", "Escolher terminal…"]
        );
        assert_eq!(
            labels(&lines(&profile_page(Target::Tree), &both)),
            ["‹ Voltar", "Nova aba PowerShell", "Nova aba Ubuntu"]
        );
        // With one profile there is nothing to choose.
        assert_eq!(
            labels(&lines(&menu(Target::Tree), &profiles(&["sh"]))),
            ["Nova aba"]
        );
    }

    #[test]
    fn the_menu_opens_at_the_cursor_when_it_fits() {
        let window = Size::new(1280.0, 720.0);
        let menu = Size::new(300.0, 200.0);

        assert_eq!(
            place(Point::new(400.0, 300.0), menu, window),
            Point::new(400.0, 300.0)
        );
    }

    #[test]
    fn the_menu_stays_inside_the_window() {
        let window = Size::new(1280.0, 720.0);
        let menu = Size::new(300.0, 200.0);

        // Near the right and bottom borders.
        assert_eq!(
            place(Point::new(1270.0, 710.0), menu, window),
            Point::new(976.0, 516.0)
        );
        // A window smaller than the menu: the top left corner wins.
        assert_eq!(
            place(Point::new(50.0, 50.0), menu, Size::new(200.0, 100.0)),
            Point::new(MARGIN, MARGIN)
        );
    }
}
