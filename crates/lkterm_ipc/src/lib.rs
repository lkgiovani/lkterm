//! Protocol between the lkterm window (server) and the `lk` command (client).
//!
//! The window listens on a local socket: a named pipe on Windows, an abstract
//! Unix socket on Linux. One connection carries one request and one response.
//! Each of them is one line of JSON.

pub mod config;

use std::collections::BTreeMap;
use std::io::{self, BufRead, BufReader, Write};
use std::sync::Arc;

use interprocess::local_socket::prelude::*;
use interprocess::local_socket::{GenericNamespaced, ListenerOptions, Stream};
use serde::{Deserialize, Serialize};

/// Environment variable with the socket name. The window sets it in every tab.
pub const ENV_SOCKET: &str = "LKTERM_SOCKET";
/// Environment variable with the id of the tab a program runs in.
pub const ENV_NODE: &str = "LKTERM_ID";
/// Environment variable with the `PATH` of the Linux shell that called
/// `lk`. A program that `lk` starts in a tab of WSL is found with it.
pub const ENV_CALLER_PATH: &str = "LKTERM_PATH";
/// Environment variable that names the account of Claude Code. `lk claude`
/// gives the new Claude the account of the one that called it.
pub const ENV_CLAUDE_ACCOUNT: &str = "CLAUDE_CONFIG_DIR";

pub type NodeId = u64;

