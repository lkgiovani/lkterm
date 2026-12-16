//! One tab: its terminal, its title and the state of its program.

use std::time::Instant;

use iced_term::Terminal;
use lkterm_ipc::NodeState;

use crate::data::launch::{self, Launch};
use crate::view::sidebar::Marker;

pub(super) struct Tab {
    pub(super) term: Terminal,
    /// Position of the profile in the profile list.
    pub(super) profile: usize,
    /// Name of the program the tab started, without directory.
    program: String,
    /// Title from `lk`. It wins over the title the program sets.
    pub(super) fixed_title: Option<String>,
    /// The title the tab started with: the profile or the program.
    first_title: String,
    program_title: String,
    pub(super) state: NodeState,
    pub(super) exit_code: Option<i32>,
    pub(super) last_output: Instant,
    /// The tab printed something while it was not on screen.
    pub(super) unread: bool,
    /// Keep the tab after its program ends, so the result can be read.
    pub(super) keep_after_exit: bool,
}

impl Tab {
    /// A tab for a program that just started in `term`.
    pub(super) fn new(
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
            program_title: launch.title,
            state: NodeState::Running,
            exit_code: None,
            last_output: Instant::now(),
            unread: false,
            keep_after_exit,
        }
    }

    pub(super) fn title(&self) -> &str {
        self.fixed_title.as_deref().unwrap_or(&self.program_title)
    }

    /// The program set a title. An empty title brings the first one back:
    /// a program clears its title when it ends.
    pub(super) fn retitle(&mut self, title: &str) {
        if let Some(title) = new_title(&self.first_title, &self.program, title) {
            self.program_title = title;
        }
    }

    pub(super) fn marker(&self) -> Marker {
        match self.state {
            NodeState::Exited { code: Some(code) } if code != 0 => Marker::Failed,
            NodeState::Exited { .. } => Marker::Done,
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
