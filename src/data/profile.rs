//! Profiles: the kinds of shell a new tab can start.
//!
//! On Windows there is PowerShell and one profile for each Linux
//! distribution of WSL.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::file_link::FileLink;
use super::launch::{Launch, program_name};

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

/// The path of a Windows file inside WSL: `C:\a\b` is `/mnt/c/a/b`, and
/// `\\wsl.localhost\Ubuntu\home` is `/home`. Another path stays as it is.
fn linux_path(path: &str) -> String {
    if let [drive, b':', rest @ ..] = path.as_bytes()
        && drive.is_ascii_alphabetic()
    {
        let drive = drive.to_ascii_lowercase() as char;
        let rest = String::from_utf8_lossy(rest).replace('\\', "/");

        return match rest.trim_start_matches('/') {
            "" => format!("/mnt/{drive}"),
            rest => format!("/mnt/{drive}/{rest}"),
        };
    }
    for share in [r"\\wsl.localhost\", r"\\wsl$\"] {
        let inside = path
            .get(..share.len())
            .filter(|start| start.eq_ignore_ascii_case(share))
            .map(|_| &path[share.len()..]);
        if let Some(inside) = inside {
            // The first part is the name of the distribution.
            let inside = inside.split_once('\\').map_or("", |(_, inside)| inside);
            return format!("/{}", inside.replace('\\', "/"));
        }
    }

    path.to_string()
}

/// `text` as one word of `sh`. Quotes go around it when it has a character
/// that the shell reads, such as a space. A `~` at the start is one too.
fn sh_word(text: &str) -> String {
    let plain = !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "/._-+,:@%=".contains(c));
    if plain {
        return text.to_string();
    }

    format!("'{}'", text.replace('\'', r"'\''"))
}

/// `text` as one word of PowerShell. In single quotes, PowerShell reads
/// nothing but the quote itself, which it takes twice. It also takes the
/// typographic single quotes as quotes.
fn powershell_word(text: &str) -> String {
    let plain = !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "\\/._-:".contains(c));
    if plain {
        return text.to_string();
    }
    let mut word = String::from("'");
    for c in text.chars() {
        if matches!(c, '\'' | '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}') {
            word.push(c);
        }
        word.push(c);
    }
    word.push('\'');

    word
}

fn is_powershell(program: &str) -> bool {
    let name = program_name(program);
    name.eq_ignore_ascii_case("pwsh") || name.eq_ignore_ascii_case("powershell")
}

/// The profiles of this machine. The first one is the default. The list is
/// never empty.
pub fn detect() -> Vec<Profile> {
    let mut profiles = vec![native()];
    profiles.extend(wsl_distros().into_iter().map(|distro| Profile {
        name: distro.clone(),
        kind: Kind::Wsl { distro },
    }));

    profiles
}

/// The shortcut Ctrl+Shift+<digit> exists for this number of profiles.
pub const SHORTCUTS: usize = 9;

/// The position of the profile with this name. Case does not matter.
pub fn find(profiles: &[Profile], name: &str) -> Option<usize> {
    profiles
        .iter()
        .position(|profile| profile.name.eq_ignore_ascii_case(name))
}

/// PowerShell 7 (`pwsh.exe`) when it is installed, Windows PowerShell otherwise.
#[cfg(windows)]
fn native() -> Profile {
    let program = if on_path("pwsh.exe") {
        "pwsh.exe"
    } else {
        "powershell.exe"
    };

    Profile {
        name: "PowerShell".to_string(),
        kind: Kind::Native {
            program: program.to_string(),
            args: vec!["-NoLogo".to_string()],
        },
    }
}

/// The Store version of `pwsh.exe` is an app execution alias. Plain `metadata`
/// cannot open it, `symlink_metadata` can.
#[cfg(windows)]
fn on_path(file: &str) -> bool {
    let Some(path) = std::env::var_os("PATH") else {
        return false;
    };

    std::env::split_paths(&path).any(|dir| dir.join(file).symlink_metadata().is_ok())
}

/// The shell of the user.
#[cfg(not(windows))]
fn native() -> Profile {
    let program = std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".to_string());

    Profile {
        name: program_name(&program),
        kind: Kind::Native {
            program,
            args: Vec::new(),
        },
    }
}

