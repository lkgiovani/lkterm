//! What the terminal of a tab reports: its output, its title, its end.

use std::time::Instant;

use iced::Task;
use iced_term::actions::Action;
use iced_term::{AlacrittyEvent, BackendCommand, ClipboardType, MouseButton};
use lkterm_ipc::NodeState;

use crate::app::claude::attention::Attention;
use crate::app::{App, Message};
use crate::data::tabs::tree::NodeId;

impl App {
    pub(in crate::app) fn on_terminal(
        &mut self,
        id: NodeId,
        command: BackendCommand,
    ) -> Task<Message> {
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
    pub(in crate::app) fn on_exit(&mut self, id: NodeId) -> Task<Message> {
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
