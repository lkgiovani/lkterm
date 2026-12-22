//! The Claude Code sessions in a tab, from the reports of their hooks.
//!
//! A tab can sleep when it has one session, and that session waits for the
//! user. The tab then starts that session again when it wakes up.

use std::collections::BTreeMap;

use lkterm_ipc::{AgentEvent, AgentReport};

/// One Claude Code conversation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub id: String,
    /// The directory of the session. Claude finds the session by it.
    pub cwd: Option<String>,
    /// Variables for Claude, such as its account.
    pub env: BTreeMap<String, String>,
    /// Claude works on a prompt.
    pub busy: bool,
}

/// The sessions that run in one tab. Most tabs have one or none. A Claude
/// can start another Claude in the same tab, for example with
/// `claude -p` in a command.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Agents {
    sessions: Vec<Session>,
}

impl Agents {
    /// Takes the report of a hook. A report with an id that is not safe on
    /// a command line is ignored: the id goes into `claude --resume`.
    pub fn report(&mut self, report: AgentReport) {
        if !is_session_id(&report.session) {
            return;
        }
        let AgentReport {
            event,
            session: id,
            cwd,
            env,
        } = report;

        match event {
            AgentEvent::Started => {
                // A session that waits does not start another one. So it is
                // gone: its Claude ended without its last hook.
                self.sessions
                    .retain(|session| session.busy && session.id != id);
                self.sessions.push(Session {
                    id,
                    cwd,
                    env,
                    busy: false,
                });
            }
            AgentEvent::Working | AgentEvent::Waiting | AgentEvent::Done => {
                // A Claude that asks something is in the middle of its work.
                let busy = event != AgentEvent::Done;
                match self.sessions.iter_mut().find(|session| session.id == id) {
                    Some(session) => session.busy = busy,
                    // A Claude that started before its hooks were set.
                    None => self.sessions.push(Session { id, cwd, env, busy }),
                }
            }
            AgentEvent::Ended => self.sessions.retain(|session| session.id != id),
        }
    }

    /// The tab has a Claude session.
    pub fn any(&self) -> bool {
        !self.sessions.is_empty()
    }

    /// The session that a sleep can end and a wake can start again: the
    /// only one of the tab, while it waits for the user.
    pub fn resumable(&self) -> Option<&Session> {
        match self.sessions.as_slice() {
            [session] if !session.busy => Some(session),
            _ => None,
        }
    }

    /// The session that started last. It is the one that a new window
    /// starts again, also while Claude works.
    pub fn latest(&self) -> Option<&Session> {
        self.sessions.last()
    }

    /// The program of the tab ended, and its sessions with it.
    pub fn clear(&mut self) {
        self.sessions.clear();
    }

    /// The tab woke up with this session in it.
    pub fn resumed(session: Session) -> Self {
        Self {
            sessions: vec![Session {
                busy: false,
                ..session
            }],
        }
    }
}

/// Claude gives a UUID. Letters, digits, `-` and `_` are safe on any
/// command line without quotes.
fn is_session_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 100
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(event: AgentEvent, session: &str) -> AgentReport {
        AgentReport {
            event,
            session: session.to_string(),
            cwd: Some("/w".to_string()),
            env: BTreeMap::new(),
        }
    }

    fn resumable(agents: &Agents) -> Option<&str> {
        agents.resumable().map(|session| session.id.as_str())
    }

    #[test]
    fn a_session_can_sleep_only_while_it_waits() {
        let mut agents = Agents::default();
        assert!(!agents.any());

        agents.report(report(AgentEvent::Started, "a"));
        assert_eq!(resumable(&agents), Some("a"));
        agents.report(report(AgentEvent::Working, "a"));
        assert_eq!(resumable(&agents), None);
        assert!(agents.any());
        agents.report(report(AgentEvent::Waiting, "a"));
        assert_eq!(resumable(&agents), None);
        agents.report(report(AgentEvent::Done, "a"));
        assert_eq!(resumable(&agents), Some("a"));
        agents.report(report(AgentEvent::Ended, "a"));
        assert!(!agents.any());
    }

    #[test]
    fn clear_gives_the_tab_a_new_session() {
        let mut agents = Agents::default();
        agents.report(report(AgentEvent::Started, "a"));
        agents.report(report(AgentEvent::Ended, "a"));
        agents.report(report(AgentEvent::Started, "b"));

        assert_eq!(resumable(&agents), Some("b"));
    }

    #[test]
    fn a_claude_inside_a_working_claude_keeps_the_tab_awake() {
        let mut agents = Agents::default();
        agents.report(report(AgentEvent::Started, "outer"));
        agents.report(report(AgentEvent::Working, "outer"));
        // The outer Claude runs `claude -p` in a command.
        agents.report(report(AgentEvent::Started, "inner"));
        agents.report(report(AgentEvent::Done, "inner"));
        assert_eq!(resumable(&agents), None);

        agents.report(report(AgentEvent::Ended, "inner"));
        agents.report(report(AgentEvent::Done, "outer"));
        assert_eq!(resumable(&agents), Some("outer"));
    }

    #[test]
    fn a_new_session_replaces_one_that_waited() {
        // The first Claude ended without its last hook.
        let mut agents = Agents::default();
        agents.report(report(AgentEvent::Started, "old"));
        agents.report(report(AgentEvent::Started, "new"));

        assert_eq!(resumable(&agents), Some("new"));
    }

    #[test]
    fn a_session_seen_first_in_the_middle_counts() {
        let mut agents = Agents::default();
        agents.report(report(AgentEvent::Done, "a"));

        assert_eq!(resumable(&agents), Some("a"));
    }

    #[test]
    fn an_id_that_is_not_safe_is_ignored() {
        let mut agents = Agents::default();
        agents.report(report(AgentEvent::Started, "a; rm -rf ~"));
        agents.report(report(AgentEvent::Started, ""));

        assert!(!agents.any());
        assert!(is_session_id("5f0c2a1e-89ab-4cde-b012-3456789abcde"));
    }
}