/// The WSL distributions of the user, from the registry. Reading the registry
/// is instant. `wsl.exe --list` starts a process and can take seconds.
#[cfg(windows)]
fn wsl_distros() -> Vec<String> {
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;

    let lxss = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Lxss");
    let Ok(lxss) = lxss else {
        // WSL is not installed.
        return Vec::new();
    };

    let default: Option<String> = lxss.get_value("DefaultDistribution").ok();
    let installed = lxss
        .enum_keys()
        .flatten()
        .filter_map(|id| {
            let name: String = lxss
                .open_subkey(&id)
                .ok()?
                .get_value("DistributionName")
                .ok()?;
            Some((id, name))
        })
        .collect();

    order_distros(installed, default.as_deref())
}

#[cfg(not(windows))]
fn wsl_distros() -> Vec<String> {
    Vec::new()
}

/// Distributions that tools install for their own use. Nobody opens a shell
/// in them.
#[cfg(any(windows, test))]
const INTERNAL_DISTROS: [&str; 2] = ["docker-desktop", "rancher-desktop"];

/// The names to show, from `(id, name)` pairs: the default distribution
/// first, then the others by name, without the internal ones.
#[cfg(any(windows, test))]
fn order_distros(installed: Vec<(String, String)>, default: Option<&str>) -> Vec<String> {
    let mut shown: Vec<(bool, String)> = installed
        .into_iter()
        .filter(|(_, name)| {
            let name = name.to_ascii_lowercase();
            !INTERNAL_DISTROS
                .iter()
                .any(|internal| name.starts_with(internal))
        })
        .map(|(id, name)| (default != Some(id.as_str()), name))
        .collect();
    // `false` sorts first: the default distribution has `false` here.
    shown.sort_by_key(|(other, name)| (*other, name.to_ascii_lowercase()));

    shown.into_iter().map(|(_, name)| name).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| item.to_string()).collect()
    }

    fn ubuntu() -> Profile {
        Profile {
            name: "Ubuntu".to_string(),
            kind: Kind::Wsl {
                distro: "Ubuntu".to_string(),
            },
        }
    }

    fn powershell() -> Profile {
        Profile {
            name: "PowerShell".to_string(),
            kind: Kind::Native {
                program: "pwsh.exe".to_string(),
                args: strings(&["-NoLogo"]),
            },
        }
    }

    #[test]
    fn native_profile_starts_its_shell_or_the_given_command() {
        let shell = powershell().launch(&[], None);
        assert_eq!(shell.program, "pwsh.exe");
        assert_eq!(shell.args, ["-NoLogo"]);
        assert_eq!(shell.title, "PowerShell");
        assert_eq!(shell.cwd, None);
        assert!(shell.shell);

        let command = powershell().launch(&strings(&["cargo.exe", "test"]), Some(r"C:\work"));
        assert_eq!(command.program, "cargo.exe");
        assert_eq!(command.args, ["test"]);
        assert_eq!(command.title, "cargo");
        assert_eq!(command.cwd, Some(PathBuf::from(r"C:\work")));
        assert!(!command.shell);
    }

    #[test]
    fn a_tab_of_claude_alone_starts_claude_again_alone() {
        let launch = ubuntu().resume("s-1", Some("/home/me/code"), false);
        assert_eq!(
            launch.args[..4],
            strings(&["-d", "Ubuntu", "--cd", "/home/me/code"])
        );
        assert_eq!(launch.args[9..], strings(&["claude", "--resume", "s-1"]));
        assert_eq!(launch.title, "claude");

        let launch = powershell().resume("s-1", Some(r"C:\code"), false);
        assert_eq!(launch.program, "claude");
        assert_eq!(launch.args, ["--resume", "s-1"]);
        assert_eq!(launch.cwd, Some(PathBuf::from(r"C:\code")));
    }

    #[test]
    fn a_shell_with_claude_in_it_starts_claude_again_in_its_shell() {
        let launch = powershell().resume("s-1", Some(r"C:\code"), true);
        assert_eq!(launch.program, "pwsh.exe");
        assert_eq!(
            launch.args,
            ["-NoLogo", "-NoExit", "-Command", "claude --resume s-1"]
        );
        assert_eq!(launch.title, "PowerShell");

        let launch = ubuntu().resume("s-1", Some("/home/me/code"), true);
        assert_eq!(
            launch.args[9..],
            strings(&["sh", "-c", r#"claude --resume s-1; exec "${SHELL:-sh}" -l"#])
        );
        assert_eq!(launch.title, "Ubuntu");

        let sh = Profile::native("sh", "/bin/sh").resume("s-1", None, true);
        assert_eq!(
            sh.args,
            ["-c", r#"claude --resume s-1; exec "$0""#, "/bin/sh"]
        );
    }

    #[test]
    fn wsl_profile_starts_the_shell_of_the_distribution_in_the_linux_home() {
        let shell = ubuntu().launch(&[], None);

        assert_eq!(shell.program, "wsl.exe");
        assert_eq!(shell.args, ["-d", "Ubuntu", "--cd", "~"]);
        assert_eq!(shell.title, "Ubuntu");
        assert_eq!(shell.cwd, None);
    }

    #[test]
    fn wsl_profile_runs_a_command_with_its_exact_arguments() {
        let command = strings(&["/usr/bin/printf", "%s|", "a  b", "$HOME"]);
        let launch = ubuntu().launch(&command, Some(r"\\wsl.localhost\Ubuntu\tmp"));

        assert_eq!(launch.program, "wsl.exe");
        assert_eq!(
            launch.args,
            [
                "-d",
                "Ubuntu",
                "--cd",
                r"\\wsl.localhost\Ubuntu\tmp",
                "-e",
                "sh",
                "-lc",
                WSL_START,
                "sh",
                "/usr/bin/printf",
                "%s|",
                "a  b",
                "$HOME"
            ]
        );
        assert_eq!(launch.title, "printf");
    }

    #[test]
    fn distros_show_the_default_first_and_hide_the_internal_ones() {
        let installed = vec![
            ("{1}".to_string(), "docker-desktop".to_string()),
            ("{2}".to_string(), "debian".to_string()),
            ("{3}".to_string(), "Ubuntu".to_string()),
            ("{4}".to_string(), "Arch".to_string()),
            ("{5}".to_string(), "docker-desktop-data".to_string()),
        ];

        assert_eq!(
            order_distros(installed.clone(), Some("{3}")),
            ["Ubuntu", "Arch", "debian"]
        );
        assert_eq!(order_distros(installed, None), ["Arch", "debian", "Ubuntu"]);
        assert!(order_distros(Vec::new(), Some("{3}")).is_empty());
    }

    #[test]
    fn find_ignores_case() {
        let profiles = [powershell(), ubuntu()];

        assert_eq!(find(&profiles, "ubuntu"), Some(1));
        assert_eq!(find(&profiles, "POWERSHELL"), Some(0));
        assert_eq!(find(&profiles, "debian"), None);
    }

    #[test]
    fn detect_always_gives_a_default_profile() {
        assert!(!detect().is_empty());
    }

    #[test]
    fn dropped_file_is_one_word_of_the_shell_of_the_tab() {
        let drop = |profile: &Profile, path: &str| profile.dropped(Path::new(path));

        assert_eq!(
            drop(&powershell(), r"C:\work\notes.txt"),
            r"C:\work\notes.txt"
        );
        assert_eq!(
            drop(&powershell(), r"C:\Users\a\My Files\it's.png"),
            r"'C:\Users\a\My Files\it''s.png'"
        );
        assert_eq!(
            drop(&powershell(), "C:\\a\u{2019}b"),
            "'C:\\a\u{2019}\u{2019}b'"
        );
        assert_eq!(drop(&powershell(), r"C:\a$b"), r"'C:\a$b'");

        assert_eq!(
            drop(&ubuntu(), r"C:\work\notes.txt"),
            "/mnt/c/work/notes.txt"
        );
        assert_eq!(drop(&ubuntu(), r"D:\"), "/mnt/d");
        assert_eq!(
            drop(&ubuntu(), r"C:\Users\a\My Files\it's.png"),
            r"'/mnt/c/Users/a/My Files/it'\''s.png'"
        );
        assert_eq!(
            drop(&ubuntu(), r"\\wsl.localhost\Ubuntu\home\lk\a.rs"),
            "/home/lk/a.rs"
        );
        assert_eq!(drop(&ubuntu(), r"\\WSL$\Ubuntu\tmp"), "/tmp");
        assert_eq!(drop(&ubuntu(), r"\\server\share\a"), r"'\\server\share\a'");

        let sh = Profile::native("sh", "/bin/sh");
        assert_eq!(drop(&sh, "/home/lk/a.txt"), "/home/lk/a.txt");
        assert_eq!(drop(&sh, "~/a b"), "'~/a b'");
        assert_eq!(drop(&sh, "/tmp/ação.txt"), "'/tmp/ação.txt'");
    }
}
