//! The `lk` command controls the window from outside.
//!
//! A thread listens on the socket. Each request goes to the application as a
//! message, with a channel for the answer. The application answers here too.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use iced::Task;
use iced::futures::{SinkExt, Stream};
use iced_term::BackendCommand;
use lkterm_ipc::{NodeInfo, NodeState, Position, Request, Response, Spawn};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

use super::claude::attention::Attention;
use super::{App, Message};
use crate::data::shell::profile;
use crate::data::tabs::tree::NodeId;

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
        // A tab that `lk` reads, waits for or types into is in use: it
        // does not sleep.
        if let Request::Status { id } | Request::Read { id, .. } | Request::Send { id, .. } =
            &request
            && let Some(tab) = self.tabs.get_mut(id)
        {
            tab.touched = Instant::now();
            // Someone reads the answer, or gives one.
            if !matches!(request, Request::Status { .. }) {
                let answers = matches!(request, Request::Send { .. });
                tab.attention = tab
                    .attention
                    .filter(|attention| *attention == Attention::Asking && !answers);
            }
        }

        match request {
            Request::Spawn(spawn) => self.spawn(spawn),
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
            // The text would go nowhere. Wake the tab up: its Claude
            // takes a text a few seconds later.
            Request::Send { id, .. } if self.tabs.get(&id).is_some_and(|tab| tab.is_asleep()) => {
                let message = format!(
                    "tab {id} was asleep. It wakes up now: send again when its Claude is ready"
                );
                let task = self.wake(id).unwrap_or_else(|_| Task::none());
                (Response::Error { message }, task)
            }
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
                    (Response::Done, self.close_branch(id))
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
            Request::Move { id, to } => {
                let other = match to {
                    Position::Root => None,
                    Position::Parent(tab) | Position::Before(tab) | Position::After(tab) => {
                        Some(tab)
                    }
                };
                let missing = [Some(id), other]
                    .into_iter()
                    .flatten()
                    .find(|tab| !self.tree.contains(*tab));
                let refuse = |message: String| (Response::Error { message }, Task::none());

                match (missing, to) {
                    (Some(tab), _) => (unknown_tab(tab), Task::none()),
                    (None, Position::Parent(parent)) if parent == id => {
                        refuse(format!("tab {id} cannot be its own parent"))
                    }
                    (None, Position::Before(tab) | Position::After(tab))
                        if self.tree.is_inside(tab, id) =>
                    {
                        refuse(format!(
                            "tab {id} cannot go beside tab {tab}, which is in its own branch"
                        ))
                    }
                    (None, Position::Root) => (Response::Done, self.move_to(id, None)),
                    (None, Position::Parent(parent)) => {
                        (Response::Done, self.move_to(id, Some(parent)))
                    }
                    (None, Position::Before(tab)) => {
                        (Response::Done, self.move_beside(id, tab, false))
                    }
                    (None, Position::After(tab)) => {
                        (Response::Done, self.move_beside(id, tab, true))
                    }
                }
            }
            Request::Profiles => {
                let profiles = self.profiles.iter().map(|p| p.name.clone()).collect();
                (Response::Profiles { profiles }, Task::none())
            }
            Request::Agent { id, report } => match self.on_agent(id, report) {
                Ok(task) => (Response::Done, task),
                Err(message) => (Response::Error { message }, Task::none()),
            },
            Request::Sleep { id, branch: false } => (done(self.sleep(id)), Task::none()),
            Request::Sleep { id, branch: true } => {
                (done(self.sleep_branch(id).map(|_| ())), Task::none())
            }
            Request::Wake { id } => match self.wake(id) {
                Ok(task) => (Response::Done, task),
                Err(message) => (Response::Error { message }, Task::none()),
            },
            Request::Workspace => {
                let text = self
                    .workspace
                    .as_ref()
                    .map(|workspace| workspace.name.clone())
                    .unwrap_or_default();
                (Response::Text { text }, Task::none())
            }
            Request::Raise => (
                Response::Done,
                iced::window::latest().and_then(iced::window::gain_focus),
            ),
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

    /// Opens the tab that `lk spawn` asks for.
    fn spawn(&mut self, spawn: Spawn) -> (Response, Task<Message>) {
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

    /// The profile for a tab that `lk` asks for: the named one, or the one
    /// of the parent tab. A tab without a parent gets the default one.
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
                .map_or_else(|| self.default_profile(), |tab| tab.profile)),
        }
    }
}

fn done(result: Result<(), String>) -> Response {
    match result {
        Ok(()) => Response::Done,
        Err(message) => Response::Error { message },
    }
}

fn unknown_tab(id: NodeId) -> Response {
    Response::Error {
        message: format!("tab {id} does not exist"),
    }
}
