use super::items::*;
use super::panel::*;
use super::workspaces::*;
use super::*;
use iced::Size;

use crate::app::workspace;
use crate::data::tabs::split::Side;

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
