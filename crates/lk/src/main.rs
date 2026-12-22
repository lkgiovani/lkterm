//! `lk`: controls the lkterm tab tree from inside a tab.
//!
//! lkterm sets `LKTERM_SOCKET` and `LKTERM_ID` in every tab. This command
//! reads them, so `lk spawn` opens a child of the tab it runs in.

mod answer;
mod ask;
mod claude;
mod cli;
mod hook;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::process::ExitCode;

use clap::Parser;
use lkterm_ipc::config::Config;
use lkterm_ipc::{
    ENV_CALLER_PATH, ENV_CLAUDE_ACCOUNT, ENV_NODE, ENV_SOCKET, NodeId, NodeInfo, NodeState,
    Request, Response, Spawn,
};

use ask::{ask_tab, seen_path, wait};
use claude::claude_command;
use cli::{Cli, Command};

/// One request to the window.
type Ask<'a> = &'a dyn Fn(Request) -> Result<Response, String>;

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
