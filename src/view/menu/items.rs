//! The items of the menu, for each place where the user opens it.

use super::{Menu, Page, Sleep, Target};
use crate::app::{Message, search};
use crate::data::shell::profile::{Profile, SHORTCUTS as PROFILE_SHORTCUTS};
use crate::data::tabs::split::Side;
use crate::data::tabs::tree::NodeId;

/// One line of the menu.
#[derive(Debug, Clone)]
pub(super) enum Line {
    Item {
        label: String,
        shortcut: String,
        /// `None`: the item is shown, but it cannot be used now.
        message: Option<Message>,
    },
    Separator,
}

pub(super) fn item(label: impl Into<String>, shortcut: &str, message: Option<Message>) -> Line {
    Line::Item {
        label: label.into(),
        shortcut: shortcut.to_string(),
        message,
    }
}

pub(super) fn lines(menu: &Menu, profiles: &[Profile]) -> Vec<Line> {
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

/// The items for the sleep of tab `id`. A tab without Claude, and without
/// a tab below it that can sleep, has none.
pub(super) fn sleep_items(id: NodeId, sleep: Sleep, branch_can_sleep: bool) -> Vec<Line> {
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
pub(super) fn new_tab() -> Line {
    let message = Message::New {
        profile: None,
        child: false,
    };

    item("Nova aba", "Ctrl+Shift+T", Some(message))
}

/// The item that shows the page with the profiles. With one profile there
/// is nothing to choose, and no item.
pub(super) fn to_profiles(profiles: &[Profile]) -> Option<Line> {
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
pub(super) fn choose_profile(target: Target, profiles: &[Profile]) -> Vec<Line> {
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
pub(super) fn split_new(tab: Option<NodeId>) -> [Line; 2] {
    let split = |side| Some(Message::Split { tab, side });

    [
        item("Dividir à direita", "Ctrl+Shift+E", split(Side::Right)),
        item("Dividir abaixo", "Ctrl+Shift+O", split(Side::Below)),
    ]
}

/// A tab that exists, on screen together with the tab on screen.
pub(super) fn show_with(tab: NodeId) -> [Line; 2] {
    let show = |side| Some(Message::ShowWith { tab, side });

    [
        item("Mostrar à direita da aba atual", "", show(Side::Right)),
        item("Mostrar abaixo da aba atual", "", show(Side::Below)),
    ]
}

/// One item for each profile: a new tab at the top level.
pub(super) fn new_tabs(profiles: &[Profile]) -> Vec<Line> {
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

pub(super) fn close_label(has_children: bool) -> &'static str {
    if has_children {
        "Fechar aba e filhas"
    } else {
        "Fechar aba"
    }
}
