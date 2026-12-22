//! `lk hook`: the hooks of Claude Code run it. It tells the lkterm window
//! what the Claude of a tab does: a new session, a prompt, an answer, the
//! end. The window then knows when the tab can sleep, and how to start the
//! conversation again.
//!
//! A hook must never stop Claude. So `lk hook` prints nothing and always
//! ends with success, also outside of lkterm.

use std::io::Read;

use lkterm_ipc::{AgentEvent, AgentReport, ENV_CALLER_PATH, ENV_CLAUDE_ACCOUNT, NodeId, Request};
use serde::Deserialize;

/// A hook gets less than this on its input. More is not a hook.
const INPUT_LIMIT: u64 = 1 << 20;

/// The part of the input of a hook that `lk` uses.
#[derive(Deserialize)]
struct Input {
    hook_event_name: String,
    session_id: String,
    #[serde(default)]
    cwd: Option<String>,
    /// What a `Notification` is about.
    #[serde(default)]
    notification_type: Option<String>,
}

/// Reads the input of the hook and sends it to the window. Every failure
/// is silent.
pub fn run(socket: Option<String>, tab: Option<NodeId>) {
    let (Some(socket), Some(id)) = (socket, tab) else {
        return;
    };
    let mut input = String::new();
    if std::io::stdin()
        .take(INPUT_LIMIT)
        .read_to_string(&mut input)
        .is_err()
    {
        return;
    }
    let Some(report) = report(&input, crate::var) else {
        return;
    };

    let _ = lkterm_ipc::request(&socket, &Request::Agent { id, report });
}

/// The report for the input of a hook. `None`: the input is not one of the
/// hooks that lkterm uses. `env` gives a variable of the environment.
fn report(input: &str, env: impl Fn(&str) -> Option<String>) -> Option<AgentReport> {
    let input: Input = serde_json::from_str(input).ok()?;
    let event = match input.hook_event_name.as_str() {
        "SessionStart" => AgentEvent::Started,
        "UserPromptSubmit" => AgentEvent::Working,
        "Stop" => AgentEvent::Done,
        // Only the ones where Claude cannot go on without the user.
        "Notification"
            if matches!(
                input.notification_type.as_deref(),
                Some("permission_prompt" | "elicitation_dialog" | "elicitation_url_dialog")
            ) =>
        {
            AgentEvent::Waiting
        }
        "SessionEnd" => AgentEvent::Ended,
        _ => return None,
    };
    // The account finds the session again. The PATH of the shell of WSL
    // finds the program `claude` again.
    let env = [ENV_CLAUDE_ACCOUNT, ENV_CALLER_PATH]
        .into_iter()
        .filter_map(|name| Some((name.to_string(), env(name)?)))
        .collect();

    Some(AgentReport {
        event,
        session: input.session_id,
        cwd: input.cwd,
        env,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    fn no_env(_: &str) -> Option<String> {
        None
    }

    #[test]
    fn each_hook_gives_its_event() {
        let events = [
            ("SessionStart", AgentEvent::Started),
            ("UserPromptSubmit", AgentEvent::Working),
            ("Stop", AgentEvent::Done),
            ("SessionEnd", AgentEvent::Ended),
        ];
        for (name, event) in events {
            let input = format!(
                r#"{{"hook_event_name":"{name}","session_id":"abc","cwd":"/w","transcript_path":"/t"}}"#
            );
            let report = report(&input, no_env).unwrap();
            assert_eq!(report.event, event);
            assert_eq!(report.session, "abc");
            assert_eq!(report.cwd.as_deref(), Some("/w"));
        }
    }

    #[test]
    fn a_notification_counts_only_when_claude_waits() {
        let event = |kind: &str| {
            let input = format!(
                r#"{{"hook_event_name":"Notification","session_id":"abc","notification_type":"{kind}"}}"#
            );
            report(&input, no_env).map(|report| report.event)
        };

        assert_eq!(event("permission_prompt"), Some(AgentEvent::Waiting));
        assert_eq!(event("idle_prompt"), None);
        assert_eq!(event("auth_success"), None);
    }

    #[test]
    fn other_hooks_and_bad_input_give_nothing() {
        let other = r#"{"hook_event_name":"PreToolUse","session_id":"abc"}"#;
        assert_eq!(report(other, no_env), None);
        assert_eq!(report("not json", no_env), None);
        assert_eq!(report(r#"{"hook_event_name":"Stop"}"#, no_env), None);
    }

    #[test]
    fn the_report_takes_the_account_and_the_path() {
        let input = r#"{"hook_event_name":"Stop","session_id":"abc"}"#;
        let env = |name: &str| match name {
            "CLAUDE_CONFIG_DIR" => Some("/home/me/.claude-work".to_string()),
            "LKTERM_PATH" => Some("/usr/bin".to_string()),
            _ => None,
        };

        assert_eq!(
            report(input, env).unwrap().env,
            BTreeMap::from([
                (
                    "CLAUDE_CONFIG_DIR".to_string(),
                    "/home/me/.claude-work".to_string()
                ),
                ("LKTERM_PATH".to_string(), "/usr/bin".to_string()),
            ])
        );
    }
}
