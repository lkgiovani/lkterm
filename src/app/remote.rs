//! The `lk` command controls the window from outside.
//!
//! A thread listens on the socket. Each request goes to the application as a
//! message, with a channel for the answer. The application answers here too.

use std::sync::mpsc;
use std::time::Duration;

use iced::Task;
use iced::futures::{SinkExt, Stream};
use iced_term::BackendCommand;
use lkterm_ipc::{NodeInfo, NodeState, Request, Response, Spawn};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

use super::{App, Message};
use crate::data::profile;
use crate::data::tree::NodeId;

/// How long the socket thread waits for the application to answer.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(5);

/// One request from `lk`, and where to send its answer.
#[derive(Debug, Clone)]
pub struct Call {
    pub request: Request,
    pub reply: mpsc::Sender<Response>,
}

/// Starts the socket server and yields the requests it receives.
pub fn calls() -> impl Stream<Item = Call> {
    iced::stream::channel(64, async |mut output| {
        let (sender, mut receiver) = unbounded_channel();
        let socket = lkterm_ipc::socket_name(std::process::id());

        let server = std::thread::Builder::new()
            .name("lkterm-ipc".to_string())
            .spawn(move || {
                let served = lkterm_ipc::serve(&socket, move |request| forward(&sender, request));
                if let Err(error) = served {
                    eprintln!("lkterm: the lk command is not available: {error}");
                }
            });
        if server.is_err() {
            return;
        }

        while let Some(call) = receiver.recv().await {
            if output.send(call).await.is_err() {
                break;
            }
        }
    })
}

/// Runs on the socket thread: hands the request to the application and
/// waits for the answer.
fn forward(sender: &UnboundedSender<Call>, request: Request) -> Response {
    let (reply, answer) = mpsc::channel();
    if sender.send(Call { request, reply }).is_err() {
        return failure("lkterm is closing");
    }

    answer
        .recv_timeout(ANSWER_TIMEOUT)
        .unwrap_or_else(|_| failure("lkterm did not answer in time"))
}

fn failure(message: &str) -> Response {
    Response::Error {
        message: message.to_string(),
    }
}

impl App {
    pub(super) fn answer(&mut self, request: Request) -> (Response, Task<Message>) {
        match request {
            Request::Spawn(spawn) => {
                let profile = match self.spawn_profile(&spawn) {
                    Ok(profile) => profile,
                    Err(message) => return (Response::Error { message }, Task::none()),
                };
                let launch = self.profiles[profile]
                    .launch(&spawn.command, spawn.cwd.as_deref())
                    .with_env(spawn.env);
                match self.open(spawn.parent, profile, launch, spawn.title, true) {
                    Ok(id) => {
                        if let (Some(side), Some(parent)) = (spawn.split, spawn.parent) {
                            self.splits.dock(id, parent, side);
                        }
                        // Without a tab on screen the window shows that it
                        // is empty. A tab exists now, so show it.
                        let task = if spawn.focus || self.active.is_none() {
                            self.select(id)
                        } else {
                            // A split changes the widget of the tab on
                            // screen. That tab keeps the keys.
                            self.focus_active()
                        };
                        (Response::Spawned { id }, task)
                    }
                    Err(message) => (Response::Error { message }, Task::none()),
                }
            }
            Request::List => {
                let nodes = self
                    .tree
                    .flatten()
                    .into_iter()
                    .filter_map(|(id, depth)| self.node(id, depth))
                    .collect();
                (Response::Nodes { nodes }, Task::none())
            }
            Request::Status { id } => {
                let depth = self
                    .tree
                    .flatten()
                    .into_iter()
                    .find(|&(node, _)| node == id)
                    .map(|(_, depth)| depth);
                match depth.and_then(|depth| self.node(id, depth)) {
                    Some(node) => (Response::Node { node }, Task::none()),
                    None => (unknown_tab(id), Task::none()),
                }
            }
            Request::Read { id, lines } => match self.tabs.get(&id) {
                Some(tab) => {
                    let text = tab.term.text(lines);
                    (Response::Text { text }, Task::none())
                }
                None => (unknown_tab(id), Task::none()),
            },
            Request::Send { id, text } => match self.tabs.get_mut(&id) {
                Some(tab) if tab.state != NodeState::Running => {
                    let message = format!("the program of tab {id} ended");
                    (Response::Error { message }, Task::none())
                }
                Some(tab) => {
                    let write = BackendCommand::Write(text.into_bytes());
                    tab.term.handle(iced_term::Command::ProxyToBackend(write));
                    (Response::Done, Task::none())
                }
                None => (unknown_tab(id), Task::none()),
            },
            Request::Close { id } => {
                if self.tree.contains(id) {
                    (Response::Done, self.close(id))
                } else {
                    (unknown_tab(id), Task::none())
                }
            }
            Request::Focus { id } => {
                if self.tabs.contains_key(&id) {
                    (Response::Done, self.select(id))
                } else {
                    (unknown_tab(id), Task::none())
                }
            }
            Request::Title { id, title } => match self.tabs.get_mut(&id) {
                Some(tab) => {
                    tab.fixed_title = Some(title);
                    (Response::Done, Task::none())
                }
                None => (unknown_tab(id), Task::none()),
            },
            Request::Move { id, parent } => {
                let missing = [Some(id), parent]
                    .into_iter()
                    .flatten()
                    .find(|tab| !self.tree.contains(*tab));
                match missing {
                    Some(tab) => (unknown_tab(tab), Task::none()),
                    None if parent == Some(id) => {
                        let message = format!("tab {id} cannot be its own parent");
                        (Response::Error { message }, Task::none())
                    }
                    None => (Response::Done, self.move_to(id, parent)),
                }
            }
            Request::Profiles => {
                let profiles = self.profiles.iter().map(|p| p.name.clone()).collect();
                (Response::Profiles { profiles }, Task::none())
            }
        }
    }

    fn node(&self, id: NodeId, depth: usize) -> Option<NodeInfo> {
        let tab = self.tabs.get(&id)?;

        Some(NodeInfo {
            id,
            parent: self.tree.parent(id),
            depth,
            title: tab.title().to_string(),
            profile: self.profiles[tab.profile].name.clone(),
            state: tab.state,
            idle_ms: tab.last_output.elapsed().as_millis() as u64,
            focused: self.active == Some(id),
        })
    }

    /// The profile for a tab that `lk` asks for: the named one, or the one
    /// of the parent tab.
    fn spawn_profile(&self, spawn: &Spawn) -> Result<usize, String> {
        match &spawn.profile {
            Some(name) => profile::find(&self.profiles, name).ok_or_else(|| {
                let names: Vec<&str> = self.profiles.iter().map(|p| p.name.as_str()).collect();
                format!(
                    "profile '{name}' does not exist. Profiles: {}",
                    names.join(", ")
                )
            }),
            None => Ok(spawn
                .parent
                .and_then(|id| self.tabs.get(&id))
                .map_or(0, |tab| tab.profile)),
        }
    }
}

fn unknown_tab(id: NodeId) -> Response {
    Response::Error {
        message: format!("tab {id} does not exist"),
    }
}
