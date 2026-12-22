//! The command line of `lk`.

use std::collections::BTreeMap;

use clap::{Args, Parser, Subcommand, ValueEnum};
use lkterm_ipc::{NodeId, Position, Side, Spawn};

use crate::own_id;

#[derive(Parser)]
#[command(
    name = "lk",
    version,
    about = "Controls the lkterm tab tree from inside a tab",
    after_help = "Example:\n  id=$(lk spawn --title tests -- cargo test)\n  lk wait $id\n  lk read $id --lines 40\n  lk close $id\n\nA child tab with Claude Code in it:\n  id=$(lk claude --split right \"run the tests and fix what fails\")\n  lk ask $id                 # waits, then prints what is new\n  lk ask $id \"now commit\"    # types, waits, prints the answer"
)]
pub struct Cli {
    /// Socket of the lkterm window. Default: the LKTERM_SOCKET variable.
    #[arg(long, global = true)]
    pub socket: Option<String>,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// Open a new tab as a child of this tab. Prints the id of the new tab.
    Spawn(SpawnArgs),
    /// Open a child tab with Claude Code in it. Prints the id of the new tab.
    Claude(ClaudeArgs),
    /// Type a text into a tab, wait until the tab is quiet, and print only
    /// what is new. Without a text: wait, and print what is new since the
    /// last `lk ask` on that tab.
    Ask(AskArgs),
    /// Show the tab tree.
    List {
        /// Print JSON.
        #[arg(long)]
        json: bool,
    },
    /// Print the text of a tab.
    Read {
        id: NodeId,
        /// Number of lines, counted from the end.
        #[arg(long, default_value_t = 100, conflicts_with = "all")]
        lines: usize,
        /// Print the full scrollback.
        #[arg(long)]
        all: bool,
    },
    /// Type text into a tab.
    Send {
        id: NodeId,
        /// Press Enter after the text.
        #[arg(long)]
        enter: bool,
        /// The text. Several words are joined with spaces.
        text: Vec<String>,
    },
    /// Wait until the program of a tab ends, or until the tab is quiet.
    Wait(WaitArgs),
    /// Close a tab and all tabs below it.
    Close { id: NodeId },
    /// Show a tab in the window.
    Focus { id: NodeId },
    /// Set the title of a tab. Default: this tab.
    Title {
        title: String,
        #[arg(long)]
        id: Option<NodeId>,
    },
    /// Put a tab, with the tabs below it, at another place of the tree.
    Move {
        id: NodeId,
        #[command(flatten)]
        to: Destination,
    },
    /// Print the id of this tab.
    Id,
    /// List the profiles a tab can start with, for example PowerShell and
    /// the WSL distributions.
    Profiles,
    /// End the Claude of a tab to free its memory. The tab keeps its text.
    /// It starts the same conversation again when the user opens it, or
    /// with `lk wake`.
    Sleep {
        id: NodeId,
        /// The tabs below it sleep too.
        #[arg(long)]
        branch: bool,
    },
    /// Start the Claude conversation of a sleeping tab again.
    Wake { id: NodeId },
    /// For the hooks of Claude Code: reads the input of the hook and tells
    /// lkterm what the Claude of this tab does. It prints nothing, and it
    /// never fails.
    Hook,
}

#[derive(Args)]
pub struct SpawnArgs {
    #[command(flatten)]
    pub place: Place,
    /// Program and arguments. Default: the shell of the profile.
    #[arg(last = true)]
    pub command: Vec<String>,
}

#[derive(Args)]
pub struct ClaudeArgs {
    /// Account of Claude Code: a name from the configuration file. Default:
    /// the account of the Claude that runs this command.
    #[arg(long)]
    pub account: Option<String>,
    #[command(flatten)]
    pub place: Place,
    /// The first message for the new Claude. Several words are joined with
    /// spaces.
    pub prompt: Vec<String>,
    /// More arguments for the program, after `--`.
    #[arg(last = true)]
    pub args: Vec<String>,
}

