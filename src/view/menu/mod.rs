//! The menu of the right mouse button: on the terminal, and on the tab tree.

mod items;
mod panel;
#[cfg(test)]
mod tests;
mod workspaces;

use iced::widget::responsive;
use iced::{Element, Point};

use crate::app::Message;
use crate::data::shell::profile::Profile;
use crate::data::tabs::tree::NodeId;
use items::lines;
use panel::layer;
use workspaces::workspace_lines;

/// An open menu.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Menu {
    /// Where the user pressed the button, in the window.
    pub position: Point,
    pub target: Target,
    pub page: Page,
}

/// A menu has two pages of items. The user sees one of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    /// What the user can do with the target.
    Main,
    /// One item for each profile: a new tab with that one, in the place of
    /// the default one.
    Profiles,
    /// One item for each Claude account: the account of the workspace.
    Accounts,
}

/// What the user pressed the button on. It decides the items of the menu.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Target {
    /// The terminal of the tab on screen: copy, paste, split, rename,
    /// close.
    Terminal {
        /// The tab has selected text.
        can_copy: bool,
        /// The tab has tabs below it. They close together with it.
        has_children: bool,
        /// The tab shares the screen with other tabs.
        in_split: bool,
    },
    /// A tab of the tree: new tabs, new children of this tab, its place on
    /// screen and in the tree, its title, close it.
    Tab {
        id: NodeId,
        /// The tab is the one on screen.
        active: bool,
        has_children: bool,
        /// The tab is below another tab.
        has_parent: bool,
        /// The tab shares the screen with other tabs.
        in_split: bool,
        /// A tab with the same parent is above this one in the tree.
        can_go_up: bool,
        /// A tab with the same parent is below this one in the tree.
        can_go_down: bool,
        /// What the tab can do about its sleep.
        sleep: Sleep,
        /// A tab below this one can sleep now.
        branch_can_sleep: bool,
    },
    /// The tree, beside the tabs: new tabs.
    Tree,
    /// The name of the workspace, at the top of the tree.
    Workspaces,
}

/// What the menu of the workspaces shows.
#[derive(Debug, Clone, Default)]
pub struct Workspaces {
    /// The workspace of the window.
    pub current: Option<String>,
    /// All workspaces.
    pub names: Vec<String>,
    /// The Claude account of the workspace of the window.
    pub account: Option<String>,
    /// The Claude accounts of the configuration file.
    pub accounts: Vec<String>,
}

/// The sleep of a tab: its program ends to free the memory, and its
/// Claude conversation starts again when the user opens it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sleep {
    /// The tab has no Claude session that lkterm knows.
    Never,
    /// Its Claude waits for the user: the tab can sleep.
    Can,
    /// Its Claude works: the tab cannot sleep now.
    Busy,
    /// The tab sleeps.
    Asleep,
}

/// The menu as a layer over the whole window.
pub fn view<'a>(menu: &Menu, profiles: &[Profile], workspaces: Workspaces) -> Element<'a, Message> {
    let position = menu.position;
    let lines = match menu.target {
        Target::Workspaces => workspace_lines(menu.page, &workspaces),
        _ => lines(menu, profiles),
    };

    // The menu must stay inside the window. The size of the window is known
    // only when the layout is made.
    responsive(move |window| layer(position, lines.clone(), window)).into()
}
