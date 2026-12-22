//! Writes the tabs of the window down, and opens them again.

use std::collections::HashMap;

use iced::Task;
use lkterm_ipc::NodeState;

use crate::app::tabs::tab::Tab;
use crate::app::{App, Message as AppMessage};
use crate::data::shell::profile;
use crate::data::tabs::agent::Session;
use crate::data::tabs::tree::NodeId;
use crate::data::tabs::workspace::{Saved, SavedClaude, SavedTab};

/// The number of closed tabs that the window can open again.
const CLOSED_LIMIT: usize = 20;

impl App {
    /// The tabs of the window, as a workspace keeps them.
    pub(in crate::app) fn snapshot(&self) -> Saved {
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
    pub(in crate::app) fn saved_tab(&self, id: NodeId) -> Option<SavedTab> {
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
    pub(in crate::app) fn remember(&mut self, id: NodeId) {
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
    pub(in crate::app) fn reopen(&mut self) -> Task<AppMessage> {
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
    pub(in crate::app) fn autosave(&mut self) {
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

    /// Opens the tabs of a workspace, below the tabs that are there.
    /// Returns the tab that was on screen.
    pub(in crate::app) fn restore(&mut self, saved: &Saved) -> Option<NodeId> {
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
    pub(in crate::app) fn open_saved(
        &mut self,
        tabs: &[SavedTab],
        parent: Option<NodeId>,
    ) -> HashMap<NodeId, NodeId> {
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
    pub(in crate::app) fn open_shell_at(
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
    pub(in crate::app) fn open_asleep(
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

    /// The saved state of the workspace, for the tests.
    #[cfg(test)]
    pub(in crate::app) fn saved(&self) -> Option<&Saved> {
        self.workspace.as_ref().map(|workspace| &workspace.saved)
    }
}
