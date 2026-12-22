//! Opens the menu of the right mouse button.

use iced::Point;
use lkterm_ipc::NodeState;

use crate::app::App;
use crate::data::tabs::tree::NodeId;
use crate::view::menu::{self, Menu, Target};

impl App {
    /// The user pressed the right mouse button on the terminal of a tab.
    pub(in crate::app) fn open_menu(&mut self, id: NodeId, position: Point) {
        let Some(tab) = self.tabs.get(&id) else {
            return;
        };
        if self.active != Some(id) {
            return;
        }

        self.menu = Some(Menu {
            position,
            target: Target::Terminal {
                can_copy: tab.copy_text().is_some(),
                has_children: self.tree.has_children(id),
                in_split: self.splits.group_of(id).is_some(),
            },
            page: menu::Page::Main,
        });
    }

    /// The user pressed the right mouse button on the tab tree.
    pub(in crate::app) fn open_tree_menu(&mut self, tab: Option<NodeId>, position: Point) {
        let target = match tab {
            Some(id) if self.tabs.contains_key(&id) => Target::Tab {
                id,
                active: self.active == Some(id),
                has_children: self.tree.has_children(id),
                has_parent: self.tree.parent(id).is_some(),
                in_split: self.splits.group_of(id).is_some(),
                can_go_up: self.tree.can_shift(id, -1),
                can_go_down: self.tree.can_shift(id, 1),
                sleep: self.sleep_of(id),
                branch_can_sleep: self.tree.flatten().into_iter().any(|(other, _)| {
                    other != id
                        && self.tree.is_inside(other, id)
                        && self.sleep_of(other) == menu::Sleep::Can
                }),
            },
            _ => Target::Tree,
        };

        self.menu = Some(Menu {
            position,
            target,
            page: menu::Page::Main,
        });
    }

    /// What tab `id` can do about its sleep.
    pub(in crate::app) fn sleep_of(&self, id: NodeId) -> menu::Sleep {
        match self.tabs.get(&id) {
            Some(tab) if tab.is_asleep() => menu::Sleep::Asleep,
            Some(tab) if tab.resumable().is_some() => menu::Sleep::Can,
            Some(tab) if tab.state == NodeState::Running && tab.agents.any() => menu::Sleep::Busy,
            _ => menu::Sleep::Never,
        }
    }
}
