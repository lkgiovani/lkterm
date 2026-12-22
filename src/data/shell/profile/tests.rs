use super::detect::*;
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
