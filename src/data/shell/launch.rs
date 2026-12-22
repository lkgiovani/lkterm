//! The program that runs inside a tab, and its environment.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

use iced_term::settings::BackendSettings;
use lkterm_ipc::{ENV_CALLER_PATH, ENV_CLAUDE_ACCOUNT, ENV_NODE, ENV_SOCKET, NodeId};

/// What to start in a new tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Launch {
    pub program: String,
    pub args: Vec<String>,
    /// Start directory. `None`: the home directory.
    pub cwd: Option<PathBuf>,
    /// The first title of the tab.
    pub title: String,
    /// More environment variables for the program.
    pub env: BTreeMap<String, String>,
    /// The program is the interactive shell of a profile.
    pub shell: bool,
    /// The start directory as the caller gave it. A tab of WSL has it in
    /// its arguments, not in `cwd`.
    pub dir: Option<String>,
}

impl Launch {
    /// Runs `command` as it is. `None`: the command is empty.
    pub fn command(command: &[String], cwd: Option<PathBuf>) -> Option<Self> {
        let (program, args) = command.split_first()?;
        let dir = cwd.as_ref().map(|dir| dir.to_string_lossy().into_owned());

        Some(Self {
            program: program.clone(),
            args: args.to_vec(),
            cwd,
            title: program_name(program),
            env: BTreeMap::new(),
            shell: false,
            dir,
        })
    }

    /// The same launch, with these variables for the program too.
    pub fn with_env(mut self, env: BTreeMap<String, String>) -> Self {
        self.env.extend(env);
        self
    }

    pub fn settings(&self, id: NodeId) -> BackendSettings {
        BackendSettings {
            program: self.program.clone(),
            args: self.args.clone(),
            working_directory: self.cwd.clone().or_else(std::env::home_dir),
            env: environment(id, &self.env),
        }
    }
}

/// What the command line of lkterm asks for:
/// `lkterm [--workspace NAME] [-e PROGRAM ARGS...]`.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct StartArgs {
    /// The workspace to open.
    pub workspace: Option<String>,
    /// The program of the first tab.
    pub launch: Option<Launch>,
}

impl StartArgs {
    pub fn of_process() -> Self {
        Self::parse(std::env::args().skip(1))
    }

    /// Reads the arguments, without the name of the program.
    pub fn parse(args: impl IntoIterator<Item = String>) -> Self {
        let mut args = args.into_iter().peekable();
        let mut start = Self::default();
        if args.peek().map(String::as_str) == Some("--workspace") {
            args.next();
            start.workspace = args.next();
        }
        if args.next().as_deref() == Some("-e") {
            let command: Vec<String> = args.collect();
            start.launch = Launch::command(&command, None);
        }

        start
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

/// Variables that let a program in the tab talk to the window with `lk`,
/// and the variables of the launch.
fn environment(id: NodeId, more: &BTreeMap<String, String>) -> HashMap<String, String> {
    let mut env: HashMap<String, String> = more.clone().into_iter().collect();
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
        let more: Vec<&str> = more.keys().map(String::as_str).collect();
        env.insert("WSLENV".to_string(), wslenv_with_own_names(&current, &more));
    }

    env
}

/// Adds the lkterm variables to a `WSLENV` list, and the names in `more`.
/// The list is separated by `:`.
///
/// The names cross in both directions. Into WSL: the tab id, the socket and
/// the variables of the launch. Out of WSL, to `lk.exe`: the same, plus the
/// `PATH` and the Claude account of the shell that calls it.
#[cfg_attr(not(windows), allow(dead_code))]
fn wslenv_with_own_names(current: &str, more: &[&str]) -> String {
    let mut entries: Vec<&str> = current
        .split(':')
        .filter(|entry| !entry.is_empty())
        .collect();
    let own = [ENV_NODE, ENV_SOCKET, ENV_CALLER_PATH, ENV_CLAUDE_ACCOUNT];
    for name in own.into_iter().chain(more.iter().copied()) {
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
        assert_eq!(
            wslenv_with_own_names("", &[]),
            "LKTERM_ID:LKTERM_SOCKET:LKTERM_PATH:CLAUDE_CONFIG_DIR"
        );
        assert_eq!(
            wslenv_with_own_names("WT_SESSION:WT_PROFILE_ID:", &[]),
            "WT_SESSION:WT_PROFILE_ID:LKTERM_ID:LKTERM_SOCKET:LKTERM_PATH:CLAUDE_CONFIG_DIR"
        );
        assert_eq!(
            wslenv_with_own_names("LKTERM_SOCKET:GOPATH/p", &[]),
            "LKTERM_SOCKET:GOPATH/p:LKTERM_ID:LKTERM_PATH:CLAUDE_CONFIG_DIR"
        );
    }

    #[test]
    fn wslenv_gets_the_names_of_the_launch_variables() {
        assert_eq!(
            wslenv_with_own_names("", &["EDITOR", "LKTERM_PATH"]),
            "LKTERM_ID:LKTERM_SOCKET:LKTERM_PATH:CLAUDE_CONFIG_DIR:EDITOR"
        );
    }

    #[test]
    fn the_program_gets_the_variables_of_the_launch() {
        let env = BTreeMap::from([("EDITOR".to_string(), "vi".to_string())]);
        let launch = Launch::command(&["cargo".to_string()], None)
            .unwrap()
            .with_env(env);
        let settings = launch.settings(3);

        assert_eq!(settings.env.get("EDITOR").map(String::as_str), Some("vi"));
        assert_eq!(settings.env.get(ENV_NODE).map(String::as_str), Some("3"));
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
    fn the_command_line_names_a_workspace_and_a_program() {
        let parse = |args: &[&str]| StartArgs::parse(args.iter().map(|arg| arg.to_string()));

        assert_eq!(parse(&[]), StartArgs::default());
        let both = parse(&["--workspace", "casa", "-e", "pwsh.exe", "-NoLogo"]);
        assert_eq!(both.workspace.as_deref(), Some("casa"));
        let launch = both.launch.unwrap();
        assert_eq!(
            (launch.program.as_str(), launch.args.as_slice()),
            ("pwsh.exe", &["-NoLogo".to_string()][..])
        );
        assert_eq!(parse(&["-e", "sh"]).workspace, None);
        assert_eq!(parse(&["--workspace", "casa"]).launch, None);
        assert_eq!(parse(&["sh"]), StartArgs::default());
    }

    #[test]
    fn an_empty_command_gives_no_launch() {
        assert_eq!(Launch::command(&[], None), None);
    }
}
