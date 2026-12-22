//! Workspaces, and tabs that open again.

use super::*;

/// A folder of workspaces for one test, empty at the start.
fn workspaces(test: &str) -> crate::data::tabs::workspace::Store {
    let dir = std::env::temp_dir().join(format!(
        "lkterm-test-workspaces-{test}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);

    crate::data::tabs::workspace::Store::at(dir)
}

#[test]
fn a_workspace_opens_its_shells_and_its_sleeping_claudes_again() {
    use crate::data::tabs::split::Side;

    let store = workspaces("restore");
    let mut window = with_fake_shell("ws-save");
    window.app.store = Some(store.clone());
    let first = window.app.active.unwrap();
    let shell = window
        .app
        .open(
            Some(first),
            0,
            window.app.profiles[0].launch(&[], Some("/tmp")),
            Some("api".to_string()),
            false,
        )
        .unwrap();
    window.settle();
    window.wait_for(shell, "started:");
    let claude = window.open_shell("claude");
    window.claude(claude, lkterm_ipc::AgentEvent::Done, "s-9");
    window.app.splits.dock(claude, shell, Side::Right);

    // The window has no workspace: the name in the tree says "abas".
    window.click("abas");
    window.click("Salvar abas como workspace…");
    window.ask(Message::Workspace(workspace::Message::Input(
        "trabalho".to_string(),
    )));
    window.ask(Message::Workspace(workspace::Message::Submit));
    assert_eq!(store.names(), ["trabalho"]);
    assert!(window.shows("trabalho"));
    assert!(window.app.title().contains("trabalho"));

    let saved = store.load("trabalho");
    assert_eq!(window.app.saved(), Some(&saved));
    assert_eq!(saved.tabs.len(), 3);
    assert_eq!(saved.tabs[1].parent, Some(first));
    assert_eq!(saved.tabs[1].cwd.as_deref(), Some("/tmp"));
    assert_eq!(
        saved.tabs[2]
            .claude
            .as_ref()
            .map(|claude| claude.session.as_str()),
        Some("s-9")
    );
    assert_eq!(saved.splits.len(), 1);

    // A change of the tabs writes the file again.
    window.ask(Message::Select(shell));
    assert_eq!(store.load("trabalho").active, Some(shell));

    // Another window opens the same tabs.
    let mut again = with_fake_shell("ws-open");
    again.app.store = Some(store.clone());
    let before = again.app.tabs.len();
    let active = again.app.restore(&store.load("trabalho")).unwrap();
    again.settle();
    assert_eq!(again.app.tabs.len(), before + 3);
    let tree = again.app.tree.flatten();
    let (shell2, _) = tree[2];
    let (claude2, _) = tree[3];
    assert_eq!(active, shell2);
    assert_eq!(again.app.tree.parent(shell2), Some(tree[1].0));
    assert_eq!(again.app.tabs[&shell2].title(), "api");
    assert_eq!(
        again.app.tabs[&shell2].launch.cwd,
        Some(std::path::PathBuf::from("/tmp"))
    );
    again.wait_for(shell2, "started:");
    assert_eq!(again.app.splits.shown_with(shell2), [shell2, claude2]);

    // The Claude sleeps until the user opens it.
    assert_eq!(again.state(claude2), NodeState::Sleeping);
    again.click("claude");
    assert_eq!(again.state(claude2), NodeState::Running);
    again.wait_for(claude2, "started:-c claude --resume s-9;");
    assert_eq!(
        again.app.tabs[&claude2]
            .launch
            .env
            .get("CLAUDE_CONFIG_DIR")
            .map(String::as_str),
        Some("/home/me/.claude-work")
    );
}

#[test]
fn the_account_of_a_workspace_goes_to_its_new_tabs() {
    let store = workspaces("account");
    let mut window = with_fake_shell("ws-account");
    window.app.store = Some(store.clone());
    window.app.accounts = std::collections::BTreeMap::from([(
        "work".to_string(),
        std::collections::BTreeMap::from([(
            "CLAUDE_CONFIG_DIR".to_string(),
            "/home/me/.claude-work".to_string(),
        )]),
    )]);
    window.ask(Message::Workspace(workspace::Message::New));
    window.ask(Message::Workspace(workspace::Message::Input(
        "casa".to_string(),
    )));
    window.ask(Message::Workspace(workspace::Message::Submit));

    window.click("casa");
    window.click("Conta do Claude…");
    window.click("work");
    assert_eq!(store.load("casa").account.as_deref(), Some("work"));

    let id = window.open_shell("nova");
    assert_eq!(
        window.app.tabs[&id]
            .launch
            .env
            .get("CLAUDE_CONFIG_DIR")
            .map(String::as_str),
        Some("/home/me/.claude-work")
    );
}

#[test]
fn a_bad_or_taken_name_makes_no_workspace() {
    let store = workspaces("names");
    store
        .save("Estudos", &crate::data::tabs::workspace::Saved::default())
        .unwrap();
    let mut window = with_fake_shell("ws-names");
    window.app.store = Some(store.clone());

    window.ask(Message::Workspace(workspace::Message::New));
    for (name, error) in [
        ("a/b", "Use letras, números, espaços, - e _, até 40."),
        ("estudos", "Já existe um workspace com esse nome."),
    ] {
        window.ask(Message::Workspace(workspace::Message::Input(
            name.to_string(),
        )));
        window.ask(Message::Workspace(workspace::Message::Submit));
        assert!(window.shows(error), "{name}");
    }
    assert!(window.app.workspace.is_none());

    // Escape closes the field.
    window.ask(Message::Cancel);
    assert!(window.app.naming.is_none());
}

#[test]
fn a_closed_tab_opens_again_with_its_children_and_its_claude() {
    use lkterm_ipc::AgentEvent::Done;

    let mut window = with_fake_shell("reopen");
    let mother = window.open_shell("mae");
    let child = window
        .app
        .open(
            Some(mother),
            0,
            window.app.profiles[0].launch(&[], Some("/tmp")),
            Some("filha".to_string()),
            false,
        )
        .unwrap();
    window.wait_for(child, "started:");
    window.claude(child, Done, "s-9");

    window.ask(Message::Close(child));
    window.ask(Message::Close(mother));
    assert_eq!(window.tree().len(), 1);

    window.ask(Message::Reopen);
    let mother = window.app.active.unwrap();
    assert_eq!(window.title(mother), "mae");
    window.ask(Message::Reopen);
    let child = window.app.active.unwrap();
    assert_eq!(window.title(child), "filha");
    // Its mother has another number now, and it finds her.
    assert_eq!(window.app.tree.parent(child), Some(mother));
    window.wait_for(child, "started:-c claude --resume s-9;");

    // Closed together, they come back together.
    window.ask(Message::Close(mother));
    window.ask(Message::Reopen);
    assert_eq!(window.tree().len(), 3);
    let mother = window.app.active.unwrap();
    assert!(window.app.tree.has_children(mother));
    assert_eq!(window.keys(), [Keys::Terminal(mother)]);

    // `lk close` is not the user, and there is nothing more to open.
    window.lk(Request::Close { id: mother });
    window.ask(Message::Reopen);
    assert_eq!(window.tree().len(), 1);
}
