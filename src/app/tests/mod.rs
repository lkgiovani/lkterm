//! The window, used the way a user uses it: these tests show it without a
//! screen, press on what it shows, and type.
//!
//! The widgets keep their state between two steps, as in the real window:
//! which one has the keys, the size that a terminal reported. The tasks of
//! the application run too, so a request for the keys has its effect.
//!
//! Set `LKTERM_SHOTS` to a directory to get a picture of some steps.

mod claude;
mod drag;
mod profiles;
mod rename;
mod screen;
mod shell;
mod split;
mod terminal;
mod tree;
mod workspaces;

use std::collections::HashMap;
use std::task::{Context, Poll};
use std::time::Instant;

use iced::advanced::clipboard;
use iced::advanced::renderer::Headless;
use iced::advanced::widget::Operation;
use iced::advanced::widget::operation::{self, Outcome};
use iced::futures::StreamExt;
use iced::futures::executor::block_on;
use iced::futures::task::noop_waker;
use iced::keyboard::{self, Key, key::Named};
use iced::widget::pane_grid;
use iced::{Event, Font, Pixels, Point, Rectangle, Size, mouse};
use iced::{event, window};
use iced_test::runtime::task::into_stream;
use iced_test::runtime::user_interface::{Cache, UserInterface};
use iced_test::runtime::{Action, Task};
use iced_test::selector::Selector;
use iced_test::{Simulator, simulator};
use lkterm_ipc::NodeState;
use lkterm_ipc::{Position, Request, Response};

use super::claude::attention;
use super::events::{cancel_events, drag_events, file_drops};
use super::settings::Settings;
use super::view::{PANE_GAP, PANE_MIN};
use super::*;
use crate::data::shell::launch::Launch;
use crate::data::shell::profile::Profile;
use crate::data::system::prefs::{Prefs, Zoom};
use crate::data::tabs::split::{Side, Splits};
use crate::data::tabs::tree::{NodeId, Tree};
use crate::view;
use crate::view::menu::Page;
use crate::view::menu::{Menu, Target};
use crate::view::sidebar;
use crate::widget::drag_area::Zone;
use crate::widget::drop_layer::Edge;
use screen::{Keys, Window};
use shell::with_fake_shell;

/// What the listeners of the window make of a key that nothing used.
pub(super) fn named(key: Named, modifiers: keyboard::Modifiers) -> Event {
    Event::Keyboard(keyboard::Event::KeyPressed {
        key: Key::Named(key),
        modified_key: Key::Named(key),
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        location: keyboard::Location::Standard,
        modifiers,
        text: None,
        repeat: false,
    })
}
