//! The life of the tabs: open, select, close, and what their terminals
//! report.

use std::time::Instant;

use iced::Task;
use iced_term::actions::Action;
use iced_term::settings::{FontSettings, Settings, ThemeSettings};
use iced_term::{AlacrittyEvent, BackendCommand, ClipboardType, MouseButton, Terminal};
use lkterm_ipc::NodeState;

use super::attention::Attention;
use super::tab::Tab;
use super::{App, Message, shortcut};
use crate::data::launch::Launch;
use crate::data::profile;
use crate::data::tree::NodeId;
use crate::theme;

impl App {
    /// Starts a program in a new tab below `parent`.
    pub(super) fn open(
        &mut self,
        parent: Option<NodeId>,
        profile: usize,
        launch: Launch,
        title: Option<String>,
        keep_after_exit: bool,
    ) -> Result<NodeId, String> {
        let id = self
            .tree
            .add(parent)
            .ok_or_else(|| "the parent tab does not exist".to_string())?;
        // The account of the workspace comes first. A variable of the
        // launch, such as the account of `lk claude --account`, wins.
        let mut env = self.workspace_env();
        env.extend(launch.env);
        let launch = Launch { env, ..launch };

        let term = match self.start(id, &launch) {
            Ok(term) => term,
            Err(error) => {
                self.tree.remove(id);
                return Err(error);
            }
        };
        self.tabs
            .insert(id, Tab::new(term, profile, launch, title, keep_after_exit));

        Ok(id)
    }

    /// Starts the program of `launch` in a terminal for the tab `id`.
    pub(super) fn start(&self, id: NodeId, launch: &Launch) -> Result<Terminal, String> {
        let term = Terminal::new(id, terminal_settings(id, launch))
            .map_err(|error| format!("cannot start '{}': {error}", launch.program))?;

        Ok(self.prepare(term))
    }

    /// A terminal for the tab `id` without a program, for a tab that is
    /// asleep from the start.
    pub(super) fn start_asleep(&self, id: NodeId, launch: &Launch) -> Terminal {
        self.prepare(Terminal::detached(id, terminal_settings(id, launch)))
    }

    fn prepare(&self, mut term: Terminal) -> Terminal {
        // The terminal has its own actions for the shortcut keys: it sends
        // control characters to the shell. Turn those actions off.
        term.handle(iced_term::Command::AddBindings(
            shortcut::reserved_bindings(),
        ));
        if let Some(layout) = self.layout {
            term.resize(layout);
        }

        term
    }

    /// Opens the shell of a profile from the window, and shows it. A failure
    /// has no place to be shown yet, so the tree stays as it was.
    ///
    /// `profile` is a position in the profile list. `None`: the profile of
    /// the parent, or the default one for a top-level tab.
    /// The profile of a new tab that names none and has no parent: the one
    /// that the user chose in the settings, or the first one. A profile
    /// that is gone, such as a distribution that was removed, also gives
    /// the first one.
    pub(super) fn default_profile(&self) -> usize {
        self.prefs
            .default_profile
            .as_deref()
            .and_then(|name| profile::find(&self.profiles, name))
            .unwrap_or(0)
    }

    pub(super) fn open_shell(
        &mut self,
        profile: Option<usize>,
        parent: Option<NodeId>,
    ) -> Task<Message> {
        let inherited = parent
            .and_then(|id| self.tabs.get(&id))
            .map(|tab| tab.profile);
        let index = profile
            .or(inherited)
            .unwrap_or_else(|| self.default_profile());
        let Some(profile) = self.profiles.get(index) else {
            // A shortcut for a profile that this machine does not have.
            return Task::none();
        };

        let launch = profile.launch(&[], None);
        match self.open(parent, index, launch, None, false) {
            Ok(id) => self.select(id),
            Err(_) => Task::none(),
        }
    }

    pub(super) fn select(&mut self, id: NodeId) -> Task<Message> {
        if !self.tabs.contains_key(&id) {
            return Task::none();
        }
        // The tabs that share the screen with it are seen too. A sleeping
        // one wakes up. One that fails keeps its note with the button.
        for shown in self.splits.shown_with(id) {
            if self.tabs.get(&shown).is_some_and(|tab| tab.is_asleep()) {
                let _ = self.wake(shown);
            }
            if let Some(tab) = self.tabs.get_mut(&shown) {
                tab.unread = false;
                tab.touched = Instant::now();
            }
        }
        self.active = Some(id);
        self.attention_seen();
        // The search was for the tab that was on screen.
        if self.search.as_ref().is_some_and(|search| search.tab != id) {
            self.end_search();
        }
        // The menu was for the tab that was on screen.
        self.menu = None;
        // The user asked for a tab, so the tab takes the place of the
        // settings page.
        self.settings.close();

        self.focus_active()
    }

    pub(super) fn step(&mut self, step: isize) -> Task<Message> {
        match self.active.and_then(|id| self.tree.neighbor(id, step)) {
            Some(id) => self.select(id),
            None => Task::none(),
        }
    }

    /// Closes a tab and all tabs below it. The window stays open without
    /// tabs: it then shows how to open one.
    ///
    /// The window remembers them: the user can open them again.
    pub(super) fn close(&mut self, id: NodeId) -> Task<Message> {
        self.remember(id);
        self.close_branch(id)
    }

