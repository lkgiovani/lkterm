//! The program that runs inside a tab, and its environment.

use std::collections::HashMap;
use std::path::PathBuf;

use iced_term::settings::BackendSettings;
use lkterm_ipc::{ENV_NODE, ENV_SOCKET, NodeId};

/// What to start in a new tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Launch {
    pub program: String,
    pub args: Vec<String>,
    /// Start directory. `None`: the home directory.
    pub cwd: Option<PathBuf>,
    /// The first title of the tab.
    pub title: String,
}

impl Launch {
    /// `lkterm -e <program> [args...]` runs that program in the first tab.
    pub fn from_args() -> Option<Self> {
        let mut args = std::env::args().skip(1);
        if args.next().as_deref() != Some("-e") {
            return None;
        }
        let command: Vec<String> = args.collect();

        Self::command(&command, None)
    }

    /// Runs `command` as it is. `None`: the command is empty.
    pub fn command(command: &[String], cwd: Option<PathBuf>) -> Option<Self> {
        let (program, args) = command.split_first()?;

        Some(Self {
            program: program.clone(),
            args: args.to_vec(),
            cwd,
            title: program_name(program),
        })
    }

    pub fn settings(&self, id: NodeId) -> BackendSettings {
        BackendSettings {
            program: self.program.clone(),
            args: self.args.clone(),
            working_directory: self.cwd.clone().or_else(std::env::home_dir),
            env: environment(id),
        }
    }
}

/// `C:\Program Files\PowerShell\pwsh.exe` becomes `pwsh`.
pub fn program_name(program: &str) -> String {
    let file = program.rsplit(['\\', '/']).next().unwrap_or(program);
    let name = match file.rsplit_once('.') {
        Some((stem, extension)) if extension.eq_ignore_ascii_case("exe") => stem,
        _ => file,
    };

    name.to_string()
}

/// Variables that let a program in the tab talk to the window with `lk`.
fn environment(id: NodeId) -> HashMap<String, String> {
    let mut env = HashMap::new();
    env.insert(ENV_NODE.to_string(), id.to_string());
    env.insert(
        ENV_SOCKET.to_string(),
        lkterm_ipc::socket_name(std::process::id()),
    );

    // `lk` is installed next to this program. Put that directory on the PATH.
    if let Some(path) = path_with_own_directory() {
        env.insert("PATH".to_string(), path);
    }

    // WSLENV names the variables that cross between Windows and WSL. With
    // it, `lk.exe` also works from a Linux shell started in the tab.
    #[cfg(windows)]
    {
        let current = std::env::var("WSLENV").unwrap_or_default();
        env.insert("WSLENV".to_string(), wslenv_with_own_names(&current));
    }

    env
}

/// Adds the lkterm variables to a `WSLENV` list. The list is separated by `:`.
#[cfg_attr(not(windows), allow(dead_code))]
fn wslenv_with_own_names(current: &str) -> String {
    let mut entries: Vec<&str> = current
        .split(':')
        .filter(|entry| !entry.is_empty())
        .collect();
    for name in [ENV_NODE, ENV_SOCKET] {
        if !entries.contains(&name) {
            entries.push(name);
        }
    }

    entries.join(":")
}

fn path_with_own_directory() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    let directory = exe.parent()?.to_path_buf();
    let current = std::env::var_os("PATH").unwrap_or_default();
    let mut entries: Vec<PathBuf> = std::env::split_paths(&current).collect();
    if entries.contains(&directory) {
        return None;
    }
    entries.insert(0, directory);

    std::env::join_paths(entries).ok()?.into_string().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn program_name_drops_the_directory_and_the_exe_extension() {
        assert_eq!(
            program_name(r"C:\Program Files\PowerShell\7\pwsh.exe"),
            "pwsh"
        );
        assert_eq!(program_name("wsl.EXE"), "wsl");
        assert_eq!(program_name("/usr/bin/zsh"), "zsh");
        assert_eq!(program_name("cargo"), "cargo");
        assert_eq!(program_name("script.ps1"), "script.ps1");
    }

    #[test]
    fn wslenv_gets_the_lkterm_names_once() {
        assert_eq!(wslenv_with_own_names(""), "LKTERM_ID:LKTERM_SOCKET");
        assert_eq!(
            wslenv_with_own_names("WT_SESSION:WT_PROFILE_ID:"),
            "WT_SESSION:WT_PROFILE_ID:LKTERM_ID:LKTERM_SOCKET"
        );
        assert_eq!(
            wslenv_with_own_names("LKTERM_SOCKET:GOPATH/p"),
            "LKTERM_SOCKET:GOPATH/p:LKTERM_ID"
        );
    }

    #[test]
    fn command_splits_the_program_from_its_arguments() {
        let command = ["cargo".to_string(), "test".to_string()];
        let launch = Launch::command(&command, Some(PathBuf::from("/tmp"))).unwrap();
        let settings = launch.settings(7);

        assert_eq!(launch.title, "cargo");
        assert_eq!(settings.program, "cargo");
        assert_eq!(settings.args, ["test"]);
        assert_eq!(settings.working_directory, Some(PathBuf::from("/tmp")));
        assert_eq!(settings.env.get(ENV_NODE).map(String::as_str), Some("7"));
        assert!(settings.env.contains_key(ENV_SOCKET));
    }

    #[test]
    fn an_empty_command_gives_no_launch() {
        assert_eq!(Launch::command(&[], None), None);
    }
}
