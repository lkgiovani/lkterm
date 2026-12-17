//! `lk`: controls the lkterm tab tree from inside a tab.
//!
//! lkterm sets `LKTERM_SOCKET` and `LKTERM_ID` in every tab. This command
//! reads them, so `lk spawn` opens a child of the tab it runs in.

use std::process::ExitCode;
use std::time::{Duration, Instant};

use clap::{Args, Parser, Subcommand};
use lkterm_ipc::{ENV_NODE, ENV_SOCKET, NodeId, NodeInfo, NodeState, Request, Response, Spawn};

/// Exit code of `lk wait` when the time limit ends first. Same as `timeout(1)`.
const EXIT_TIMEOUT: u8 = 124;

#[derive(Parser)]
#[command(
    name = "lk",
    version,
    about = "Controls the lkterm tab tree from inside a tab",
    after_help = "Example:\n  id=$(lk spawn --title tests -- cargo test)\n  lk wait $id\n  lk read $id --lines 40\n  lk close $id"
)]
struct Cli {
    /// Socket of the lkterm window. Default: the LKTERM_SOCKET variable.
    #[arg(long, global = true)]
    socket: Option<String>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Open a new tab as a child of this tab. Prints the id of the new tab.
    Spawn(SpawnArgs),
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
    /// Print the id of this tab.
    Id,
    /// List the profiles a tab can start with, for example PowerShell and
    /// the WSL distributions.
    Profiles,
}

#[derive(Args)]
struct SpawnArgs {
    /// Title in the tab tree.
    #[arg(long)]
    title: Option<String>,
    /// Profile of the new tab, see `lk profiles`. Default: the profile of
    /// the parent tab.
    #[arg(long)]
    profile: Option<String>,
    /// Start directory. Default: the current directory.
    #[arg(long)]
    cwd: Option<String>,
    /// Parent tab. Default: this tab.
    #[arg(long, conflicts_with = "root")]
    parent: Option<NodeId>,
    /// Open the tab at the top level, without a parent.
    #[arg(long)]
    root: bool,
    /// Show the new tab at once. Default: it opens in the background.
    #[arg(long)]
    focus: bool,
    /// Program and arguments. Default: the shell of the profile.
    #[arg(last = true)]
    command: Vec<String>,
}

