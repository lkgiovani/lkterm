//! The workspace of the window: a name, a file, and the tabs it keeps.
//!
//! The window saves its tabs after each change. A window that opens the
//! workspace again opens the same tabs: each shell in its directory, and
//! each Claude asleep in its conversation.

use std::collections::{BTreeMap, HashMap};

use iced::widget::operation;
use iced::{Point, Task};
use lkterm_ipc::{NodeState, Request, Response};

use super::tab::Tab;
use super::{App, Message as AppMessage};
use crate::data::agent::Session;
use crate::data::profile;
use crate::data::tree::NodeId;
use crate::data::workspace::{self, Saved, SavedClaude, SavedTab};
use crate::view::menu::{self, Menu, Target};
use crate::view::sidebar;

/// Where the menu of the workspaces opens: below the name in the tree.
const MENU_PLACE: Point = Point::new(8.0, 30.0);

/// The number of closed tabs that the window can open again.
const CLOSED_LIMIT: usize = 20;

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

    /// The tabs of the window, as a workspace keeps them.
    pub(super) fn snapshot(&self) -> Saved {
        let tabs = self
            .tree
            .flatten()
            .into_iter()
            .filter_map(|(id, _)| self.saved_tab(id))
            .collect();

        Saved {
            account: self
                .workspace
                .as_ref()
                .and_then(|workspace| workspace.account.clone()),
            tabs,
            splits: self.splits.layouts(),
            active: self.active,
        }
    }

    /// What is needed to open tab `id` again.
    fn saved_tab(&self, id: NodeId) -> Option<SavedTab> {
        let tab = self.tabs.get(&id)?;
        let session = tab.asleep.as_ref().or_else(|| tab.agents.latest());

        Some(SavedTab {
            id,
            parent: self.tree.parent(id),
            title: tab.fixed_title.clone(),
            profile: self.profiles[tab.profile].name.clone(),
            cwd: tab.term.cwd().or_else(|| tab.launch.dir.clone()),
            claude: session.map(|session| SavedClaude {
                session: session.id.clone(),
                cwd: session.cwd.clone(),
                env: session.env.clone(),
                alone: !tab.launch.shell,
            }),
        })
    }

    /// Keeps a tab and the tabs below it, to open them again.
    pub(super) fn remember(&mut self, id: NodeId) {
        let branch: Vec<SavedTab> = self
            .tree
            .flatten()
            .into_iter()
            .filter(|&(tab, _)| self.tree.is_inside(tab, id))
            .filter_map(|(tab, _)| self.saved_tab(tab))
            .collect();
        if branch.is_empty() {
            return;
        }
        self.closed.push(branch);
        if self.closed.len() > CLOSED_LIMIT {
            self.closed.remove(0);
        }
    }

    /// Opens the tab that closed last, with the tabs that were below it.
    /// It goes below the same parent, or to the top level when that one is
    /// gone. A Claude starts its conversation again.
    pub(super) fn reopen(&mut self) -> Task<AppMessage> {
        let Some(branch) = self.closed.pop() else {
            return Task::none();
        };
        let parent = branch[0].parent.filter(|&id| self.tree.contains(id));
        let ids = self.open_saved(&branch, parent);
        // The tabs have new numbers. A child that closed before its mother
        // finds her by the new one.
        for closed in self.closed.iter_mut().filter_map(|tabs| tabs.first_mut()) {
            if let Some(&new) = closed.parent.and_then(|old| ids.get(&old)) {
                closed.parent = Some(new);
            }
        }

        match ids.get(&branch[0].id) {
            Some(&id) => self.select(id),
            None => Task::none(),
        }
    }

    /// Writes the workspace when its tabs changed. A failed write is tried
    /// again at the next change.
    pub(super) fn autosave(&mut self) {
        let Some(workspace) = &self.workspace else {
            return;
        };
        let snapshot = self.snapshot();
        if snapshot == workspace.saved {
            return;
        }
        if let Some(store) = &self.store
            && store.save(&workspace.name, &snapshot).is_err()
        {
            return;
        }
        if let Some(workspace) = &mut self.workspace {
            workspace.saved = snapshot;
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

    /// Opens the tabs of a workspace, below the tabs that are there.
    /// Returns the tab that was on screen.
    pub(super) fn restore(&mut self, saved: &Saved) -> Option<NodeId> {
        let ids = self.open_saved(&saved.tabs, None);

        for layout in &saved.splits {
            if let Some(layout) = layout.map(&|old| ids.get(&old).copied()) {
                self.splits.add(&layout);
            }
        }

        saved.active.and_then(|old| ids.get(&old).copied())
    }

    /// Opens saved tabs. Gives the new id of each old one. A tab whose
    /// parent did not open goes below `parent`.
    fn open_saved(&mut self, tabs: &[SavedTab], parent: Option<NodeId>) -> HashMap<NodeId, NodeId> {
        let mut ids = HashMap::new();

        for tab in tabs {
            let parent = tab.parent.and_then(|old| ids.get(&old).copied()).or(parent);
            // A profile that is gone, such as a removed distribution, gives
            // the default one. Its directory is of no use there.
            let (profile, cwd) = match profile::find(&self.profiles, &tab.profile) {
                Some(index) => (index, tab.cwd.as_deref()),
                None => (self.default_profile(), None),
            };
            let opened = match &tab.claude {
                Some(claude) => self.open_asleep(parent, profile, claude, tab.title.clone()),
                None => self.open_shell_at(parent, profile, cwd, tab.title.clone()),
            };
            if let Some(id) = opened {
                ids.insert(tab.id, id);
            }
        }

        ids
    }

    /// Opens the shell of a profile in a directory. A directory that the
    /// system refuses gives the home directory.
    fn open_shell_at(
        &mut self,
        parent: Option<NodeId>,
        profile: usize,
        cwd: Option<&str>,
        title: Option<String>,
    ) -> Option<NodeId> {
        let launch = self.profiles[profile].launch(&[], cwd);
        self.open(parent, profile, launch, title.clone(), false)
            .or_else(|_| {
                let home = self.profiles[profile].launch(&[], None);
                self.open(parent, profile, home, title, false)
            })
            .ok()
    }

    /// Opens a tab that sleeps from the start: it has no program until the
    /// user opens it. Then it starts its Claude conversation again.
    fn open_asleep(
        &mut self,
        parent: Option<NodeId>,
        profile: usize,
        claude: &SavedClaude,
        title: Option<String>,
    ) -> Option<NodeId> {
        let id = self.tree.add(parent)?;
        let session = Session {
            id: claude.session.clone(),
            cwd: claude.cwd.clone(),
            env: claude.env.clone(),
            busy: false,
        };
        let mut launch =
            self.profiles[profile].resume(&session.id, session.cwd.as_deref(), !claude.alone);
        launch.env = self.workspace_env();
        launch.env.extend(session.env.clone());

        let term = self.start_asleep(id, &launch);
        let mut tab = Tab::new(term, profile, launch, title, claude.alone);
        tab.state = NodeState::Sleeping;
        tab.asleep = Some(session);
        self.tabs.insert(id, tab);

        Some(id)
    }

    /// The user named a new workspace. A window without a workspace
    /// becomes that workspace, with its tabs. A window with one opens the
    /// new workspace in a new window.
    fn create_workspace(&mut self) -> Task<AppMessage> {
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
    fn open_workspace(&mut self, name: &str) -> Task<AppMessage> {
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

    /// The saved state of the workspace, for the tests.
    #[cfg(test)]
    pub(super) fn saved(&self) -> Option<&Saved> {
        self.workspace.as_ref().map(|workspace| &workspace.saved)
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
