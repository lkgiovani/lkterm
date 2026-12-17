//! `lk`: controls the lkterm tab tree from inside a tab.
//!
//! lkterm sets `LKTERM_SOCKET` and `LKTERM_ID` in every tab. This command
//! reads them, so `lk spawn` opens a child of the tab it runs in.

mod answer;
mod hook;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use clap::{Args, Parser, Subcommand, ValueEnum};
use lkterm_ipc::{
    ENV_CALLER_PATH, ENV_CLAUDE_ACCOUNT, ENV_NODE, ENV_SOCKET, NodeId, NodeInfo, NodeState,
    Position, Request, Response, Side, Spawn,
};

use answer::Seen;
use lkterm_ipc::config::{self, Config};

/// Exit code of `lk wait` and `lk ask` when the time limit ends first. Same
/// as `timeout(1)`.
const EXIT_TIMEOUT: u8 = 124;
/// Time between two looks at a tab.
const POLL: Duration = Duration::from_millis(200);
/// One request to the window.
type Ask<'a> = &'a dyn Fn(Request) -> Result<Response, String>;

#[derive(Parser)]
#[command(
    name = "lk",
    version,
    about = "Controls the lkterm tab tree from inside a tab",
    after_help = "Example:\n  id=$(lk spawn --title tests -- cargo test)\n  lk wait $id\n  lk read $id --lines 40\n  lk close $id\n\nA child tab with Claude Code in it:\n  id=$(lk claude --split right \"run the tests and fix what fails\")\n  lk ask $id                 # waits, then prints what is new\n  lk ask $id \"now commit\"    # types, waits, prints the answer"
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
struct SpawnArgs {
    #[command(flatten)]
    place: Place,
    /// Program and arguments. Default: the shell of the profile.
    #[arg(last = true)]
    command: Vec<String>,
}

#[derive(Args)]
struct ClaudeArgs {
    /// Account of Claude Code: a name from the configuration file. Default:
    /// the account of the Claude that runs this command.
    #[arg(long)]
    account: Option<String>,
    #[command(flatten)]
    place: Place,
    /// The first message for the new Claude. Several words are joined with
    /// spaces.
    prompt: Vec<String>,
    /// More arguments for the program, after `--`.
    #[arg(last = true)]
    args: Vec<String>,
}

#[derive(Args)]
struct AskArgs {
    id: NodeId,
    /// The tab is quiet when it printed nothing for this number of seconds.
    #[arg(long, value_name = "SECONDS", default_value_t = 3.0)]
    idle: f64,
    /// Stop after this number of seconds. The exit code is then 124.
    #[arg(long, value_name = "SECONDS", default_value_t = 100.0)]
    timeout: f64,
    /// Print at most this number of lines, counted from the end.
    #[arg(long, default_value_t = 40)]
    lines: usize,
    /// The text to type. Several words are joined with spaces.
    text: Vec<String>,
}

/// Where `lk move` puts the tab: one of these, and only one.
#[derive(Args)]
#[group(required = true, multiple = false)]
struct Destination {
    /// Below this tab, after its other children.
    #[arg(long, value_name = "ID")]
    parent: Option<NodeId>,
    /// At the top level, after the tabs that are there.
    #[arg(long)]
    root: bool,
    /// Right before this tab, below the same parent.
    #[arg(long, value_name = "ID")]
    before: Option<NodeId>,
    /// Right after this tab, below the same parent.
    #[arg(long, value_name = "ID")]
    after: Option<NodeId>,
}

