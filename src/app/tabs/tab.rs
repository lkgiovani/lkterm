//! One tab: its terminal, its title and the state of its program.

use std::time::Instant;

use iced_term::Terminal;
use lkterm_ipc::NodeState;

use crate::app::claude::attention::Attention;
use crate::data::shell::launch::{self, Launch};
use crate::data::tabs::agent::{Agents, Session};
use crate::view::sidebar::Marker;

pub(in crate::app) struct Tab {
    pub(in crate::app) term: Terminal,
    /// Position of the profile in the profile list.
    pub(in crate::app) profile: usize,
    /// What the tab started. A wake takes its variables and its kind.
    pub(in crate::app) launch: Launch,
    /// Name of the program the tab started, without directory.
    program: String,
    /// Title from `lk`. It wins over the title the program sets.
    pub(in crate::app) fixed_title: Option<String>,
    /// The title the tab started with: the profile or the program.
    first_title: String,
    program_title: String,
    pub(in crate::app) state: NodeState,
    pub(in crate::app) exit_code: Option<i32>,
    pub(in crate::app) last_output: Instant,
    /// The tab printed something while it was not on screen.
    pub(in crate::app) unread: bool,
    /// The text that the program copied last, while its own selection is
    /// on screen. A program that has the mouse selects text by itself.
    pub(in crate::app) copied: Option<String>,
    /// The Claude of the tab needs the user.
    pub(in crate::app) attention: Option<Attention>,
    /// Keep the tab after its program ends, so the result can be read.
    pub(in crate::app) keep_after_exit: bool,
    /// The Claude Code sessions in the tab, from the hooks of Claude.
    pub(in crate::app) agents: Agents,
    /// The session that the tab starts again when it wakes up. It is set
    /// only while the tab sleeps.
    pub(in crate::app) asleep: Option<Session>,
    /// The last time something happened in the tab: output, a key, a
    /// request of `lk`, a report of Claude, or a look of the user. A tab
    /// sleeps a time after this.
    pub(in crate::app) touched: Instant,
}

impl Tab {
    /// A tab for a program that just started in `term`.
    pub(in crate::app) fn new(
        term: Terminal,
        profile: usize,
        launch: Launch,
        fixed_title: Option<String>,
        keep_after_exit: bool,
    ) -> Self {
        Self {
            term,
            profile,
            program: launch::program_name(&launch.program),
            fixed_title,
            first_title: launch.title.clone(),
            program_title: launch.title.clone(),
            launch,
            state: NodeState::Running,
            exit_code: None,
            last_output: Instant::now(),
            unread: false,
            copied: None,
            attention: None,
            keep_after_exit,
            agents: Agents::default(),
            asleep: None,
            touched: Instant::now(),
        }
    }

    /// The session that a sleep of the tab ends and a wake starts again.
    /// `None`: the tab cannot sleep now.
    pub(in crate::app) fn resumable(&self) -> Option<&Session> {
        match self.state {
            NodeState::Running => self.agents.resumable(),
            _ => None,
        }
    }

    /// What "Copiar" takes: the selection of the terminal, or the text that
    /// the program selected.
    pub(in crate::app) fn copy_text(&self) -> Option<String> {
        Some(self.term.selection())
            .filter(|text| !text.is_empty())
            .or_else(|| self.copied.clone())
    }

    pub(in crate::app) fn is_asleep(&self) -> bool {
        self.state == NodeState::Sleeping
    }

    pub(in crate::app) fn title(&self) -> &str {
        self.fixed_title.as_deref().unwrap_or(&self.program_title)
    }

    /// The program set a title. An empty title brings the first one back:
    /// a program clears its title when it ends.
    pub(in crate::app) fn retitle(&mut self, title: &str) {
        if let Some(title) = new_title(&self.first_title, &self.program, title) {
            self.program_title = title;
        }
    }

    pub(in crate::app) fn marker(&self) -> Marker {
        match self.state {
            NodeState::Exited { code: Some(code) } if code != 0 => Marker::Failed,
            NodeState::Exited { .. } => Marker::Done,
            // It also wins over the sleep: the user did not see the answer.
            _ if self.attention == Some(Attention::Asking) => Marker::Asking,
            _ if self.attention == Some(Attention::Finished) => Marker::Finished,
            NodeState::Sleeping => Marker::Sleeping,
            NodeState::Running if self.unread => Marker::Unread,
            NodeState::Running => Marker::Running,
        }
    }
}

/// A shell on Windows sets the full path of its program as the title.
/// Show only the name then. Other titles stay as the program set them.
fn tab_title(title: &str) -> String {
    if title.to_ascii_lowercase().ends_with(".exe") {
        launch::program_name(title)
    } else {
        title.to_string()
    }
}

/// The title of a tab after its program set `title`. `None`: no change.
fn new_title(first_title: &str, program: &str, title: &str) -> Option<String> {
    if title.trim().is_empty() {
        Some(first_title.to_string())
    } else if is_path_of(title, program) {
        None
    } else {
        Some(tab_title(title))
    }
}

/// A console program on Windows starts with its own path as the title. The
/// tab already has a better one then: the name of the profile.
fn is_path_of(title: &str, program: &str) -> bool {
    title.to_ascii_lowercase().ends_with(".exe")
        && launch::program_name(title).eq_ignore_ascii_case(program)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The title of a tab that has its first title and gets `title`.
    fn next_title(first_title: &str, program: &str, title: &str) -> String {
        new_title(first_title, program, title).unwrap_or_else(|| first_title.to_string())
    }

    #[test]
    fn the_path_of_the_own_program_is_not_a_title() {
        assert!(is_path_of(r"C:\WINDOWS\system32\wsl.exe", "wsl"));
        assert!(is_path_of(
            r"C:\Program Files\PowerShell\7\pwsh.EXE",
            "pwsh"
        ));
        assert!(!is_path_of(r"C:\WINDOWS\system32\cmd.exe", "wsl"));
        assert!(!is_path_of("lk@host: ~", "wsl"));
    }

    #[test]
    fn an_empty_title_brings_the_first_title_back() {
        assert_eq!(
            next_title("Ubuntu", "wsl", "lk@pc: ~/code"),
            "lk@pc: ~/code"
        );
        assert_eq!(next_title("Ubuntu", "wsl", ""), "Ubuntu");
        assert_eq!(next_title("Ubuntu", "wsl", "  "), "Ubuntu");
        assert_eq!(
            next_title("Ubuntu", "wsl", r"C:\WINDOWS\system32\wsl.exe"),
            "Ubuntu"
        );
    }

    #[test]
    fn tab_title_shortens_only_a_program_path() {
        assert_eq!(tab_title(r"C:\Program Files\PowerShell\7\pwsh.exe"), "pwsh");
        assert_eq!(tab_title("user@host: ~/project"), "user@host: ~/project");
        assert_eq!(tab_title("cargo test"), "cargo test");
    }
}
