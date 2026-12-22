//! The items of the menu of the workspaces.

use super::items::{Line, item};
use super::{Page, Workspaces};
use crate::app::{Message, workspace};

/// The menu of the workspaces: open one, make one, and on its second page
/// the Claude account of the workspace of the window.
pub(super) fn workspace_lines(page: Page, workspaces: &Workspaces) -> Vec<Line> {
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
