//! The application: its state, its messages, and what the window shows.
//!
//! The parts with one job each are in the modules below.

mod arrange;
mod attention;
mod icon;
pub mod notify;
pub mod palette;
mod remote;
pub mod search;
pub mod settings;
mod shortcut;
mod sleep;
mod tab;
mod tabs;
pub mod workspace;
// The tests start `sh` in the tabs.
#[cfg(all(test, unix))]
mod tests;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::time::Instant;

use iced::keyboard::{self, Key, key::Named};
use iced::theme::Palette;
use iced::widget::{container, mouse_area, pane_grid, space, stack};
use iced::{
    Background, Border, Color, Element, Point, Size, Subscription, Task, Theme, event, mouse,
    padding, window,
};
use iced_term::{BackendCommand, TerminalView};
use lkterm_ipc::NodeState;

use crate::data::file_link::FileLink;
use crate::data::install::Install;
use crate::data::launch::StartArgs;
use crate::data::prefs::{self, Prefs, SIDEBAR_DEFAULT, Zoom};
use crate::data::profile::{self, Profile};
use crate::data::split::{Group, Side, Splits};
use crate::data::tree::{NodeId, Tree};
use crate::data::workspace::{SavedTab, Store};
use crate::theme::ui;
use crate::view::menu::{self, Menu, Target};
use crate::view::sidebar::{self, DropMark, Entry};
use crate::view::welcome;
use crate::view::{self};
use crate::widget::drag_area::Zone;
use crate::widget::drop_layer::{Edge, drop_layer};
use remote::Call;
use search::Search;
use settings::Settings;
use tab::Tab;
use workspace::{Naming, Workspace};

pub const APP_NAME: &str = "lkterm";
/// Space between two panes of a split. The user drags it to resize them.
const PANE_GAP: f32 = 5.0;
/// A pane is not made smaller than this.
const PANE_MIN: f32 = 80.0;

