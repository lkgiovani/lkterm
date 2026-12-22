//! What can happen in the window.

use std::path::PathBuf;

use iced::widget::pane_grid;
use iced::{Point, window};

use crate::app::{palette, remote::Call, search, settings, workspace};
use crate::data::system::prefs::Zoom;
use crate::data::tabs::split::Side;
use crate::data::tabs::tree::NodeId;
use crate::view::menu::{self};
use crate::widget::drag_area::Zone;
use crate::widget::drop_layer::Edge;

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
