//! Copies and pastes text, and takes files into a tab.

use std::path::Path;
use std::time::Instant;

use iced::Task;
use iced_term::BackendCommand;
use lkterm_ipc::NodeState;

use crate::app::tabs::tab::Tab;
use crate::app::{App, Message};
use crate::data::shell::file_link::FileLink;
use crate::data::tabs::tree::NodeId;

impl App {
    pub(in crate::app) fn copy(&self) -> Task<Message> {
        self.active
            .and_then(|id| self.tabs.get(&id))
            .and_then(Tab::copy_text)
            .map_or_else(Task::none, iced::clipboard::write)
    }

    pub(in crate::app) fn paste(&mut self, text: Option<String>) {
        let tab = self.active.and_then(|id| self.tabs.get_mut(&id));

        if let (Some(tab), Some(text)) = (tab, text)
            && !text.is_empty()
            && tab.state == NodeState::Running
        {
            tab.term.paste(&text);
        }
    }

    /// Opens in VS Code the file that tab `id` shows as `text`. Nothing
    /// happens when there is no such file.
    pub(in crate::app) fn open_file(&self, id: NodeId, text: &str) {
        if let Some(url) = self.file_url(id, text) {
            let _ = open::that_detached(url);
        }
    }

    /// A program prints a path from its own directory: the one of Claude,
    /// or the one of the shell.
    pub(in crate::app) fn file_url(&self, id: NodeId, text: &str) -> Option<String> {
        let tab = self.tabs.get(&id)?;
        let claude = tab.agents.latest().and_then(|session| session.cwd.clone());
        let dirs: Vec<String> = [claude, tab.term.cwd(), tab.launch.dir.clone()]
            .into_iter()
            .flatten()
            .collect();

        self.profiles
            .get(tab.profile)?
            .editor_url(&FileLink::parse(text), &dirs)
    }

    /// Writes the path of a dropped file into the tab on screen, as a
    /// paste. A program that reads a paste, such as Claude Code, gets only
    /// the path. A space follows it, so the paths of several files stay
    /// apart.
    pub(in crate::app) fn drop_file(&mut self, path: &Path) {
        if self.settings.open {
            return;
        }
        let tab = self.active.and_then(|id| self.tabs.get_mut(&id));
        let Some(tab) = tab.filter(|tab| tab.state == NodeState::Running && !tab.is_asleep())
        else {
            return;
        };
        let Some(profile) = self.profiles.get(tab.profile) else {
            return;
        };

        tab.term.paste(&profile.dropped(path));
        let space = BackendCommand::Write(b" ".to_vec());
        tab.term.handle(iced_term::Command::ProxyToBackend(space));
        tab.touched = Instant::now();
    }
}
