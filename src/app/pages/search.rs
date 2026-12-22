//! The search for a text in the tab on screen.

use iced::keyboard::{self, Key, key::Named};
use iced::widget::operation;
use iced::{Task, event, window};
use iced_term::{Found, Step};

use crate::app::{App, Message as AppMessage};
use crate::data::tabs::tree::NodeId;
use crate::view;

/// An open search.
pub struct Search {
    pub tab: NodeId,
    pub text: String,
    pub found: Found,
}

#[derive(Debug, Clone)]
pub enum Message {
    /// Show the field, or go back to it.
    Open,
    /// The text in the field.
    Input(String),
    Step(Step),
    Close,
}

impl App {
    pub(in crate::app) fn on_search(&mut self, message: Message) -> Task<AppMessage> {
        match message {
            Message::Open => self.open_search(),
            Message::Input(text) => {
                if let Some(search) = &mut self.search {
                    search.text = text;
                }
                self.look(Step::Stay);
                Task::none()
            }
            Message::Step(step) => {
                self.look(step);
                Task::none()
            }
            Message::Close => {
                self.end_search();
                Task::none()
            }
        }
    }

    fn open_search(&mut self) -> Task<AppMessage> {
        let Some(id) = self.active.filter(|_| !self.settings.open) else {
            return Task::none();
        };
        let Some(tab) = self.tabs.get(&id) else {
            return Task::none();
        };
        if self.search.is_none() {
            // A selected word is what the user looks for.
            let selection = tab.term.selection();
            let text = match selection.trim() {
                line if line.contains('\n') => String::new(),
                line => line.to_string(),
            };
            self.search = Some(Search {
                tab: id,
                text,
                found: Found::default(),
            });
            self.look(Step::Stay);
        }

        Task::batch([
            operation::focus(view::search::field()),
            operation::select_all(view::search::field()),
        ])
    }

    fn look(&mut self, step: Step) {
        if let Some(search) = &mut self.search
            && let Some(tab) = self.tabs.get_mut(&search.tab)
        {
            search.found = tab.term.search(&search.text, step);
        }
    }

    /// Closes the field. The last match stays selected.
    pub(in crate::app) fn end_search(&mut self) {
        if let Some(search) = self.search.take()
            && let Some(tab) = self.tabs.get_mut(&search.tab)
        {
            tab.term.search("", Step::Stay);
        }
    }
}

/// Enter goes to the match above, Shift+Enter to the one below, and Escape
/// closes the search. Enter in the terminal belongs to its program.
pub fn events(
    event: iced::Event,
    status: event::Status,
    _window: window::Id,
) -> Option<AppMessage> {
    let iced::Event::Keyboard(keyboard::Event::KeyPressed {
        key: Key::Named(key),
        modifiers,
        ..
    }) = event
    else {
        return None;
    };
    let message = match key {
        Named::Escape => Message::Close,
        Named::Enter if status == event::Status::Ignored && modifiers.shift() => {
            Message::Step(Step::Down)
        }
        Named::Enter if status == event::Status::Ignored => Message::Step(Step::Up),
        _ => return None,
    };

    Some(AppMessage::Search(message))
}