impl Destination {
    fn position(&self) -> Position {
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
struct Place {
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
    /// Put the new tab on screen together with its parent, on this side of
    /// it. The user then sees the two at the same time.
    #[arg(long, value_enum, value_name = "SIDE", conflicts_with = "root")]
    split: Option<SplitSide>,
}

/// The side of the parent tab where the new tab goes on screen.
#[derive(Clone, Copy, ValueEnum)]
enum SplitSide {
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
    fn spawn(self, command: Vec<String>, env: BTreeMap<String, String>) -> Result<Spawn, String> {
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
    if let Command::Hook = cli.command {
        hook::run(cli.socket.or_else(|| var(ENV_SOCKET)), own_id().ok());
        return Ok(ExitCode::SUCCESS);
    }

    let socket = match cli.socket {
        Some(socket) => socket,
        None => var(ENV_SOCKET).ok_or(format!("not inside lkterm: {ENV_SOCKET} is not set"))?,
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
            let spawn = args.place.spawn(args.command, caller_env())?;
            println!("{}", spawned(&ask, spawn)?);
        }
        Command::Claude(args) => {
            let config = Config::load()?;
            let (command, account) = claude_command(
                &config.claude,
                args.account.as_deref(),
                var(ENV_CLAUDE_ACCOUNT),
                &args.prompt,
                &args.args,
            )?;
            let mut env = caller_env();
            env.extend(account);
            let spawn = args.place.spawn(command, env)?;
            println!("{}", spawned(&ask, spawn)?);
        }
        Command::Ask(args) => return ask_tab(&ask, &seen_path(&socket, args.id), &args),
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
            let _ = std::fs::remove_file(seen_path(&socket, id));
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
        Command::Move { id, to } => {
            ask(Request::Move {
                id,
                to: to.position(),
            })?;
        }
        Command::Profiles => match ask(Request::Profiles)? {
            Response::Profiles { profiles } => {
                for profile in &profiles {
                    println!("{profile}");
                }
            }
            other => return Err(unexpected(&other)),
        },
        Command::Sleep { id, branch } => {
            ask(Request::Sleep { id, branch })?;
        }
        Command::Wake { id } => {
            ask(Request::Wake { id })?;
        }
        Command::Id | Command::Hook => unreachable!("handled before the socket lookup"),
    }

    Ok(ExitCode::SUCCESS)
}

/// Opens the tab and gives its id.
fn spawned(ask: Ask, spawn: Spawn) -> Result<NodeId, String> {
    match ask(Request::Spawn(spawn))? {
        Response::Spawned { id } => Ok(id),
        other => Err(unexpected(&other)),
    }
}

fn status(ask: Ask, id: NodeId) -> Result<NodeInfo, String> {
    match ask(Request::Status { id })? {
        Response::Node { node } => Ok(node),
        other => Err(unexpected(&other)),
    }
}

/// The whole text of a tab.
fn read(ask: Ask, id: NodeId) -> Result<String, String> {
    match ask(Request::Read { id, lines: None })? {
        Response::Text { text } => Ok(text),
        other => Err(unexpected(&other)),
    }
}

/// The program and the variables for `lk claude`.
///
/// `--account` takes the variables of that account from the configuration
/// file. Without it, the new Claude gets the account of the caller:
/// `caller_account` is the `CLAUDE_CONFIG_DIR` of the caller, if it has one.
fn claude_command(
    config: &config::Claude,
    account: Option<&str>,
    caller_account: Option<String>,
    prompt: &[String],
    args: &[String],
) -> Result<(Vec<String>, BTreeMap<String, String>), String> {
    let env = match account {
        Some(name) => config.accounts.get(name).cloned().ok_or_else(|| {
            let names: Vec<&str> = config.accounts.keys().map(String::as_str).collect();
            if names.is_empty() {
                format!("account '{name}' does not exist: the configuration file has no accounts")
            } else {
                format!(
                    "account '{name}' does not exist. Accounts: {}",
                    names.join(", ")
                )
            }
        })?,
        None => caller_account
            .map(|directory| BTreeMap::from([(ENV_CLAUDE_ACCOUNT.to_string(), directory)]))
            .unwrap_or_default(),
    };

    let mut command = config.command.clone();
    command.extend(args.iter().cloned());
    if !prompt.is_empty() {
        command.push(prompt.join(" "));
    }

    Ok((command, env))
}

/// `lk ask`: type, wait until the tab is quiet, print what is new.
fn ask_tab(ask: Ask, seen_file: &std::path::Path, args: &AskArgs) -> Result<ExitCode, String> {
    let id = args.id;
    let text = args.text.join(" ");
    let typed = (!text.is_empty()).then_some(text.as_str());

    let seen = match typed {
        Some(text) => {
            let before = read(ask, id)?;
            ask(Request::Send {
                id,
                text: text.to_string(),
            })?;
            // A program that reads keys can take a text with Enter at its end
            // for a paste, and keep the Enter as a line break. So press
            // Enter a moment later.
            std::thread::sleep(Duration::from_millis(150));
            ask(Request::Send {
                id,
                text: "\r".to_string(),
            })?;
            Some(Seen::of(&before))
        }
        None => Seen::load(seen_file),
    };
    // Nobody looked at this tab yet. Its program may still be starting, so
    // an empty and quiet tab is not the end.
    let first_look = seen.is_none();
    let seen = seen.unwrap_or_default();

    let started = Instant::now();
    let (screen, timed_out) = loop {
        let node = status(ask, id)?;
        let ended = matches!(node.state, NodeState::Exited { .. });
        if ended || node.idle_ms as f64 >= args.idle * 1000.0 {
            let screen = read(ask, id)?;
            let has_news = !answer::new_lines(&seen, &screen, typed).is_empty();
            let waits_for_news = typed.is_some() || first_look;
            if ended || has_news || !waits_for_news {
                break (screen, false);
            }
        }
        if started.elapsed().as_secs_f64() >= args.timeout {
            break (read(ask, id)?, true);
        }

        std::thread::sleep(POLL);
    };

    let new = answer::new_lines(&seen, &screen, typed);
    let (skipped, shown) = answer::last(&new, args.lines);
    if skipped > 0 {
        println!("(+{skipped} lines above: lk read {id} --all)");
    }
    for line in shown {
        println!("{line}");
    }
    Seen::of(&screen).save(seen_file);

    if timed_out {
        eprintln!("lk: tab {id} is not quiet yet. Run `lk ask {id}` again for the rest.");
        return Ok(ExitCode::from(EXIT_TIMEOUT));
    }
    if new.is_empty() {
        eprintln!("lk: nothing new in tab {id}");
    }

    Ok(ExitCode::SUCCESS)
}

/// Where `lk ask` keeps what it saw in a tab of this window.
fn seen_path(socket: &str, id: NodeId) -> PathBuf {
    let window: String = socket
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();

    std::env::temp_dir().join(format!("{window}-tab-{id}.seen"))
}

/// The variables of the caller that the program of a new tab gets too.
fn caller_env() -> BTreeMap<String, String> {
    var(ENV_CALLER_PATH)
        .map(|path| BTreeMap::from([(ENV_CALLER_PATH.to_string(), path)]))
        .unwrap_or_default()
}

/// A variable of the environment. `None`: it is not set, or it is empty.
fn var(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

fn wait(ask: Ask, args: &WaitArgs) -> Result<ExitCode, String> {
    let started = Instant::now();

    loop {
        let node = status(ask, args.id)?;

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
    let value = var(ENV_NODE).ok_or(format!("not inside lkterm: {ENV_NODE} is not set"))?;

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
        NodeState::Sleeping => "sleeping".to_string(),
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

        assert_eq!(args.place.title.as_deref(), Some("t"));
        assert_eq!(args.command, ["cargo", "test", "--all"]);
    }

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    fn accounts() -> config::Claude {
        let work = BTreeMap::from([(
            "CLAUDE_CONFIG_DIR".to_string(),
            "/home/me/.claude-work".to_string(),
        )]);

        config::Claude {
            command: strings(&["claude"]),
            accounts: BTreeMap::from([
                ("home".to_string(), BTreeMap::new()),
                ("work".to_string(), work),
            ]),
        }
    }

    #[test]
    fn claude_takes_the_prompt_and_then_the_arguments_after_two_dashes() {
        let cli = Cli::parse_from([
            "lk",
            "claude",
            "--account",
            "work",
            "run",
            "the tests",
            "--",
            "--model",
            "opus",
        ]);
        let Command::Claude(args) = cli.command else {
            panic!("expected claude");
        };

        assert_eq!(args.account.as_deref(), Some("work"));
        assert_eq!(args.prompt, ["run", "the tests"]);
        assert_eq!(args.args, ["--model", "opus"]);
    }

    #[test]
    fn the_new_claude_gets_the_account_of_the_caller() {
        let caller = Some("/home/me/.claude-work".to_string());
        let (command, env) =
            claude_command(&accounts(), None, caller, &strings(&["fix", "it"]), &[]).unwrap();

        assert_eq!(command, ["claude", "fix it"]);
        assert_eq!(env["CLAUDE_CONFIG_DIR"], "/home/me/.claude-work");
    }

    #[test]
    fn a_caller_without_an_account_gives_none() {
        let (command, env) = claude_command(&accounts(), None, None, &[], &[]).unwrap();

        assert_eq!(command, ["claude"]);
        assert!(env.is_empty());
    }

    #[test]
    fn a_named_account_wins_over_the_account_of_the_caller() {
        let caller = Some("/home/me/.claude-work".to_string());
        let (_, home) = claude_command(&accounts(), Some("home"), caller, &[], &[]).unwrap();
        let (_, work) = claude_command(&accounts(), Some("work"), None, &[], &[]).unwrap();

        assert!(home.is_empty());
        assert_eq!(work["CLAUDE_CONFIG_DIR"], "/home/me/.claude-work");
    }

    #[test]
    fn an_unknown_account_names_the_ones_that_exist() {
        let error = claude_command(&accounts(), Some("casa"), None, &[], &[]).unwrap_err();

        assert_eq!(error, "account 'casa' does not exist. Accounts: home, work");
    }

    #[test]
    fn the_arguments_go_before_the_prompt() {
        let (command, _) = claude_command(
            &accounts(),
            None,
            None,
            &strings(&["hello"]),
            &strings(&["--model", "opus"]),
        )
        .unwrap();

        assert_eq!(command, ["claude", "--model", "opus", "hello"]);
    }

    #[test]
    fn move_needs_one_place_and_only_one() {
        let place = |args: &[&str]| {
            let cli = Cli::parse_from([&["lk", "move", "4"], args].concat());
            match cli.command {
                Command::Move { id: 4, to } => to.position(),
                _ => panic!("expected move"),
            }
        };
        assert_eq!(place(&["--parent", "2"]), Position::Parent(2));
        assert_eq!(place(&["--root"]), Position::Root);
        assert_eq!(place(&["--before", "2"]), Position::Before(2));
        assert_eq!(place(&["--after", "2"]), Position::After(2));

        assert!(Cli::try_parse_from(["lk", "move", "4"]).is_err());
        assert!(Cli::try_parse_from(["lk", "move", "4", "--root", "--parent", "2"]).is_err());
        assert!(Cli::try_parse_from(["lk", "move", "4", "--before", "2", "--after", "3"]).is_err());
    }

    #[test]
    fn a_new_tab_can_share_the_screen_with_its_parent() {
        let cli = Cli::parse_from(["lk", "spawn", "--parent", "3", "--split", "below"]);
        let Command::Spawn(args) = cli.command else {
            panic!("expected spawn");
        };
        let spawn = args.place.spawn(Vec::new(), BTreeMap::new()).unwrap();
        assert_eq!((spawn.parent, spawn.split), (Some(3), Some(Side::Below)));

        let cli = Cli::parse_from(["lk", "claude", "--parent", "3", "--split", "right", "go"]);
        let Command::Claude(args) = cli.command else {
            panic!("expected claude");
        };
        assert!(matches!(args.place.split, Some(SplitSide::Right)));

        for (name, side) in [("left", Side::Left), ("above", Side::Above)] {
            let cli = Cli::parse_from(["lk", "spawn", "--split", name]);
            let Command::Spawn(args) = cli.command else {
                panic!("expected spawn");
            };
            assert_eq!(args.place.split.map(Side::from), Some(side));
        }

        // A tab at the top level has no parent to share the screen with.
        assert!(Cli::try_parse_from(["lk", "spawn", "--root", "--split", "right"]).is_err());
        assert!(Cli::try_parse_from(["lk", "spawn", "--split", "middle"]).is_err());
    }

    #[test]
    fn ask_takes_a_tab_and_an_optional_text() {
        let cli = Cli::parse_from(["lk", "ask", "8", "is", "it", "done?"]);
        let Command::Ask(args) = cli.command else {
            panic!("expected ask");
        };
        assert_eq!((args.id, args.text.join(" ").as_str()), (8, "is it done?"));
        assert_eq!((args.idle, args.timeout, args.lines), (3.0, 100.0, 40));

        let cli = Cli::parse_from(["lk", "ask", "8"]);
        let Command::Ask(args) = cli.command else {
            panic!("expected ask");
        };
        assert!(args.text.is_empty());
    }

    #[test]
    fn the_seen_file_has_the_window_and_the_tab_in_its_name() {
        let path = seen_path("lkterm-123", 8);

        assert_eq!(path.file_name().unwrap(), "lkterm-123-tab-8.seen");
        assert_eq!(
            seen_path(r"..\x/lkterm", 1).file_name().unwrap(),
            "xlkterm-tab-1.seen"
        );
    }

    #[test]
    fn cli_definition_is_valid() {
        use clap::CommandFactory;
        Cli::command().debug_assert();
    }
}
