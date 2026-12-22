//! Profiles: the kinds of shell a new tab can start.
//!
//! On Windows there is PowerShell and one profile for each Linux
//! distribution of WSL.

mod detect;
mod path;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::data::shell::file_link::FileLink;
use crate::data::shell::launch::{Launch, program_name};

pub use detect::detect;
use path::{is_powershell, linux_path, powershell_word, sh_word};

/// How a tab of WSL starts a program.
///
/// `wsl.exe -e` gives a program only the basic `PATH` of the system. So a
/// login `sh` goes first: it reads `/etc/profile` and `~/.profile`. When
/// `lk` gave the `PATH` of the shell that called it, that one goes in front:
/// the program is found the same way as in that shell. The `PATH` of the
/// login `sh` stays behind it, because it has the directory of `lk.exe`.
/// Then `exec "$@"` starts the program with its exact arguments. The
/// interactive files of the user (`.bashrc`, `.zshrc`) are not read.
const WSL_START: &str =
    r#"if [ -n "${LKTERM_PATH:-}" ]; then PATH=$LKTERM_PATH:$PATH; fi; exec "$@""#;

pub struct Profile {
    pub name: String,
    kind: Kind,
}

enum Kind {
    /// A program of this system, for example PowerShell.
    Native { program: String, args: Vec<String> },
    /// A Linux distribution of WSL. `wsl.exe` starts everything in it.
    Wsl { distro: String },
}

impl Profile {
    /// A profile that runs a program of this system, for tests of other
    /// modules.
    #[cfg(test)]
    pub fn native(name: &str, program: &str) -> Self {
        Self {
            name: name.to_string(),
            kind: Kind::Native {
                program: program.to_string(),
                args: Vec::new(),
            },
        }
    }

    /// A profile of a Linux distribution, for tests of other modules.
    #[cfg(test)]
    pub fn wsl(distro: &str) -> Self {
        Self {
            name: distro.to_string(),
            kind: Kind::Wsl {
                distro: distro.to_string(),
            },
        }
    }

    /// What to start in a tab of this profile. An empty `command` starts the
    /// interactive shell. `cwd` is the start directory, the home when `None`.
    pub fn launch(&self, command: &[String], cwd: Option<&str>) -> Launch {
        match &self.kind {
            Kind::Native { program, args } => {
                let cwd = cwd.map(PathBuf::from);

                Launch::command(command, cwd.clone()).unwrap_or_else(|| Launch {
                    program: program.clone(),
                    args: args.clone(),
                    dir: cwd.as_ref().map(|dir| dir.to_string_lossy().into_owned()),
                    cwd,
                    title: self.name.clone(),
                    env: BTreeMap::new(),
                    shell: true,
                })
            }
            Kind::Wsl { distro } => {
                // `--cd` takes a Linux path, a Windows path, or `~` for the
                // Linux home.
                let mut args = vec![
                    "-d".to_string(),
                    distro.clone(),
                    "--cd".to_string(),
                    cwd.unwrap_or("~").to_string(),
                ];
                let title = match command.first() {
                    Some(program) => {
                        // `-e` runs a program with these exact arguments.
                        // Without it, `wsl.exe` gives the raw command line
                        // to a shell, which splits and expands it again.
                        args.extend(["-e", "sh", "-lc", WSL_START, "sh"].map(String::from));
                        args.extend(command.iter().cloned());
                        program_name(program)
                    }
                    None => self.name.clone(),
                };

                Launch {
                    program: "wsl.exe".to_string(),
                    args,
                    cwd: None,
                    title,
                    env: BTreeMap::new(),
                    shell: command.is_empty(),
                    dir: cwd.map(str::to_string),
                }
            }
        }
    }
}

/// The program of Claude Code.
const CLAUDE: &str = "claude";

impl Profile {
    /// What starts a Claude conversation again in a tab of this profile.
    /// `session` is a safe id: letters, digits, `-` and `_`. `shell`: the
    /// tab ran the shell of the profile, and Claude ran in it. The tab then
    /// gets the shell back when Claude ends.
    pub fn resume(&self, session: &str, cwd: Option<&str>, shell: bool) -> Launch {
        if !shell {
            let claude = [CLAUDE, "--resume", session].map(String::from);
            return self.launch(&claude, cwd);
        }
        let line = format!("{CLAUDE} --resume {session}");

        match &self.kind {
            Kind::Native { program, args } => {
                let mut args = args.clone();
                if is_powershell(program) {
                    args.extend(["-NoExit".to_string(), "-Command".to_string(), line]);
                } else {
                    // `$0` is the shell itself: it stays after Claude.
                    args.extend(["-c".to_string(), format!("{line}; exec \"$0\"")]);
                    args.push(program.clone());
                }

                Launch {
                    program: program.clone(),
                    args,
                    cwd: cwd.map(PathBuf::from),
                    title: self.name.clone(),
                    env: BTreeMap::new(),
                    shell: true,
                    dir: cwd.map(str::to_string),
                }
            }
            Kind::Wsl { .. } => {
                let script = format!("{line}; exec \"${{SHELL:-sh}}\" -l");
                let command = ["sh".to_string(), "-c".to_string(), script];

                Launch {
                    title: self.name.clone(),
                    shell: true,
                    ..self.launch(&command, cwd)
                }
            }
        }
    }
}

impl Profile {
    /// The text for a file that the user dropped on the window: its path as
    /// one word of the shell of this profile. A tab of WSL gets the Linux
    /// path of the file.
    pub fn dropped(&self, path: &Path) -> String {
        let path = path.to_string_lossy();

        match &self.kind {
            Kind::Native { program, .. } if is_powershell(program) => powershell_word(&path),
            Kind::Native { .. } => sh_word(&path),
            Kind::Wsl { .. } => sh_word(&linux_path(&path)),
        }
    }
}

impl Profile {
    /// The address that opens a file in VS Code, for a path that a program
    /// of this profile printed. The first of `dirs` with the file counts.
    /// `None`: there is no such file.
    pub fn editor_url(&self, link: &FileLink, dirs: &[String]) -> Option<String> {
        let (link, home, distro) = match &self.kind {
            Kind::Native { .. } => {
                let home = std::env::home_dir().map(|home| home.to_string_lossy().into_owned());
                (link.clone(), home, None)
            }
            Kind::Wsl { distro } => {
                let link = FileLink {
                    path: linux_path(&link.path),
                    ..link.clone()
                };
                // The home of the user in WSL, from a directory in it.
                let home = dirs.iter().find_map(|dir| {
                    let user = dir.strip_prefix("/home/")?.split('/').next()?;
                    Some(format!("/home/{user}"))
                });
                (link, home, Some(distro.as_str()))
            }
        };

        link.candidates(dirs, home.as_deref())
            .into_iter()
            .find(|path| match distro {
                // Windows sees the files of WSL in this share.
                Some(distro) => {
                    let share = format!(r"\\wsl.localhost\{distro}{}", path.replace('/', r"\"));
                    Path::new(&share).is_file()
                }
                None => Path::new(path).is_file(),
            })
            .map(|path| link.editor_url(&path, distro))
    }
}

/// The shortcut Ctrl+Shift+<digit> exists for this number of profiles.
pub const SHORTCUTS: usize = 9;

/// The position of the profile with this name. Case does not matter.
pub fn find(profiles: &[Profile], name: &str) -> Option<usize> {
    profiles
        .iter()
        .position(|profile| profile.name.eq_ignore_ascii_case(name))
}
