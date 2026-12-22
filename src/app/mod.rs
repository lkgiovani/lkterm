//! The application: its state, its messages, and what the window shows.
//!
//! The parts with one job each are in the modules below.

mod claude;
mod events;
mod icon;
mod message;
mod pages;
mod remote;
mod shortcut;
mod tabs;
mod update;
mod view;
pub mod workspace;
// The tests start `sh` in the tabs.
#[cfg(all(test, unix))]
mod tests;

pub use claude::notify;
pub use message::Message;
pub use pages::{palette, search, settings};

use std::collections::{BTreeMap, BTreeSet, HashMap};

use iced::theme::Palette;
use iced::{Size, Task, Theme};
use search::Search;
use settings::Settings;

use crate::data::shell::launch::StartArgs;
use crate::data::shell::profile::{self, Profile};
use crate::data::system::install::Install;
use crate::data::system::prefs::Prefs;
use crate::data::tabs::split::Splits;
use crate::data::tabs::tree::{NodeId, Tree};
use crate::data::tabs::workspace::{SavedTab, Store};
use crate::theme::ui;
use crate::view::menu::Menu;
use crate::widget::drag_area::Zone;
use crate::widget::drop_layer::Edge;
use tabs::tab::Tab;
use workspace::{Naming, Workspace};

pub const APP_NAME: &str = "lkterm";

pub struct App {
    tree: Tree,
    tabs: HashMap<NodeId, Tab>,
    /// The tab on screen. It is `None` only while the window closes.
    active: Option<NodeId>,
    /// Size of the terminal area, for tabs that open in the background.
    layout: Option<Size>,
    /// The kinds of shell a tab can start. The first one is the default.
    profiles: Vec<Profile>,
    /// Width of the tab tree and zoom. They are kept between runs.
    prefs: Prefs,
    /// The width the tab tree shows while the user drags its edge. The
    /// terminal keeps its size until the user lets go.
    sidebar_drag: Option<f32>,
    /// The menu of the right mouse button, while it is open.
    menu: Option<Menu>,
    settings: Settings,
    /// The tabs that share the screen.
    splits: Splits,
    /// The title that the user types for a tab, while the field is open.
    rename: Option<Rename>,
    /// The tab that gets another parent: the next tab the user presses.
    moving: Option<NodeId>,
    /// The tab that the user drags in the tree.
    drag: Option<Drag>,
    /// The workspace of the window. `None`: its tabs are not kept.
    workspace: Option<Workspace>,
    /// The name that the user types for a new workspace, while the field
    /// is open.
    naming: Option<Naming>,
    /// The folder of the workspaces. `None`: the system has none, and in
    /// the tests.
    store: Option<Store>,
    /// The names of the workspaces, as the folder had them at the last
    /// look.
    workspace_names: Vec<String>,
    /// The Claude accounts of the configuration file: each name with its
    /// variables.
    accounts: BTreeMap<String, BTreeMap<String, String>>,
    /// The window has the focus of the system.
    focused: bool,
    /// The tabs that have a notification of Windows.
    notified: BTreeSet<NodeId>,
    /// The search in the tab on screen, while its field is open.
    search: Option<Search>,
    /// The command palette, while it is open.
    palette: Option<palette::Palette>,
    /// The tabs that closed, each with the tabs below it. The last one is
    /// the first to open again.
    closed: Vec<Vec<SavedTab>>,
}

/// A tab on its way to another place of the tree.
struct Drag {
    tab: NodeId,
    /// The line of the tree under the mouse: its tab, and the part of it.
    over: Option<(NodeId, Zone)>,
    /// The mouse is over the tree: on a line, or on the free part below
    /// the lines.
    over_tree: bool,
    /// The tab on screen under the mouse, and the nearest side of it.
    screen: Option<(NodeId, Edge)>,
}

/// Where a dragged tab goes when the user lets go of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Landing {
    /// On a part of the line of this tab.
    Line(NodeId, Zone),
    /// On the free part of the tree: the end of the top level.
    End,
    /// On a tab on screen: the dragged tab shares the screen with it, at
    /// this side of it. The tree does not change.
    Screen(NodeId, Edge),
}

/// A new title for a tab, before the user accepts it.
struct Rename {
    id: NodeId,
    title: String,
}

impl App {
    pub fn new() -> (Self, Task<Message>) {
        let install = Install::current();
        if let Some(install) = &install {
            install.start();
        }
        let start = StartArgs::of_process();
        // A test must not see the files of the person who runs it.
        let accounts = match cfg!(test) {
            true => BTreeMap::new(),
            false => lkterm_ipc::config::Config::load()
                .map(|config| config.claude.accounts)
                .unwrap_or_default(),
        };

        let mut app = Self {
            tree: Tree::default(),
            tabs: HashMap::new(),
            active: None,
            layout: None,
            profiles: profile::detect(),
            prefs: Prefs::load(),
            sidebar_drag: None,
            menu: None,
            settings: Settings::new(install),
            splits: Splits::default(),
            rename: None,
            moving: None,
            drag: None,
            workspace: None,
            naming: None,
            store: if cfg!(test) { None } else { Store::of_user() },
            workspace_names: Vec::new(),
            accounts,
            focused: true,
            notified: BTreeSet::new(),
            search: None,
            palette: None,
            closed: Vec::new(),
        };
        app.refresh_workspaces();

        // A window that starts a program opens a workspace only when the
        // command line names one. Another window opens the last one.
        let wanted = start.workspace.clone().or_else(|| {
            start
                .launch
                .is_none()
                .then(|| app.prefs.last_workspace.clone())
                .flatten()
        });
        let mut active = None;
        if let Some(name) = wanted
            && let Some(store) = app.store.clone()
            && let Some(name) = crate::data::tabs::workspace::valid_name(&name).map(str::to_string)
            && app.open_elsewhere(&name).is_none()
        {
            let saved = store.load(&name);
            app.enter_workspace(name, saved.clone());
            active = app.restore(&saved);
        }

        if app.tabs.is_empty() {
            let profile = app.default_profile();
            let launch = start
                .launch
                .unwrap_or_else(|| app.profiles[profile].launch(&[], None));
            let first = app
                .open(None, profile, launch, None, false)
                .unwrap_or_else(|error| panic!("{error}"));
            active = Some(first);
        }
        let first = active.or_else(|| app.tree.flatten().first().map(|&(id, _)| id));
        let focus = match first {
            Some(id) => app.select(id),
            None => Task::none(),
        };

        (app, focus)
    }

    pub fn title(&self) -> String {
        if self.settings.open {
            return format!("Configurações — {APP_NAME}");
        }

        let place = match &self.workspace {
            Some(workspace) => format!("{} — {APP_NAME}", workspace.name),
            None => APP_NAME.to_string(),
        };
        match self.active.and_then(|id| self.tabs.get(&id)) {
            Some(tab) => format!("{} — {place}", tab.title()),
            None => place,
        }
    }

    /// The zoom: it scales the terminal text and the tab tree together.
    pub fn scale_factor(&self) -> f32 {
        self.prefs.zoom
    }

    pub fn theme(&self) -> Theme {
        Theme::custom(
            "Midnight Purple 2077".to_string(),
            Palette {
                background: ui::BACKGROUND,
                text: ui::TEXT,
                primary: ui::PURPLE,
                success: ui::GREEN,
                warning: ui::ACCENT,
                danger: ui::RED,
            },
        )
    }
}