#[derive(Args)]
struct WaitArgs {
    id: NodeId,
    /// Also stop when the tab printed nothing for this number of seconds.
    #[arg(long, value_name = "SECONDS")]
    idle: Option<f64>,
    /// Stop after this number of seconds. The exit code is then 124.
    #[arg(long, value_name = "SECONDS")]
    timeout: Option<f64>,
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    match run(cli) {
        Ok(code) => code,
        Err(message) => {
            eprintln!("lk: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<ExitCode, String> {
    if let Command::Id = cli.command {
        println!("{}", own_id()?);
        return Ok(ExitCode::SUCCESS);
    }

    let socket = match cli.socket {
        Some(socket) => socket,
        None => std::env::var(ENV_SOCKET)
            .map_err(|_| format!("not inside lkterm: {ENV_SOCKET} is not set"))?,
    };
    let ask = |request: Request| -> Result<Response, String> {
        match lkterm_ipc::request(&socket, &request) {
            Ok(Response::Error { message }) => Err(message),
            Ok(response) => Ok(response),
            Err(error) => Err(format!("cannot reach lkterm at '{socket}': {error}")),
        }
    };

    match cli.command {
        Command::Spawn(args) => {
            let parent = match (args.root, args.parent) {
                (true, _) => None,
                (false, Some(parent)) => Some(parent),
                (false, None) => Some(own_id()?),
            };
            let cwd = args.cwd.or_else(|| {
                let dir = std::env::current_dir().ok()?;
                Some(dir.to_string_lossy().into_owned())
            });
            let response = ask(Request::Spawn(Spawn {
                parent,
                profile: args.profile,
                title: args.title,
                cwd,
                command: args.command,
                focus: args.focus,
                env: Default::default(),
            }))?;
            match response {
                Response::Spawned { id } => println!("{id}"),
                other => return Err(unexpected(&other)),
            }
        }
        Command::List { json } => match ask(Request::List)? {
            Response::Nodes { nodes } if json => {
                let text = serde_json_line(&nodes)?;
                println!("{text}");
            }
            Response::Nodes { nodes } => {
                for node in &nodes {
                    println!("{}", describe(node));
                }
            }
            other => return Err(unexpected(&other)),
        },
        Command::Read { id, lines, all } => {
            let lines = if all { None } else { Some(lines) };
            match ask(Request::Read { id, lines })? {
                Response::Text { text } => println!("{text}"),
                other => return Err(unexpected(&other)),
            }
        }
        Command::Send { id, enter, text } => {
            let mut text = text.join(" ");
            if enter {
                text.push('\r');
            }
            if text.is_empty() {
                return Err("nothing to send: give a text or --enter".to_string());
            }
            ask(Request::Send { id, text })?;
        }
        Command::Wait(args) => return wait(&ask, &args),
        Command::Close { id } => {
            ask(Request::Close { id })?;
        }
        Command::Focus { id } => {
            ask(Request::Focus { id })?;
        }
        Command::Title { title, id } => {
            let id = match id {
                Some(id) => id,
                None => own_id()?,
            };
            ask(Request::Title { id, title })?;
        }
        Command::Profiles => match ask(Request::Profiles)? {
            Response::Profiles { profiles } => {
                for profile in &profiles {
                    println!("{profile}");
                }
            }
            other => return Err(unexpected(&other)),
        },
        Command::Id => unreachable!("handled before the socket lookup"),
    }

    Ok(ExitCode::SUCCESS)
}

fn wait(
    ask: &dyn Fn(Request) -> Result<Response, String>,
    args: &WaitArgs,
) -> Result<ExitCode, String> {
    const POLL: Duration = Duration::from_millis(200);
    let started = Instant::now();

    loop {
        let node = match ask(Request::Status { id: args.id })? {
            Response::Node { node } => node,
            other => return Err(unexpected(&other)),
        };

        if let NodeState::Exited { code } = node.state {
            match code {
                Some(code) => println!("exited {code}"),
                None => println!("exited"),
            }
            return Ok(ExitCode::SUCCESS);
        }
        if let Some(idle) = args.idle
            && node.idle_ms as f64 >= idle * 1000.0
        {
            println!("idle {}s", node.idle_ms / 1000);
            return Ok(ExitCode::SUCCESS);
        }
        if let Some(timeout) = args.timeout
            && started.elapsed().as_secs_f64() >= timeout
        {
            println!("timeout");
            return Ok(ExitCode::from(EXIT_TIMEOUT));
        }

        std::thread::sleep(POLL);
    }
}

fn own_id() -> Result<NodeId, String> {
    let value =
        std::env::var(ENV_NODE).map_err(|_| format!("not inside lkterm: {ENV_NODE} is not set"))?;

    value
        .parse()
        .map_err(|_| format!("{ENV_NODE} is not a tab id: '{value}'"))
}

/// One line of `lk list`: indentation shows the depth, `*` the tab on screen.
fn describe(node: &NodeInfo) -> String {
    let state = match node.state {
        NodeState::Running => format!("running, idle {}s", node.idle_ms / 1000),
        NodeState::Exited { code: Some(code) } => format!("exited {code}"),
        NodeState::Exited { code: None } => "exited".to_string(),
    };
    let focus = if node.focused { " *" } else { "" };

    format!(
        "{}{} {} [{}]{}",
        "  ".repeat(node.depth),
        node.id,
        node.title,
        state,
        focus
    )
}

fn serde_json_line(nodes: &[NodeInfo]) -> Result<String, String> {
    serde_json::to_string(nodes).map_err(|error| error.to_string())
}

fn unexpected(response: &Response) -> String {
    format!("unexpected answer from lkterm: {response:?}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(depth: usize, state: NodeState, focused: bool) -> NodeInfo {
        NodeInfo {
            id: 7,
            parent: None,
            depth,
            title: "build".to_string(),
            profile: "PowerShell".to_string(),
            state,
            idle_ms: 12_400,
            focused,
        }
    }

    #[test]
    fn describe_shows_depth_state_and_focus() {
        assert_eq!(
            describe(&node(0, NodeState::Running, true)),
            "7 build [running, idle 12s] *"
        );
        assert_eq!(
            describe(&node(2, NodeState::Exited { code: Some(1) }, false)),
            "    7 build [exited 1]"
        );
    }

    #[test]
    fn spawn_takes_the_command_after_two_dashes() {
        let cli = Cli::parse_from([
            "lk", "spawn", "--title", "t", "--", "cargo", "test", "--all",
        ]);
        let Command::Spawn(args) = cli.command else {
            panic!("expected spawn");
        };

        assert_eq!(args.title.as_deref(), Some("t"));
        assert_eq!(args.command, ["cargo", "test", "--all"]);
    }

    #[test]
    fn cli_definition_is_valid() {
        use clap::CommandFactory;
        Cli::command().debug_assert();
    }
}
