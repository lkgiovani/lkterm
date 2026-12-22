//! The sleep of a tab with Claude Code in it.
//!
//! A tab sleeps when its Claude waits for the user and nobody looked at
//! the tab for a time. Its program ends, so the memory of Claude is free
//! again. The tab keeps its text. It wakes up when the user opens it: it
//! starts the same conversation again with `claude --resume`.

use std::time::{Duration, Instant};

use iced::Task;
use iced::futures::{SinkExt, Stream};
use lkterm_ipc::{AgentReport, NodeState};
use tokio::sync::mpsc::unbounded_channel;

use crate::app::{App, Message};
use crate::data::tabs::agent::Agents;
use crate::data::tabs::tree::NodeId;

/// Time between two looks for tabs that can sleep.
const TICK: Duration = Duration::from_secs(30);

/// A message at each tick: the time to look for tabs that can sleep.
pub fn ticks() -> impl Stream<Item = Message> {
    iced::stream::channel(1, async |mut output| {
        let (sender, mut receiver) = unbounded_channel();
        let clock = std::thread::Builder::new()
            .name("lkterm-sleep".to_string())
            .spawn(move || {
                // The stream is gone when the send fails: stop then.
                loop {
                    std::thread::sleep(TICK);
                    if sender.send(()).is_err() {
                        break;
                    }
                }
            });
        if clock.is_err() {
            return;
        }

        while receiver.recv().await.is_some() {
            if output.send(Message::SleepCheck).await.is_err() {
                break;
            }
        }
    })
}

impl App {
    /// A hook of the Claude in tab `id` reported a step.
    pub(in crate::app) fn on_agent(
        &mut self,
        id: NodeId,
        report: AgentReport,
    ) -> Result<Task<Message>, String> {
        let tab = self.tabs.get_mut(&id).ok_or_else(|| unknown(id))?;
        // A sleeping tab has no Claude that can report. A late report of
        // the Claude that the sleep ended changes nothing.
        if tab.state != NodeState::Running {
            return Ok(Task::none());
        }
        let event = report.event;
        tab.agents.report(report);
        tab.touched = Instant::now();

        Ok(self.attend(id, event))
    }

    /// Ends the program of a tab and keeps its text. Only a tab whose
    /// Claude waits for the user can sleep.
    pub(in crate::app) fn sleep(&mut self, id: NodeId) -> Result<(), String> {
        let tab = self.tabs.get_mut(&id).ok_or_else(|| unknown(id))?;
        if tab.is_asleep() {
            return Ok(());
        }
        let Some(session) = tab.resumable().cloned() else {
            return Err(if tab.agents.any() {
                format!("tab {id} cannot sleep now: its Claude is working")
            } else {
                format!("tab {id} cannot sleep: it has no Claude session that lkterm knows")
            });
        };

        tab.term.stop();
        tab.state = NodeState::Sleeping;
        tab.asleep = Some(session);
        tab.agents.clear();
        tab.unread = false;
        tab.attention = None;

        Ok(())
    }

    /// Puts a tab and the tabs below it to sleep: each one that can sleep.
    /// Gives the number of tabs that sleep now.
    pub(in crate::app) fn sleep_branch(&mut self, id: NodeId) -> Result<usize, String> {
        if !self.tree.contains(id) {
            return Err(unknown(id));
        }
        let branch: Vec<NodeId> = self
            .tree
            .flatten()
            .into_iter()
            .map(|(tab, _)| tab)
            .filter(|&tab| self.tree.is_inside(tab, id))
            .collect();

        let asleep = branch
            .into_iter()
            .filter(|&tab| self.sleep(tab).is_ok())
            .count();
        if asleep == 0 {
            return Err(format!("no tab in the branch of tab {id} can sleep now"));
        }

        Ok(asleep)
    }

    /// Starts the Claude conversation of a sleeping tab again, in a new
    /// program. A tab that is awake stays as it is.
    pub(in crate::app) fn wake(&mut self, id: NodeId) -> Result<Task<Message>, String> {
        let tab = self.tabs.get(&id).ok_or_else(|| unknown(id))?;
        let Some(session) = tab.asleep.clone() else {
            return Ok(Task::none());
        };

        let mut launch = self.profiles[tab.profile].resume(
            &session.id,
            session.cwd.as_deref(),
            tab.launch.shell,
        );
        // The variables of the first launch, and the newer ones of Claude.
        launch.env = tab.launch.env.clone();
        launch.env.extend(session.env.clone());
        let term = self.start(id, &launch)?;

        let now = Instant::now();
        let Some(tab) = self.tabs.get_mut(&id) else {
            return Ok(Task::none());
        };
        tab.term = term;
        tab.launch = launch;
        tab.state = NodeState::Running;
        tab.exit_code = None;
        tab.agents = Agents::resumed(session);
        tab.asleep = None;
        tab.last_output = now;
        tab.touched = now;

        // The tab on screen has a new terminal. Give it the keys.
        Ok(if self.active == Some(id) {
            self.focus_active()
        } else {
            Task::none()
        })
    }

    /// Puts to sleep each tab that waited long enough. The tabs on screen
    /// do not sleep: the user looks at them, so their time starts again.
    pub(in crate::app) fn sleep_idle(&mut self, now: Instant) {
        let Some(after) = self.prefs.sleep_after() else {
            return;
        };
        let shown = self
            .active
            .map(|id| self.splits.shown_with(id))
            .unwrap_or_default();

        let mut tired = Vec::new();
        for (&id, tab) in &mut self.tabs {
            if shown.contains(&id) {
                tab.touched = now;
            } else if tab.resumable().is_some() && now.duration_since(tab.touched) >= after {
                tired.push(id);
            }
        }
        for id in tired {
            // The user did not see this sleep. An answer that waits for a
            // look still does.
            let attention = self.tabs.get(&id).and_then(|tab| tab.attention);
            let _ = self.sleep(id);
            if let Some(tab) = self.tabs.get_mut(&id) {
                tab.attention = attention;
            }
        }
    }
}

fn unknown(id: NodeId) -> String {
    format!("tab {id} does not exist")
}
