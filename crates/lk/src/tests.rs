use lkterm_ipc::{Position, Side, config};

use super::ask::*;
use super::claude::*;
use super::cli::*;
use super::*;

fn node(depth: usize, state: NodeState, focused: bool) -> NodeInfo {
    NodeInfo {
        id: 7,
        parent: None,
        depth,
        title: "build".to_string(),
        profile: "PowerShell".to_string(),
        state,
        idle_ms: 12_400,
        focused,
    }
}

#[test]
fn describe_shows_depth_state_and_focus() {
    assert_eq!(
        describe(&node(0, NodeState::Running, true)),
        "7 build [running, idle 12s] *"
    );
    assert_eq!(
        describe(&node(2, NodeState::Exited { code: Some(1) }, false)),
        "    7 build [exited 1]"
    );
}

#[test]
fn spawn_takes_the_command_after_two_dashes() {
    let cli = Cli::parse_from([
        "lk", "spawn", "--title", "t", "--", "cargo", "test", "--all",
    ]);
    let Command::Spawn(args) = cli.command else {
        panic!("expected spawn");
    };

    assert_eq!(args.place.title.as_deref(), Some("t"));
    assert_eq!(args.command, ["cargo", "test", "--all"]);
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| value.to_string()).collect()
}

fn accounts() -> config::Claude {
    let work = BTreeMap::from([(
        "CLAUDE_CONFIG_DIR".to_string(),
        "/home/me/.claude-work".to_string(),
    )]);

    config::Claude {
        command: strings(&["claude"]),
        accounts: BTreeMap::from([
            ("home".to_string(), BTreeMap::new()),
            ("work".to_string(), work),
        ]),
    }
}

#[test]
fn claude_takes_the_prompt_and_then_the_arguments_after_two_dashes() {
    let cli = Cli::parse_from([
        "lk",
        "claude",
        "--account",
        "work",
        "run",
        "the tests",
        "--",
        "--model",
        "opus",
    ]);
    let Command::Claude(args) = cli.command else {
        panic!("expected claude");
    };

    assert_eq!(args.account.as_deref(), Some("work"));
    assert_eq!(args.prompt, ["run", "the tests"]);
    assert_eq!(args.args, ["--model", "opus"]);
}

#[test]
fn the_new_claude_gets_the_account_of_the_caller() {
    let caller = Some("/home/me/.claude-work".to_string());
    let (command, env) =
        claude_command(&accounts(), None, caller, &strings(&["fix", "it"]), &[]).unwrap();

    assert_eq!(command, ["claude", "fix it"]);
    assert_eq!(env["CLAUDE_CONFIG_DIR"], "/home/me/.claude-work");
}

#[test]
fn a_caller_without_an_account_gives_none() {
    let (command, env) = claude_command(&accounts(), None, None, &[], &[]).unwrap();

    assert_eq!(command, ["claude"]);
    assert!(env.is_empty());
}

#[test]
fn a_named_account_wins_over_the_account_of_the_caller() {
    let caller = Some("/home/me/.claude-work".to_string());
    let (_, home) = claude_command(&accounts(), Some("home"), caller, &[], &[]).unwrap();
    let (_, work) = claude_command(&accounts(), Some("work"), None, &[], &[]).unwrap();

    assert!(home.is_empty());
    assert_eq!(work["CLAUDE_CONFIG_DIR"], "/home/me/.claude-work");
}

#[test]
fn an_unknown_account_names_the_ones_that_exist() {
    let error = claude_command(&accounts(), Some("casa"), None, &[], &[]).unwrap_err();

    assert_eq!(error, "account 'casa' does not exist. Accounts: home, work");
}

#[test]
fn the_arguments_go_before_the_prompt() {
    let (command, _) = claude_command(
        &accounts(),
        None,
        None,
        &strings(&["hello"]),
        &strings(&["--model", "opus"]),
    )
    .unwrap();

    assert_eq!(command, ["claude", "--model", "opus", "hello"]);
}

#[test]
fn move_needs_one_place_and_only_one() {
    let place = |args: &[&str]| {
        let cli = Cli::parse_from([&["lk", "move", "4"], args].concat());
        match cli.command {
            Command::Move { id: 4, to } => to.position(),
            _ => panic!("expected move"),
        }
    };
    assert_eq!(place(&["--parent", "2"]), Position::Parent(2));
    assert_eq!(place(&["--root"]), Position::Root);
    assert_eq!(place(&["--before", "2"]), Position::Before(2));
    assert_eq!(place(&["--after", "2"]), Position::After(2));

    assert!(Cli::try_parse_from(["lk", "move", "4"]).is_err());
    assert!(Cli::try_parse_from(["lk", "move", "4", "--root", "--parent", "2"]).is_err());
    assert!(Cli::try_parse_from(["lk", "move", "4", "--before", "2", "--after", "3"]).is_err());
}

#[test]
fn a_new_tab_can_share_the_screen_with_its_parent() {
    let cli = Cli::parse_from(["lk", "spawn", "--parent", "3", "--split", "below"]);
    let Command::Spawn(args) = cli.command else {
        panic!("expected spawn");
    };
    let spawn = args.place.spawn(Vec::new(), BTreeMap::new()).unwrap();
    assert_eq!((spawn.parent, spawn.split), (Some(3), Some(Side::Below)));

    let cli = Cli::parse_from(["lk", "claude", "--parent", "3", "--split", "right", "go"]);
    let Command::Claude(args) = cli.command else {
        panic!("expected claude");
    };
    assert!(matches!(args.place.split, Some(SplitSide::Right)));

    for (name, side) in [("left", Side::Left), ("above", Side::Above)] {
        let cli = Cli::parse_from(["lk", "spawn", "--split", name]);
        let Command::Spawn(args) = cli.command else {
            panic!("expected spawn");
        };
        assert_eq!(args.place.split.map(Side::from), Some(side));
    }

    // A tab at the top level has no parent to share the screen with.
    assert!(Cli::try_parse_from(["lk", "spawn", "--root", "--split", "right"]).is_err());
    assert!(Cli::try_parse_from(["lk", "spawn", "--split", "middle"]).is_err());
}

#[test]
fn ask_takes_a_tab_and_an_optional_text() {
    let cli = Cli::parse_from(["lk", "ask", "8", "is", "it", "done?"]);
    let Command::Ask(args) = cli.command else {
        panic!("expected ask");
    };
    assert_eq!((args.id, args.text.join(" ").as_str()), (8, "is it done?"));
    assert_eq!((args.idle, args.timeout, args.lines), (3.0, 100.0, 40));

    let cli = Cli::parse_from(["lk", "ask", "8"]);
    let Command::Ask(args) = cli.command else {
        panic!("expected ask");
    };
    assert!(args.text.is_empty());
}

#[test]
fn the_seen_file_has_the_window_and_the_tab_in_its_name() {
    let path = seen_path("lkterm-123", 8);

    assert_eq!(path.file_name().unwrap(), "lkterm-123-tab-8.seen");
    assert_eq!(
        seen_path(r"..\x/lkterm", 1).file_name().unwrap(),
        "xlkterm-tab-1.seen"
    );
}

#[test]
fn cli_definition_is_valid() {
    use clap::CommandFactory;
    Cli::command().debug_assert();
}