#[derive(Args)]
pub struct AskArgs {
    pub id: NodeId,
    /// The tab is quiet when it printed nothing for this number of seconds.
    #[arg(long, value_name = "SECONDS", default_value_t = 3.0)]
    pub idle: f64,
    /// Stop after this number of seconds. The exit code is then 124.
    #[arg(long, value_name = "SECONDS", default_value_t = 100.0)]
    pub timeout: f64,
    /// Print at most this number of lines, counted from the end.
    #[arg(long, default_value_t = 40)]
    pub lines: usize,
    /// The text to type. Several words are joined with spaces.
    pub text: Vec<String>,
}

/// Where `lk move` puts the tab: one of these, and only one.
#[derive(Args)]
#[group(required = true, multiple = false)]
pub struct Destination {
    /// Below this tab, after its other children.
    #[arg(long, value_name = "ID")]
    pub parent: Option<NodeId>,
    /// At the top level, after the tabs that are there.
    #[arg(long)]
    pub root: bool,
    /// Right before this tab, below the same parent.
    #[arg(long, value_name = "ID")]
    pub before: Option<NodeId>,
    /// Right after this tab, below the same parent.
    #[arg(long, value_name = "ID")]
    pub after: Option<NodeId>,
}

impl Destination {
    pub fn position(&self) -> Position {
        match (self.parent, self.before, self.after) {
            (Some(tab), _, _) => Position::Parent(tab),
            (_, Some(tab), _) => Position::Before(tab),
            (_, _, Some(tab)) => Position::After(tab),
            // clap made sure that one of the four is there.
            (None, None, None) => Position::Root,
        }
    }
}

/// Where a new tab goes.
#[derive(Args)]
pub struct Place {
    /// Title in the tab tree.
    #[arg(long)]
    pub title: Option<String>,
    /// Profile of the new tab, see `lk profiles`. Default: the profile of
    /// the parent tab.
    #[arg(long)]
    pub profile: Option<String>,
    /// Start directory. Default: the current directory.
    #[arg(long)]
    pub cwd: Option<String>,
    /// Parent tab. Default: this tab.
    #[arg(long, conflicts_with = "root")]
    pub parent: Option<NodeId>,
    /// Open the tab at the top level, without a parent.
    #[arg(long)]
    pub root: bool,
    /// Show the new tab at once. Default: it opens in the background.
    #[arg(long)]
    pub focus: bool,
    /// Put the new tab on screen together with its parent, on this side of
    /// it. The user then sees the two at the same time.
    #[arg(long, value_enum, value_name = "SIDE", conflicts_with = "root")]
    pub split: Option<SplitSide>,
}

/// The side of the parent tab where the new tab goes on screen.
#[derive(Clone, Copy, ValueEnum)]
pub enum SplitSide {
    Right,
    Below,
    Left,
    Above,
}

impl From<SplitSide> for Side {
    fn from(side: SplitSide) -> Self {
        match side {
            SplitSide::Right => Side::Right,
            SplitSide::Below => Side::Below,
            SplitSide::Left => Side::Left,
            SplitSide::Above => Side::Above,
        }
    }
}

impl Place {
    /// The request for a tab at this place, with `command` in it.
    pub fn spawn(
        self,
        command: Vec<String>,
        env: BTreeMap<String, String>,
    ) -> Result<Spawn, String> {
        let parent = match (self.root, self.parent) {
            (true, _) => None,
            (false, Some(parent)) => Some(parent),
            (false, None) => Some(own_id()?),
        };
        let cwd = self.cwd.or_else(|| {
            let dir = std::env::current_dir().ok()?;
            Some(dir.to_string_lossy().into_owned())
        });

        Ok(Spawn {
            parent,
            profile: self.profile,
            title: self.title,
            cwd,
            command,
            focus: self.focus,
            env,
            split: self.split.map(Side::from),
        })
    }
}

#[derive(Args)]
pub struct WaitArgs {
    pub id: NodeId,
    /// Also stop when the tab printed nothing for this number of seconds.
    #[arg(long, value_name = "SECONDS")]
    pub idle: Option<f64>,
    /// Stop after this number of seconds. The exit code is then 124.
    #[arg(long, value_name = "SECONDS")]
    pub timeout: Option<f64>,
}
