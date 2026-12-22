//! Which tabs need the user: a Claude that waits for an answer, and one
//! that finished while the user looked at something else.

use iced::{Task, event, window};
use lkterm_ipc::AgentEvent;

use crate::app::{App, Message};
use crate::data::tabs::tree::NodeId;

/// Why a tab needs the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Attention {
    /// Its Claude asks for something, such as a permission. The mark stays
    /// until the user types in the tab.
    Asking,
    /// Its Claude finished, and the user did not see it yet.
    Finished,
}

impl App {
    /// Marks tab `id` after a step of its Claude. The window also asks for
    /// the user when another window has the focus.
    pub(in crate::app) fn attend(&mut self, id: NodeId, event: AgentEvent) -> Task<Message> {
        let seen = self.focused && self.is_shown(id);
        let Some(tab) = self.tabs.get_mut(&id) else {
            return Task::none();
        };
        tab.attention = match event {
            AgentEvent::Waiting => Some(Attention::Asking),
            // A Claude inside another one finished: the tab still works.
            AgentEvent::Done if tab.agents.resumable().is_some() && !seen => {
                Some(Attention::Finished)
            }
            _ => None,
        };
        let calls = match tab.attention {
            Some(Attention::Asking) => true,
            // The Claude that opened the tab with `lk` reads the answer.
            Some(Attention::Finished) => !tab.keep_after_exit,
            None => false,
        };
        if !calls || self.focused {
            return Task::none();
        }
        if self.prefs.notifications {
            self.notify(id);
        }
        if !self.prefs.alerts {
            return Task::none();
        }

        // The icon in the taskbar flashes until the window has the focus.
        window::latest().and_then(|id| {
            window::request_user_attention(id, Some(window::UserAttention::Informational))
        })
    }

    /// The user looks at the tabs on screen: what finished there is seen.
    pub(in crate::app) fn attention_seen(&mut self) {
        let Some(active) = self.active else {
            return;
        };
        for shown in self.splits.shown_with(active) {
            if let Some(tab) = self.tabs.get_mut(&shown)
                && tab.attention == Some(Attention::Finished)
            {
                tab.attention = None;
            }
        }
    }

    /// Goes to the next tab that needs the user: first the ones that ask,
    /// then the ones that finished, in the order of the tree.
    pub(in crate::app) fn next_attention(&mut self) -> Task<Message> {
        let mut order: Vec<NodeId> = self.tree.flatten().into_iter().map(|(id, _)| id).collect();
        if let Some(place) = order.iter().position(|id| Some(*id) == self.active) {
            order.rotate_left(place);
            order.remove(0);
        }
        let next = [Attention::Asking, Attention::Finished]
            .into_iter()
            .find_map(|wanted| {
                order
                    .iter()
                    .copied()
                    .find(|id| self.tabs.get(id).and_then(|tab| tab.attention) == Some(wanted))
            });

        match next {
            Some(id) => self.select(id),
            None => Task::none(),
        }
    }
}

/// The window got the focus, or lost it.
pub fn focus_events(
    event: iced::Event,
    _status: event::Status,
    _window: window::Id,
) -> Option<Message> {
    match event {
        iced::Event::Window(window::Event::Focused) => Some(Message::WindowFocus(true)),
        iced::Event::Window(window::Event::Unfocused) => Some(Message::WindowFocus(false)),
        _ => None,
    }
}