/// The socket name of the lkterm window with this process id.
pub fn socket_name(pid: u32) -> String {
    format!("lkterm-{pid}")
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum Request {
    /// Open a new tab.
    Spawn(Spawn),
    /// All tabs, in the order of the tree.
    List,
    /// One tab.
    Status { id: NodeId },
    /// The text of a tab. `lines` keeps only the last lines.
    Read { id: NodeId, lines: Option<usize> },
    /// Type text into a tab.
    Send { id: NodeId, text: String },
    /// Close a tab and all tabs below it.
    Close { id: NodeId },
    /// Show a tab.
    Focus { id: NodeId },
    /// Set the title of a tab.
    Title { id: NodeId, title: String },
    /// Put a tab, with the tabs below it, at another place of the tree.
    Move { id: NodeId, to: Position },
    /// The names of the profiles a tab can start with.
    Profiles,
    /// What Claude Code in a tab did. Its hooks send it with `lk hook`.
    Agent { id: NodeId, report: AgentReport },
    /// End the program of a tab and keep its text. The tab starts its
    /// Claude conversation again when it wakes up. `branch`: the tabs
    /// below it sleep too.
    Sleep {
        id: NodeId,
        #[serde(default)]
        branch: bool,
    },
    /// Start the Claude conversation of a sleeping tab again.
    Wake { id: NodeId },
    /// The name of the workspace of the window. The answer is a text, empty
    /// when the window has no workspace.
    Workspace,
    /// Bring the window to the front.
    Raise,
}

/// One step of a Claude Code session, from one of its hooks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentReport {
    pub event: AgentEvent,
    /// The id of the conversation. `claude --resume <session>` starts it
    /// again.
    pub session: String,
    /// The directory of the session.
    #[serde(default)]
    pub cwd: Option<String>,
    /// Variables that Claude needs to find the session again, such as its
    /// account (`CLAUDE_CONFIG_DIR`).
    #[serde(default)]
    pub env: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentEvent {
    /// The session started, or started again: it waits for the user.
    Started,
    /// The user sent a prompt. Claude works on it.
    Working,
    /// Claude asks the user for something, such as a permission.
    Waiting,
    /// Claude finished its answer and waits for the user.
    Done,
    /// The session ended.
    Ended,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Spawn {
    /// The tab that owns the new tab. `None`: the new tab is a root.
    pub parent: Option<NodeId>,
    /// Name of the profile, for example `PowerShell` or `Ubuntu`.
    /// `None`: the profile of the parent tab.
    #[serde(default)]
    pub profile: Option<String>,
    pub title: Option<String>,
    /// Start directory. `None`: the home directory.
    pub cwd: Option<String>,
    /// Program and arguments. Empty: the shell of the profile.
    pub command: Vec<String>,
    /// Show the new tab at once.
    pub focus: bool,
    /// More environment variables for the program of the new tab.
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    /// Show the new tab on screen together with its parent, on this side
    /// of it.
    #[serde(default)]
    pub split: Option<Side>,
}

/// Where a tab goes when it shares the screen with another tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Right,
    Below,
    Left,
    Above,
}

/// A place for a tab in the tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Position {
    /// At the top level, after the tabs that are there.
    Root,
    /// Below this tab, after its other children.
    Parent(NodeId),
    /// Right before this tab, below the same parent.
    Before(NodeId),
    /// Right after this tab, below the same parent.
    After(NodeId),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum Response {
    Done,
    Spawned { id: NodeId },
    Nodes { nodes: Vec<NodeInfo> },
    Node { node: NodeInfo },
    Text { text: String },
    Profiles { profiles: Vec<String> },
    Error { message: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NodeInfo {
    pub id: NodeId,
    pub parent: Option<NodeId>,
    /// 0 for a root, 1 for its children, and so on.
    pub depth: usize,
    pub title: String,
    /// Name of the profile the tab started with.
    #[serde(default)]
    pub profile: String,
    pub state: NodeState,
    /// Milliseconds since the tab last printed something.
    pub idle_ms: u64,
    /// The tab is the one on screen.
    pub focused: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum NodeState {
    Running,
    /// The program of the tab ended. The tab stays until someone closes it.
    Exited {
        code: Option<i32>,
    },
    /// The program of the tab was ended to free the memory. The tab keeps
    /// its text, and starts its Claude conversation again when it wakes up.
    Sleeping,
}

/// Sends one request to the window and waits for the response.
pub fn request(socket: &str, request: &Request) -> io::Result<Response> {
    let name = socket.to_ns_name::<GenericNamespaced>()?;
    let mut connection = BufReader::new(Stream::connect(name)?);

    let mut line = serde_json::to_string(request)?;
    line.push('\n');
    connection.get_mut().write_all(line.as_bytes())?;

    let mut answer = String::new();
    connection.read_line(&mut answer)?;
    if answer.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "lkterm closed the connection without an answer",
        ));
    }

    Ok(serde_json::from_str(&answer)?)
}

/// Listens on the socket and answers each request with `handler`.
///
/// It blocks the thread for as long as the socket is open. Each connection
/// gets its own thread, so a client that connects and stays silent does not
/// stop the others.
pub fn serve<H>(socket: &str, handler: H) -> io::Result<()>
where
    H: Fn(Request) -> Response + Send + Sync + 'static,
{
    let name = socket.to_ns_name::<GenericNamespaced>()?;
    let listener = ListenerOptions::new().name(name).create_sync()?;
    let handler = Arc::new(handler);

    for connection in listener.incoming() {
        let Ok(connection) = connection else {
            continue;
        };
        let handler = Arc::clone(&handler);
        std::thread::spawn(move || {
            // A client that fails halfway only loses its own request.
            let _ = answer(connection, handler.as_ref());
        });
    }

    Ok(())
}

fn answer<H>(connection: Stream, handler: &H) -> io::Result<()>
where
    H: Fn(Request) -> Response,
{
    let mut connection = BufReader::new(connection);
    let mut line = String::new();
    connection.read_line(&mut line)?;

    let response = match serde_json::from_str(&line) {
        Ok(request) => handler(request),
        Err(error) => Response::Error {
            message: format!("invalid request: {error}"),
        },
    };

    let mut line = serde_json::to_string(&response)?;
    line.push('\n');
    connection.get_mut().write_all(line.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_is_one_line_of_tagged_json() {
        let request = Request::Read {
            id: 3,
            lines: Some(20),
        };
        let json = serde_json::to_string(&request).unwrap();

        assert_eq!(json, r#"{"cmd":"read","id":3,"lines":20}"#);
        assert_eq!(serde_json::from_str::<Request>(&json).unwrap(), request);
    }

    #[test]
    fn spawn_round_trips() {
        let request = Request::Spawn(Spawn {
            parent: Some(1),
            profile: Some("Ubuntu".to_string()),
            title: Some("tests".to_string()),
            cwd: None,
            command: vec!["cargo".to_string(), "test".to_string()],
            focus: false,
            env: BTreeMap::from([("EDITOR".to_string(), "vi".to_string())]),
            split: Some(Side::Below),
        });
        let json = serde_json::to_string(&request).unwrap();

        assert!(!json.contains('\n'));
        assert_eq!(serde_json::from_str::<Request>(&json).unwrap(), request);
    }

    #[test]
    fn a_spawn_from_an_older_lk_has_no_variables() {
        let json =
            r#"{"cmd":"spawn","parent":1,"title":null,"cwd":null,"command":[],"focus":false}"#;
        let Request::Spawn(spawn) = serde_json::from_str(json).unwrap() else {
            panic!("expected spawn");
        };

        assert!(spawn.env.is_empty());
        assert_eq!(spawn.split, None);
    }

    #[test]
    fn move_names_a_place_in_the_tree() {
        let places = [
            (
                Position::Parent(2),
                r#"{"cmd":"move","id":4,"to":{"parent":2}}"#,
            ),
            (
                Position::Before(2),
                r#"{"cmd":"move","id":4,"to":{"before":2}}"#,
            ),
            (
                Position::After(2),
                r#"{"cmd":"move","id":4,"to":{"after":2}}"#,
            ),
            (Position::Root, r#"{"cmd":"move","id":4,"to":"root"}"#),
        ];
        for (to, json) in places {
            let request = Request::Move { id: 4, to };
            assert_eq!(serde_json::to_string(&request).unwrap(), json);
            assert_eq!(serde_json::from_str::<Request>(json).unwrap(), request);
        }
    }

    #[test]
    fn a_report_of_claude_round_trips() {
        let request = Request::Agent {
            id: 2,
            report: AgentReport {
                event: AgentEvent::Done,
                session: "5f0c".to_string(),
                cwd: Some("/home/me/code".to_string()),
                env: BTreeMap::from([("CLAUDE_CONFIG_DIR".to_string(), "/c".to_string())]),
            },
        };
        let json = serde_json::to_string(&request).unwrap();

        assert!(json.contains(r#""cmd":"agent""#));
        assert!(json.contains(r#""event":"done""#));
        assert_eq!(serde_json::from_str::<Request>(&json).unwrap(), request);
    }

    #[test]
    fn sleep_takes_the_branch_only_when_asked() {
        let json = r#"{"cmd":"sleep","id":3}"#;
        assert_eq!(
            serde_json::from_str::<Request>(json).unwrap(),
            Request::Sleep {
                id: 3,
                branch: false
            }
        );
        let state = serde_json::to_string(&NodeState::Sleeping).unwrap();
        assert_eq!(state, r#"{"kind":"sleeping"}"#);
    }

    #[test]
    fn client_and_server_talk_over_the_socket() {
        let socket = format!("lkterm-test-{}", std::process::id());
        let server_socket = socket.clone();
        std::thread::spawn(move || {
            serve(&server_socket, |request| match request {
                Request::Status { id } => Response::Spawned { id: id + 1 },
                _ => Response::Done,
            })
            .unwrap();
        });

        // The server thread needs a moment to open the socket.
        let mut response = None;
        for _ in 0..50 {
            match request(&socket, &Request::Status { id: 41 }) {
                Ok(answer) => {
                    response = Some(answer);
                    break;
                }
                Err(_) => std::thread::sleep(std::time::Duration::from_millis(20)),
            }
        }

        assert_eq!(response, Some(Response::Spawned { id: 42 }));
        assert_eq!(request(&socket, &Request::List).unwrap(), Response::Done);
    }

    #[test]
    fn server_answers_an_invalid_request_with_an_error() {
        let socket = format!("lkterm-test-invalid-{}", std::process::id());
        let server_socket = socket.clone();
        std::thread::spawn(move || serve(&server_socket, |_| Response::Done).unwrap());

        let name = || socket.as_str().to_ns_name::<GenericNamespaced>().unwrap();
        let mut connection = None;
        for _ in 0..50 {
            match Stream::connect(name()) {
                Ok(stream) => {
                    connection = Some(BufReader::new(stream));
                    break;
                }
                Err(_) => std::thread::sleep(std::time::Duration::from_millis(20)),
            }
        }
        let mut connection = connection.expect("server did not start");
        connection.get_mut().write_all(b"not json\n").unwrap();
        let mut answer = String::new();
        connection.read_line(&mut answer).unwrap();

        let response: Response = serde_json::from_str(&answer).unwrap();
        assert!(matches!(response, Response::Error { .. }));
    }
}