#[derive(Debug, Clone)]
pub enum Message {
    Terminal(iced_term::Event),
    /// A request from the `lk` command. It is in a box: a request can be
    /// big, and every message would take that size.
    Ipc(Box<Call>),
    Select(NodeId),
    SelectNext,
    SelectPrevious,
    /// Open the shell of a profile in a new tab.
    New {
        /// Position in the profile list. `None`: the default profile for a
        /// top-level tab, the profile of the parent for a child.
        profile: Option<usize>,
        /// Open the tab below the tab on screen.
        child: bool,
    },
    /// Open the shell of a profile in a new tab below `parent`.
    NewChild {
        parent: NodeId,
        /// Position in the profile list. `None`: the profile of the
        /// parent.
        profile: Option<usize>,
    },
    /// Close the tab on screen and all tabs below it.
    CloseActive,
    /// Close this tab and all tabs below it.
    Close(NodeId),
    /// Open a new child of a tab, on screen together with it. `None`: the
    /// tab on screen.
    Split {
        tab: Option<NodeId>,
        side: Side,
    },
    /// Put this tab on screen together with the tab on screen.
    ShowWith {
        tab: NodeId,
        side: Side,
    },
    /// Show a tab alone again. `None`: the tab on screen.
    Unsplit(Option<NodeId>),
    /// The user pressed a pane of the split.
    PaneClicked(pane_grid::Pane),
    /// The user moved the line between two panes.
    PaneResized(pane_grid::ResizeEvent),
    /// Show a field for the title of a tab in the tree. `None`: the tab on
    /// screen.
    Rename(Option<NodeId>),
    /// The text in the field for the title.
    RenameInput(String),
    /// The user pressed Enter in the field for the title.
    RenameSubmit,
    /// The user wants another parent for a tab: the next tab the user
    /// presses in the tree. `None`: the tab on screen.
    Move(Option<NodeId>),
    /// Put a tab, with the tabs below it, below `parent`. `None`: at the
    /// top level.
    MoveTo {
        tab: NodeId,
        parent: Option<NodeId>,
    },
    /// Move a tab by `step` places among the tabs with the same parent. A
    /// negative step is up. `None`: the tab on screen.
    Shift {
        tab: Option<NodeId>,
        step: isize,
    },
    /// The user started to drag a tab of the tree.
    DragStart(NodeId),
    /// During a drag, the mouse is over this part of a tab. `None`: the
    /// mouse left the tab.
    DragOver {
        tab: NodeId,
        zone: Option<Zone>,
    },
    /// During a drag, the mouse came over the tree, or left it.
    DragOverTree(bool),
    /// During a drag, the mouse came over a tab on screen, near this side
    /// of it. `None`: the mouse is on no tab on screen.
    DragOverScreen(Option<(NodeId, Edge)>),
    /// The user let go of the dragged tab.
    DragEnd,
    /// Leave the field for the title, the move of a tab, or a drag.
    Cancel,
    /// The user pressed the right mouse button on the tab tree: on a tab,
    /// or beside the tabs.
    TreeMenu {
        tab: Option<NodeId>,
        position: Point,
    },
    /// The user pressed the edge between the tab tree and the terminal.
    SidebarResizeStart,
    /// The cursor is at this horizontal position while the edge is held.
    SidebarResize(f32),
    SidebarResizeEnd,
    /// Give the tab tree its normal width again.
    SidebarResizeReset,
    Zoom(Zoom),
    /// Close the menu of the right mouse button.
    MenuClose,
    /// Show another page of the open menu.
    MenuPage(menu::Page),
    /// Copy the selected text of the tab on screen.
    Copy,
    /// Paste the text of the clipboard into the tab on screen.
    Paste,
    /// The clipboard gave its text. `None`: it has no text.
    Pasted(Option<String>),
    /// The user dropped a file on the window. A drop of several files
    /// gives one message for each file.
    FileDropped(PathBuf),
    Settings(settings::Message),
    Workspace(workspace::Message),
    /// End the Claude of a tab, and keep its text. `branch`: the tabs below
    /// it too.
    Sleep {
        tab: NodeId,
        branch: bool,
    },
    /// Start the Claude conversation of a sleeping tab again.
    Wake(NodeId),
    /// The time to look for tabs that waited long enough to sleep.
    SleepCheck,
    /// The window of the program is on screen.
    WindowOpened(window::Id),
    /// The window got the focus, or lost it.
    WindowFocus(bool),
    /// The user pressed the notification of this tab.
    OpenNotified(NodeId),
    /// Show the next tab whose Claude needs the user.
    NextAttention,
    /// Open the tab that closed last again.
    Reopen,
    Search(search::Message),
    Palette(palette::Message),
}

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
            && let Some(name) = crate::data::workspace::valid_name(&name).map(str::to_string)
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

    /// Does what the message asks. Then the workspace keeps the tabs.
    pub fn update(&mut self, message: Message) -> Task<Message> {
        let had_field = self.search.is_some() || self.palette.is_some();
        let task = self.handle(message);
        self.drop_old_notices();
        self.autosave();

        // A field that closed had the keys.
        if had_field && self.search.is_none() && self.palette.is_none() {
            return task.chain(self.focus_active());
        }
        task
    }

    fn handle(&mut self, message: Message) -> Task<Message> {
        // Each action of the user closes the menu. The output of a program,
        // a request of `lk`, the result of an update and a new window are
        // not actions of the user.
        let from_user = !matches!(
            message,
            Message::Terminal(_)
                | Message::Ipc(_)
                | Message::Pasted(_)
                | Message::WindowOpened(_)
                | Message::WindowFocus(_)
                | Message::SleepCheck
                | Message::Settings(
                    settings::Message::Checked(_) | settings::Message::Installed(_)
                )
        );
        // The menu that this action closes. One action shows it again,
        // with another page.
        let mut closed_menu = None;
        if from_user {
            closed_menu = self.menu.take();
            if !matches!(message, Message::Palette(_)) {
                self.palette = None;
            }
            // An action ends the rename and the move too. The actions that
            // are a step of one of them do not end that one.
            if !matches!(message, Message::RenameInput(_) | Message::RenameSubmit) {
                self.rename = None;
            }
            if !matches!(
                message,
                Message::Workspace(workspace::Message::Input(_) | workspace::Message::Submit)
            ) {
                self.naming = None;
            }
            if !matches!(message, Message::Select(_)) {
                self.moving = None;
            }
            let drags = matches!(
                message,
                Message::DragOver { .. }
                    | Message::DragOverTree(_)
                    | Message::DragOverScreen(_)
                    | Message::DragEnd
            );
            if !drags {
                self.drag = None;
            }
        }

        match message {
            Message::Terminal(iced_term::Event::BackendCall(id, command)) => {
                self.on_terminal(id, command)
            }
            Message::Terminal(iced_term::Event::ContextMenu(id, position)) => {
                // The right button does not give the keys to a pane. The
                // menu is for the tab on screen, so make this one that tab.
                let focus = if self.active != Some(id) && self.is_shown(id) {
                    self.select(id)
                } else {
                    Task::none()
                };
                self.open_menu(id, position);
                focus
            }
            Message::Ipc(call) => {
                let call = *call;
                let (response, task) = self.answer(call.request);
                // The command may be gone already. Then nobody needs the answer.
                let _ = call.reply.send(response);
                task
            }
            // While a tab moves, a press on a tab names the new parent.
            Message::Select(id) => match self.moving.take() {
                Some(tab) => self.move_to(tab, Some(id)),
                None => self.select(id),
            },
            Message::SelectNext => self.step(1),
            Message::SelectPrevious => self.step(-1),
            Message::New { profile, child } => {
                let parent = if child { self.active } else { None };
                self.open_shell(profile, parent)
            }
            Message::NewChild { parent, profile } => self.open_shell(profile, Some(parent)),
            Message::Close(id) => self.close(id),
            Message::Split { tab, side } => self.split(tab.or(self.active), side),
            Message::ShowWith { tab, side } => self.show_with(tab, side),
            Message::Unsplit(tab) => self.unsplit(tab.or(self.active)),
            Message::PaneClicked(pane) => self.on_pane_click(pane),
            Message::PaneResized(resize) => {
                self.on_pane_resize(resize);
                Task::none()
            }
            Message::Rename(tab) => self.rename_start(tab.or(self.active)),
            Message::RenameInput(title) => {
                if let Some(rename) = &mut self.rename {
                    rename.title = title;
                }
                Task::none()
            }
            Message::RenameSubmit => self.rename_submit(),
            Message::Move(tab) => {
                self.moving = tab.or(self.active).filter(|id| self.tree.contains(*id));
                Task::none()
            }
            Message::MoveTo { tab, parent } => self.move_to(tab, parent),
            Message::Shift { tab, step } => self.shift(tab.or(self.active), step),
            Message::DragStart(tab) => {
                self.drag = self.tree.contains(tab).then_some(Drag {
                    tab,
                    over: None,
                    over_tree: false,
                    screen: None,
                });
                Task::none()
            }
            Message::DragOver { tab, zone } => {
                self.drag_over(tab, zone);
                Task::none()
            }
            Message::DragOverTree(over) => {
                if let Some(drag) = &mut self.drag {
                    drag.over_tree = over;
                }
                Task::none()
            }
            Message::DragOverScreen(screen) => {
                if let Some(drag) = &mut self.drag {
                    drag.screen = screen;
                }
                Task::none()
            }
            Message::DragEnd => self.drag_end(),
            // The update above closed the field, or ended the move or the
            // drag.
            Message::Cancel => self.focus_active(),
            Message::TreeMenu { tab, position } => {
                self.open_tree_menu(tab, position);
                Task::none()
            }
            Message::CloseActive => match self.active {
                Some(id) => self.close(id),
                None => Task::none(),
            },
            Message::SidebarResizeStart => {
                self.sidebar_drag = Some(self.prefs.sidebar_width);
                Task::none()
            }
            Message::SidebarResize(cursor) => {
                if let Some(width) = &mut self.sidebar_drag {
                    // The cursor holds the middle of the edge.
                    *width = prefs::sidebar_width((cursor - sidebar::EDGE / 2.0).round());
                }
                Task::none()
            }
            Message::SidebarResizeEnd => {
                // Only now the terminal gets its new width, in one step.
                if let Some(width) = self.sidebar_drag.take()
                    && width != self.prefs.sidebar_width
                {
                    self.prefs.set_sidebar_width(width);
                    self.prefs.save();
                }
                Task::none()
            }
            Message::SidebarResizeReset => {
                self.sidebar_drag = None;
                self.prefs.set_sidebar_width(SIDEBAR_DEFAULT);
                self.prefs.save();
                Task::none()
            }
            Message::Zoom(zoom) => {
                self.prefs.zoom(zoom);
                self.prefs.save();
                Task::none()
            }
            Message::MenuClose => Task::none(),
            Message::MenuPage(page) => {
                self.menu = closed_menu.map(|menu| Menu { page, ..menu });
                Task::none()
            }
            Message::Copy => self.copy(),
            Message::Paste => iced::clipboard::read().map(Message::Pasted),
            Message::Pasted(text) => {
                self.paste(text);
                Task::none()
            }
            Message::FileDropped(path) => {
                self.drop_file(&path);
                Task::none()
            }
            Message::Settings(message) => self.on_settings(message),
            Message::Workspace(message) => self.on_workspace(message),
            Message::Sleep { tab, branch } => {
                // The menu offers only what can be done. A failure here is
                // a tab that changed in the meantime.
                if branch {
                    let _ = self.sleep_branch(tab);
                } else {
                    let _ = self.sleep(tab);
                }
                Task::none()
            }
            Message::Wake(tab) => self.wake(tab).unwrap_or_else(|_| Task::none()),
            Message::SleepCheck => {
                self.sleep_idle(std::time::Instant::now());
                Task::none()
            }
            Message::WindowOpened(id) => icon::set(id),
            Message::WindowFocus(focused) => {
                self.focused = focused;
                if focused {
                    self.attention_seen();
                }
                Task::none()
            }
            Message::OpenNotified(id) => self.open_notified(id),
            Message::NextAttention => self.next_attention(),
            Message::Reopen => self.reopen(),
            Message::Search(message) => self.on_search(message),
            Message::Palette(message) => self.on_palette(message),
        }
    }

    pub fn view(&self) -> Element<'_, Message> {
        let menu_tab = match self.menu {
            Some(Menu {
                target: Target::Tab { id, .. },
                ..
            }) => Some(id),
            _ => None,
        };
        let on_screen = self
            .active
            .map(|id| self.splits.shown_with(id))
            .unwrap_or_default();
        let dragged = self.drag.as_ref().map(|drag| drag.tab);
        let landing = self.landing();
        let order = self.tree.flatten();
        let last = order.last().map(|&(id, _)| id);
        let entries = order
            .into_iter()
            .filter_map(|(id, depth)| {
                let tab = self.tabs.get(&id)?;
                let active = self.active == Some(id);
                let rename = self.rename.as_ref().filter(|rename| rename.id == id);
                let mut beside = self.splits.shown_with(id);
                beside.retain(|&other| other != id);
                let drop = match landing {
                    Some(Landing::Line(over, zone)) if over == id => Some(DropMark {
                        zone,
                        // Right below a tab with children is the place of
                        // its first child.
                        depth: depth
                            + usize::from(zone == Zone::Below && self.tree.has_children(id)),
                    }),
                    // The end of the top level is below the last line.
                    Some(Landing::End) if last == Some(id) => Some(DropMark {
                        zone: Zone::Below,
                        depth: 0,
                    }),
                    _ => None,
                };

                Some(Entry {
                    id,
                    depth,
                    title: tab.title().to_string(),
                    marker: tab.marker(),
                    active,
                    shown: !active && on_screen.contains(&id),
                    beside,
                    targeted: menu_tab == Some(id),
                    rename: rename.map(|rename| rename.title.clone()),
                    moving: self.moving == Some(id) || dragged == Some(id),
                    drop,
                })
            })
            .collect();

        // The edge of the tree, the menu, the field for a title, the move
        // of a tab and a drag own the mouse and the keys while they are in
        // use.
        let modal = self.rename.is_some() || self.moving.is_some() || self.naming.is_some();
        let inert = self.palette.is_some()
            || self.sidebar_drag.is_some()
            || self.menu.is_some()
            || modal
            || self.drag.is_some();
        let shown = if self.settings.open {
            None
        } else {
            self.active.filter(|id| self.tabs.contains_key(id))
        };
        let terminal: Element<'_, Message> = match shown {
            // The view of a terminal keeps its own state apart from the
            // state of another terminal, so no key is needed here.
            Some(id) => match self.splits.group_of(id) {
                Some(group) => self.panes(group, id, inert),
                None => self.terminal(id, inert),
            },
            None if self.settings.open => view::settings::view(
                &self.settings,
                &self.profiles,
                self.default_profile(),
                &self.prefs,
                &self.workspace_names,
                self.workspace
                    .as_ref()
                    .map(|workspace| workspace.name.as_str()),
            )
            .map(Message::Settings),
            None => welcome::view(&self.profiles),
        };
        // A press beside the tree ends the rename or the move. The area is
        // always there: a new widget around the terminals would give them a
        // new state. The area also compares the kind of widget inside it,
        // so a split never gets the state of a terminal.
        let mut terminal = mouse_area(terminal);
        if modal {
            terminal = terminal.on_press(Message::Cancel);
        }

        // The tree is a layer over the terminal, not a column beside it.
        // A drag of its edge then moves only the tree. The terminal gets its
        // new width one time, when the user lets go. A new width for each
        // step of the mouse draws the full terminal each time: that is slow.
        let width = self.prefs.sidebar_width;
        let terminal = container(terminal).padding(padding::left(width + sidebar::EDGE));
        let sidebar = sidebar::view(
            entries,
            self.sidebar_drag.unwrap_or(width),
            self.sidebar_drag.is_some(),
            self.settings.open,
            self.moving,
            dragged,
            sidebar::Header {
                workspace: self
                    .workspace
                    .as_ref()
                    .map(|workspace| workspace.name.clone()),
                naming: self
                    .naming
                    .as_ref()
                    .map(|naming| (naming.text.clone(), naming.error)),
            },
        );

        let mut layers = stack![terminal, sidebar];
        // While a tab is dragged, each tab on screen is a place for it.
        // The layer comes after the tree: the tree keeps its state.
        if let (Some(drag), Some(shown)) = (&self.drag, shown) {
            let places = container(self.drop_places(drag.tab, shown, landing))
                .padding(padding::left(width + sidebar::EDGE));
            layers = layers.push(places);
        }
        if let Some(menu) = &self.menu {
            let workspaces = menu::Workspaces {
                current: self
                    .workspace
                    .as_ref()
                    .map(|workspace| workspace.name.clone()),
                names: self.workspace_names.clone(),
                account: self
                    .workspace
                    .as_ref()
                    .and_then(|workspace| workspace.account.clone()),
                accounts: self.accounts.keys().cloned().collect(),
            };
            layers = layers.push(menu::view(menu, &self.profiles, workspaces));
        }
        if let Some(palette) = &self.palette {
            layers = layers.push(view::palette::view(palette));
        }

        layers.into()
    }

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

    /// The terminal of one tab, with the field of the search when it is
    /// open for this tab.
    fn terminal(&self, id: NodeId, inert: bool) -> Element<'_, Message> {
        let terminal = self.bare_terminal(id, inert);
        match &self.search {
            Some(search) if search.tab == id => stack![terminal, view::search::view(search)].into(),
            _ => terminal,
        }
    }

    /// A sleeping tab shows its last text, and a note with a button that
    /// wakes it up.
    fn bare_terminal(&self, id: NodeId, inert: bool) -> Element<'_, Message> {
        match self.tabs.get(&id) {
            Some(tab) if tab.is_asleep() => stack![
                TerminalView::show_inert(&tab.term).map(Message::Terminal),
                view::asleep::note(id),
            ]
            .into(),
            Some(tab) if inert => TerminalView::show_inert(&tab.term).map(Message::Terminal),
            Some(tab) => TerminalView::show(&tab.term).map(Message::Terminal),
            None => space().into(),
        }
    }

    /// The tabs of a split, each one in its pane. The pane of the tab that
    /// has the keys has a line around it.
    fn panes<'a>(&'a self, group: &'a Group, active: NodeId, inert: bool) -> Element<'a, Message> {
        let line = |color| pane_grid::Line { color, width: 2.0 };

        pane_grid(&group.panes, move |_, &id, _| {
            let color = if id == active { ui::PURPLE } else { ui::BORDER };
            let frame = container(self.terminal(id, inert))
                .padding(1)
                .style(move |_| {
                    container::Style::default().border(Border::default().color(color).width(1))
                });

            pane_grid::Content::new(frame)
        })
        .spacing(PANE_GAP)
        .min_size(PANE_MIN)
        .on_click(Message::PaneClicked)
        .on_resize(PANE_GAP, Message::PaneResized)
        .style(move |_| pane_grid::Style {
            // The panes are not dragged to another place.
            hovered_region: pane_grid::Highlight {
                background: Background::Color(Color::TRANSPARENT),
                border: Border::default(),
            },
            picked_split: line(ui::ACCENT),
            hovered_split: line(ui::PURPLE),
        })
        .into()
    }

    /// The places on screen for the tab `dragged`: each tab on screen but
    /// the dragged one. `shown` is the selected tab.
    fn drop_places(
        &self,
        dragged: NodeId,
        shown: NodeId,
        landing: Option<Landing>,
    ) -> Element<'_, Message> {
        let group = self.splits.group_of(shown);
        let places = move |size: Size| {
            let mut places = match group {
                Some(group) => group.places(PANE_GAP, PANE_MIN, size),
                None => vec![(shown, iced::Rectangle::with_size(size))],
            };
            // A tab does not go beside itself.
            places.retain(|&(tab, _)| tab != dragged);

            places
        };

        let layer = drop_layer(places, Message::DragOverScreen);
        match landing {
            Some(Landing::Screen(beside, edge)) => layer.mark(beside, edge, ui::ACCENT).into(),
            _ => layer.into(),
        }
    }

    /// The user pressed the right mouse button on the terminal of a tab.
    fn open_menu(&mut self, id: NodeId, position: Point) {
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
    fn open_tree_menu(&mut self, tab: Option<NodeId>, position: Point) {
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
    fn sleep_of(&self, id: NodeId) -> menu::Sleep {
        match self.tabs.get(&id) {
            Some(tab) if tab.is_asleep() => menu::Sleep::Asleep,
            Some(tab) if tab.resumable().is_some() => menu::Sleep::Can,
            Some(tab) if tab.state == NodeState::Running && tab.agents.any() => menu::Sleep::Busy,
            _ => menu::Sleep::Never,
        }
    }

    fn copy(&self) -> Task<Message> {
        self.active
            .and_then(|id| self.tabs.get(&id))
            .and_then(Tab::copy_text)
            .map_or_else(Task::none, iced::clipboard::write)
    }

    fn paste(&mut self, text: Option<String>) {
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
    fn open_file(&self, id: NodeId, text: &str) {
        if let Some(url) = self.file_url(id, text) {
            let _ = open::that_detached(url);
        }
    }

    /// A program prints a path from its own directory: the one of Claude,
    /// or the one of the shell.
    fn file_url(&self, id: NodeId, text: &str) -> Option<String> {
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
    fn drop_file(&mut self, path: &Path) {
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

/// A file that the user dropped on the window.
fn file_drops(event: iced::Event, _status: event::Status, _window: window::Id) -> Option<Message> {
    match event {
        iced::Event::Window(window::Event::FileDropped(path)) => Some(Message::FileDropped(path)),
        _ => None,
    }
}

/// The Escape key closes the settings page.
fn settings_events(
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
fn cancel_events(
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
fn drag_events(event: iced::Event, _status: event::Status, _window: window::Id) -> Option<Message> {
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
fn menu_events(event: iced::Event, _status: event::Status, _window: window::Id) -> Option<Message> {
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
