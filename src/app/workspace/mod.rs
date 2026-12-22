//! The workspace of the window: a name, a file, and the tabs it keeps.
//!
//! The window saves its tabs after each change. A window that opens the
//! workspace again opens the same tabs: each shell in its directory, and
//! each Claude asleep in its conversation.

mod saved;

use std::collections::BTreeMap;

use iced::widget::operation;
use iced::{Point, Task};
use lkterm_ipc::{Request, Response};

use crate::app::{App, Message as AppMessage};
use crate::data::tabs::workspace::{self, Saved};
use crate::view::menu::{self, Menu, Target};
use crate::view::sidebar;

/// Where the menu of the workspaces opens: below the name in the tree.
const MENU_PLACE: Point = Point::new(8.0, 30.0);

pub struct Workspace {
    pub name: String,
    /// The Claude account of new tabs: a name of the configuration file.
    pub account: Option<String>,
    /// What the file has now. A change of the tabs writes it again.
    saved: Saved,
}

/// The name that the user types for a new workspace.
pub struct Naming {
    pub text: String,
    /// Why the name was not accepted.
    pub error: Option<&'static str>,
}

#[derive(Debug, Clone)]
pub enum Message {
    /// Show the menu of the workspaces.
    Menu,
    /// Show the field for the name of a new workspace.
    New,
    /// The text in that field.
    Input(String),
    /// The user pressed Enter in that field.
    Submit,
    /// Open this workspace.
    Open(String),
    /// The Claude account of the new tabs. `None`: none.
    Account(Option<String>),
}

impl App {
    pub(super) fn on_workspace(&mut self, message: Message) -> Task<AppMessage> {
        match message {
            Message::Menu => {
                self.refresh_workspaces();
                self.menu = Some(Menu {
                    position: MENU_PLACE,
                    target: Target::Workspaces,
                    page: menu::Page::Main,
                });
                Task::none()
            }
            Message::New => {
                self.naming = Some(Naming {
                    text: String::new(),
                    error: None,
                });
                operation::focus(sidebar::workspace_field())
            }
            Message::Input(text) => {
                if let Some(naming) = &mut self.naming {
                    naming.text = text;
                    naming.error = None;
                }
                Task::none()
            }
            Message::Submit => self.create_workspace(),
            Message::Open(name) => self.open_workspace(&name),
            Message::Account(account) => {
                if let Some(workspace) = &mut self.workspace {
                    workspace.account = account;
                }
                Task::none()
            }
        }
    }

    /// The variables of the account of the workspace, for each new tab.
    pub(super) fn workspace_env(&self) -> BTreeMap<String, String> {
        self.workspace
            .as_ref()
            .and_then(|workspace| workspace.account.as_ref())
            .and_then(|account| self.accounts.get(account))
            .cloned()
            .unwrap_or_default()
    }

    /// Reads the names of the workspaces again.
    pub(super) fn refresh_workspaces(&mut self) {
        if let Some(store) = &self.store {
            self.workspace_names = store.names();
        }
    }

    /// Makes this window the window of the workspace `name`.
    pub(super) fn enter_workspace(&mut self, name: String, saved: Saved) {
        if let Some(store) = &self.store {
            let _ = store.claim(&name, std::process::id());
        }
        self.prefs.last_workspace = Some(name.clone());
        self.prefs.save();
        self.workspace = Some(Workspace {
            name,
            account: saved.account.clone(),
            saved,
        });
    }

    /// The user named a new workspace. A window without a workspace
    /// becomes that workspace, with its tabs. A window with one opens the
    /// new workspace in a new window.
    pub(in crate::app) fn create_workspace(&mut self) -> Task<AppMessage> {
        let Some(naming) = &mut self.naming else {
            return Task::none();
        };
        let Some(store) = &self.store else {
            naming.error = Some("Este sistema não tem uma pasta para os workspaces.");
            return Task::none();
        };
        let Some(name) = workspace::valid_name(&naming.text).map(str::to_string) else {
            naming.error = Some("Use letras, números, espaços, - e _, até 40.");
            return Task::none();
        };
        if store.existing(&name).is_some() {
            naming.error = Some("Já existe um workspace com esse nome.");
            return Task::none();
        }
        let store = store.clone();
        self.naming = None;

        if self.workspace.is_none() {
            self.enter_workspace(name, Saved::default());
        } else {
            let _ = store.save(&name, &Saved::default());
            open_window(&name);
        }
        self.refresh_workspaces();

        self.focus_active()
    }

    /// Opens a workspace: in this window when it has no workspace and no
    /// tabs, in its own window when one has it open, or in a new window.
    pub(in crate::app) fn open_workspace(&mut self, name: &str) -> Task<AppMessage> {
        if self
            .workspace
            .as_ref()
            .is_some_and(|workspace| workspace.name == name)
        {
            return Task::none();
        }
        let Some(store) = self.store.clone() else {
            return Task::none();
        };
        if let Some(pid) = self.open_elsewhere(name) {
            let _ = lkterm_ipc::request(&lkterm_ipc::socket_name(pid), &Request::Raise);
            return Task::none();
        }
        if self.workspace.is_some() || !self.tabs.is_empty() {
            open_window(name);
            return Task::none();
        }

        let saved = store.load(name);
        self.enter_workspace(name.to_string(), saved.clone());
        let active = self.restore(&saved);
        match active.or_else(|| self.tree.flatten().first().map(|&(id, _)| id)) {
            Some(id) => self.select(id),
            None => Task::none(),
        }
    }

    /// The process of another window that has the workspace open. A lock
    /// file of a window that is gone, or that has another workspace now,
    /// names none.
    pub(super) fn open_elsewhere(&self, name: &str) -> Option<u32> {
        let pid = self.store.as_ref()?.owner(name)?;
        // The window must not ask itself: it would wait for its own answer.
        if pid == std::process::id() {
            return None;
        }
        let socket = lkterm_ipc::socket_name(pid);

        match lkterm_ipc::request(&socket, &Request::Workspace) {
            Ok(Response::Text { text }) if text == name => Some(pid),
            _ => None,
        }
    }

    /// Deletes a workspace. The tabs of this window stay: they are no
    /// longer kept. A workspace that another window has open stays, since
    /// that window would write it again.
    pub(super) fn delete_workspace(&mut self, name: &str) {
        if self.open_elsewhere(name).is_some() {
            return;
        }
        if let Some(store) = &self.store {
            let _ = store.delete(name);
        }
        if self
            .workspace
            .as_ref()
            .is_some_and(|workspace| workspace.name == name)
        {
            self.workspace = None;
        }
        if self.prefs.last_workspace.as_deref() == Some(name) {
            self.prefs.last_workspace = None;
            self.prefs.save();
        }
        self.refresh_workspaces();
    }
}

/// Starts a new lkterm window with this workspace.
fn open_window(name: &str) {
    if let Ok(program) = std::env::current_exe() {
        let _ = std::process::Command::new(program)
            .args(["--workspace", name])
            .spawn();
    }
}