    /// Closes a tab and all tabs below it, and does not remember them. `lk`
    /// closes the tabs of an agent this way.
    pub(super) fn close_branch(&mut self, id: NodeId) -> Task<Message> {
        if !self.tree.contains(id) {
            return Task::none();
        }

        let before = self.active;
        let next = match before {
            Some(active) if self.tree.is_inside(active, id) => self.tree.successor(id),
            other => other,
        };
        for removed in self.tree.remove(id) {
            // Dropping the terminal ends its program.
            self.tabs.remove(&removed);
            self.splits.undock(removed);
            if self
                .rename
                .as_ref()
                .is_some_and(|rename| rename.id == removed)
            {
                self.rename = None;
            }
            if self.search.as_ref().is_some_and(|s| s.tab == removed) {
                self.search = None;
            }
            if self.moving == Some(removed) {
                self.moving = None;
            }
        }
        // The menu can be for a tab that is gone.
        self.menu = None;
        // A tab that was in a split with a closed tab can be alone now.
        self.fit_alone();

        match next.or_else(|| self.tree.flatten().first().map(|&(id, _)| id)) {
            // The same tab stays on screen. Its terminal is a new widget
            // when a split ended, so give it the keys again.
            Some(next) if before == Some(next) => self.focus_active(),
            Some(next) => self.select(next),
            None => {
                self.active = None;
                Task::none()
            }
        }
    }

    pub(super) fn on_terminal(&mut self, id: NodeId, command: BackendCommand) -> Task<Message> {
        let is_shown = self.is_shown(id);
        let Some(tab) = self.tabs.get_mut(&id) else {
            // An event of a tab that was closed.
            return Task::none();
        };

        let mut new_layout = None;
        match &command {
            // A sleeping tab gets no new output: this is the last of the
            // program that ended.
            BackendCommand::ProcessAlacrittyEvent(AlacrittyEvent::Wakeup) if !tab.is_asleep() => {
                tab.last_output = Instant::now();
                tab.touched = tab.last_output;
                tab.unread = !is_shown;
            }
            // A key of the user.
            BackendCommand::Write(_) => {
                tab.touched = Instant::now();
                if tab.attention == Some(Attention::Asking) {
                    tab.attention = None;
                }
            }
            BackendCommand::ProcessAlacrittyEvent(AlacrittyEvent::ChildExit(code)) => {
                tab.exit_code = Some(*code);
            }
            // The program copies a text (OSC 52).
            BackendCommand::ProcessAlacrittyEvent(AlacrittyEvent::ClipboardStore(
                ClipboardType::Clipboard,
                text,
            )) if !text.is_empty() => {
                tab.copied = Some(text.clone());
                return iced::clipboard::write(text.clone());
            }
            // A click ends the selection of the program.
            BackendCommand::MouseReport(MouseButton::LeftButton, _, _, true) => tab.copied = None,
            BackendCommand::Resize(Some(layout), _) => new_layout = Some(*layout),
            _ => {}
        }

        match tab.term.handle(iced_term::Command::ProxyToBackend(command)) {
            // The program of a sleeping tab ended on purpose. The tab stays.
            Action::Shutdown if tab.is_asleep() => {}
            Action::Shutdown => return self.on_exit(id),
            Action::ChangeTitle(title) => tab.retitle(&title),
            Action::ResetTitle => tab.retitle(""),
            Action::OpenFile(text) => self.open_file(id, &text),
            Action::Ignore => {}
        }

        let Some(layout) = new_layout else {
            return Task::none();
        };
        // Only the tab on screen learns its size from the window. Give the
        // same size to the others, or their programs draw for a wrong size.
        // A tab in a split has the size of its pane: that size is for no
        // other tab, and the size of the full area is not for that tab.
        if self.splits.group_of(id).is_none() && self.layout != Some(layout) {
            self.layout = Some(layout);
            self.fit_alone();
        }

        // A view tells its size when it is new, and a new view does not
        // have the keys. A request for the keys at the time of the change
        // is not enough: a split throws away what its new panes keep, once,
        // after it comes on screen.
        if self.active == Some(id) {
            self.focus_active()
        } else {
            Task::none()
        }
    }

    /// The program of a tab ended.
    pub(super) fn on_exit(&mut self, id: NodeId) -> Task<Message> {
        let has_children = self.tree.has_children(id);
        let Some(tab) = self.tabs.get_mut(&id) else {
            return Task::none();
        };
        tab.attention = None;
        // A Claude that ended with an error and without the end of its
        // session was stopped from outside, for example by `wsl --shutdown`.
        // The tab sleeps: it can start the conversation again. A shell that
        // the user ends with `exit` closes its tab as before.
        if tab.exit_code != Some(0)
            && let Some(session) = tab.agents.latest().cloned()
        {
            tab.term.stop();
            tab.state = NodeState::Sleeping;
            tab.asleep = Some(session);
            tab.agents.clear();
            return Task::none();
        }
        tab.state = NodeState::Exited {
            code: tab.exit_code,
        };
        // Its Claude ended with it.
        tab.agents.clear();

        // A tab with children stays, or the children lose their place in
        // the tree. A tab opened by `lk` stays, so its result can be read.
        if tab.keep_after_exit || has_children {
            Task::none()
        } else {
            self.close(id)
        }
    }
}

fn terminal_settings(id: NodeId, launch: &Launch) -> Settings {
    Settings {
        backend: launch.settings(id),
        font: FontSettings {
            font_type: theme::font(),
            ..FontSettings::default()
        },
        theme: ThemeSettings::new(Box::new(theme::midnight_purple())),
    }
}
