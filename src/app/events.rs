//! What the window listens to.

use iced::keyboard::{self, Key, key::Named};
use iced::{Subscription, event, mouse, window};

use crate::app::settings;
use crate::app::{App, Message};
use crate::app::{
    claude::{attention, notify, sleep},
    palette, remote, search, shortcut,
};

impl App {
    pub fn subscription(&self) -> Subscription<Message> {
        let terminals = self
            .tabs
            .values()
            .map(|tab| tab.term.subscription().map(Message::Terminal));

        let mut events = vec![
            Subscription::run(remote::calls).map(|call| Message::Ipc(Box::new(call))),
            Subscription::run(notify::presses).map(Message::OpenNotified),
            event::listen_with(shortcut::shortcut),
            event::listen_with(file_drops),
            event::listen_with(attention::focus_events),
            window::open_events().map(Message::WindowOpened),
        ];
        if self.prefs.sleep_after().is_some() {
            events.push(Subscription::run(sleep::ticks));
        }
        // The cursor leaves the thin edge during a drag. Follow it over the
        // whole window, and only for as long as the drag lasts.
        if self.sidebar_drag.is_some() {
            events.push(event::listen_with(edge_drag));
        }
        if self.palette.is_some() {
            events.push(event::listen_with(palette::events));
        } else if self.menu.is_some() {
            events.push(event::listen_with(menu_events));
        } else if self.drag.is_some() {
            events.push(event::listen_with(drag_events));
        } else if self.rename.is_some() || self.moving.is_some() || self.naming.is_some() {
            events.push(event::listen_with(cancel_events));
        } else if self.settings.open {
            events.push(event::listen_with(settings_events));
        } else if self.search.is_some() {
            events.push(event::listen_with(search::events));
        }

        Subscription::batch(terminals.chain(events))
    }
}

/// A file that the user dropped on the window.
pub(super) fn file_drops(
    event: iced::Event,
    _status: event::Status,
    _window: window::Id,
) -> Option<Message> {
    match event {
        iced::Event::Window(window::Event::FileDropped(path)) => Some(Message::FileDropped(path)),
        _ => None,
    }
}

/// The Escape key closes the settings page.
pub(super) fn settings_events(
    event: iced::Event,
    _status: event::Status,
    _window: window::Id,
) -> Option<Message> {
    match event {
        iced::Event::Keyboard(keyboard::Event::KeyPressed {
            key: Key::Named(Named::Escape),
            ..
        }) => Some(Message::Settings(settings::Message::Close)),
        _ => None,
    }
}

/// The Escape key leaves the field for a title and the move of a tab.
pub(super) fn cancel_events(
    event: iced::Event,
    _status: event::Status,
    _window: window::Id,
) -> Option<Message> {
    match event {
        iced::Event::Keyboard(keyboard::Event::KeyPressed {
            key: Key::Named(Named::Escape),
            ..
        }) => Some(Message::Cancel),
        _ => None,
    }
}

/// What ends a drag without a drop: the Escape key, and a change to
/// another window. The window can miss the end of the press then.
pub(super) fn drag_events(
    event: iced::Event,
    _status: event::Status,
    _window: window::Id,
) -> Option<Message> {
    match event {
        iced::Event::Keyboard(keyboard::Event::KeyPressed {
            key: Key::Named(Named::Escape),
            ..
        })
        | iced::Event::Window(window::Event::Unfocused) => Some(Message::Cancel),
        _ => None,
    }
}

/// What closes the menu from outside of it: the Escape key, and a change
/// to another window.
pub(super) fn menu_events(
    event: iced::Event,
    _status: event::Status,
    _window: window::Id,
) -> Option<Message> {
    match event {
        iced::Event::Keyboard(keyboard::Event::KeyPressed {
            key: Key::Named(Named::Escape),
            ..
        })
        | iced::Event::Window(window::Event::Unfocused) => Some(Message::MenuClose),
        _ => None,
    }
}

/// Follows the mouse while the user holds the edge of the tab tree.
fn edge_drag(event: iced::Event, _status: event::Status, _window: window::Id) -> Option<Message> {
    match event {
        iced::Event::Mouse(mouse::Event::CursorMoved { position }) => {
            Some(Message::SidebarResize(position.x))
        }
        iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
            Some(Message::SidebarResizeEnd)
        }
        _ => None,
    }
}
