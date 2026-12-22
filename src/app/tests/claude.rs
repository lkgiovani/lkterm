//! The sleep of a Claude, and what it needs from the user.

use super::*;

#[test]
fn a_tab_of_claude_sleeps_from_its_menu_and_wakes_up_in_the_same_conversation() {
    use lkterm_ipc::AgentEvent::{Done, Started, Working};

    let mut window = with_fake_shell("menu");
    let id = window.open_shell("claude");
    window.ask(Message::Select(id));
    window.lk(Request::Send {
        id,
        text: "echo marca\n".to_string(),
    });
    window.wait_for(id, "marca");

    // Without Claude there is nothing to start again: no sleep.
    window.right_click("claude");
    assert!(!window.shows("Dormir"));
    window.ask(Message::MenuClose);

    // A Claude that works cannot sleep now.
    window.claude(id, Started, "s-1");
    window.claude(id, Working, "s-1");
    window.right_click("claude");
    assert!(window.shows("Dormir"));
    window.click("Dormir");
    assert_eq!(window.state(id), NodeState::Running);
    window.ask(Message::MenuClose);

    // It finished its answer: now it can.
    window.claude(id, Done, "s-1");
    window.right_click("claude");
    window.click("Dormir");
    assert_eq!(window.state(id), NodeState::Sleeping);
    assert_eq!(window.app.tabs[&id].marker(), sidebar::Marker::Sleeping);
    // The tab keeps its text, and says how to wake it up.
    assert!(window.app.tabs[&id].term.text(None).contains("marca"));
    assert!(window.shows("Esta aba está dormindo. O Claude volta na mesma conversa."));

    window.click("Acordar");
    assert_eq!(window.state(id), NodeState::Running);
    window.wait_for(id, "started:-c claude --resume s-1;");
    assert!(!window.shows("Acordar"));
    assert_eq!(window.keys(), [Keys::Terminal(id)]);
    // The new program has the account of the Claude that slept.
    let tab = &window.app.tabs[&id];
    assert_eq!(
        tab.launch.env.get("CLAUDE_CONFIG_DIR").map(String::as_str),
        Some("/home/me/.claude-work")
    );
    assert_eq!(tab.launch.cwd, Some(std::path::PathBuf::from("/tmp")));
    // The woken Claude can sleep again.
    assert_eq!(
        tab.resumable().map(|session| session.id.as_str()),
        Some("s-1")
    );
}

#[test]
fn a_tab_of_claude_sleeps_after_a_time_out_of_sight() {
    use lkterm_ipc::AgentEvent::{Done, Working};

    let mut window = with_fake_shell("idle");
    let shown = window.app.active.unwrap();
    let hidden = window.open_shell("escondida");
    let busy = window.open_shell("ocupada");
    window.claude(shown, Done, "s-1");
    window.claude(hidden, Done, "s-2");
    window.claude(busy, Working, "s-3");

    let now = Instant::now();
    window.app.sleep_idle(now);
    assert_eq!(window.state(hidden), NodeState::Running);

    // Half an hour later: only the tab out of sight with a Claude that
    // waits sleeps.
    window
        .app
        .sleep_idle(now + std::time::Duration::from_secs(31 * 60));
    assert_eq!(window.state(hidden), NodeState::Sleeping);
    assert_eq!(window.state(shown), NodeState::Running);
    assert_eq!(window.state(busy), NodeState::Running);

    // The user opens it: it wakes up.
    window.click("escondida");
    assert_eq!(window.state(hidden), NodeState::Running);
    window.wait_for(hidden, "started:-c claude --resume s-2;");
}

#[test]
fn the_user_chooses_the_time_before_a_tab_sleeps() {
    let mut window = with_fake_shell("never");
    let hidden = window.open_shell("escondida");
    window.claude(hidden, lkterm_ipc::AgentEvent::Done, "s-1");

    window.ask(Message::Settings(settings::Message::Toggle));
    window.click("Nunca");
    assert_eq!(window.app.prefs.sleep_after(), None);
    window
        .app
        .sleep_idle(Instant::now() + std::time::Duration::from_secs(24 * 3600));
    assert_eq!(window.state(hidden), NodeState::Running);

    window.click("10 min");
    window
        .app
        .sleep_idle(Instant::now() + std::time::Duration::from_secs(11 * 60));
    assert_eq!(window.state(hidden), NodeState::Sleeping);
}

#[test]
fn the_lk_command_puts_a_branch_to_sleep_and_wakes_a_tab_up() {
    use lkterm_ipc::AgentEvent::Done;

    let mut window = with_fake_shell("branch");
    let parent = window.open_shell("mãe");
    let child = window
        .app
        .open(
            Some(parent),
            0,
            window.app.profiles[0].launch(&[], None),
            None,
            false,
        )
        .unwrap();
    window.settle();
    window.wait_for(child, "started:");
    window.claude(child, Done, "s-2");

    // The parent has no Claude: only its child sleeps.
    assert!(matches!(
        window.lk(Request::Sleep {
            id: parent,
            branch: false
        }),
        Response::Error { .. }
    ));
    assert_eq!(
        window.lk(Request::Sleep {
            id: parent,
            branch: true
        }),
        Response::Done
    );
    assert_eq!(window.state(child), NodeState::Sleeping);
    assert_eq!(window.state(parent), NodeState::Running);

    // A text for a sleeping tab wakes it up, and asks to send it again.
    let Response::Error { message } = window.lk(Request::Send {
        id: child,
        text: "oi".to_string(),
    }) else {
        panic!("a sleeping tab took a text");
    };
    assert!(message.contains("asleep"), "{message}");
    assert_eq!(window.state(child), NodeState::Running);
    window.wait_for(child, "started:-c claude --resume s-2;");

    assert_eq!(
        window.lk(Request::Sleep {
            id: child,
            branch: false
        }),
        Response::Done
    );
    assert_eq!(window.lk(Request::Wake { id: child }), Response::Done);
    assert_eq!(window.state(child), NodeState::Running);
}

#[test]
fn a_claude_that_was_stopped_from_outside_leaves_its_tab_asleep() {
    use lkterm_ipc::AgentEvent::{Done, Ended};

    let mut window = with_fake_shell("crash");
    let crashed = window.open_shell("caiu");
    window.claude(crashed, Done, "s-1");
    window.app.tabs.get_mut(&crashed).unwrap().exit_code = Some(1);
    let task = window.app.on_exit(crashed);
    window.run(task);
    assert_eq!(window.state(crashed), NodeState::Sleeping);

    // A Claude that ended as usual leaves nothing to start again: the shell
    // that the user ends closes its tab.
    let ended = window.open_shell("saiu");
    window.claude(ended, Done, "s-2");
    window.claude(ended, Ended, "s-2");
    window.app.tabs.get_mut(&ended).unwrap().exit_code = Some(1);
    let task = window.app.on_exit(ended);
    window.run(task);
    assert!(!window.app.tabs.contains_key(&ended));

    // Nor does a shell that the user ends with `exit`.
    let typed = window.open_shell("exit");
    window.claude(typed, Done, "s-3");
    window.app.tabs.get_mut(&typed).unwrap().exit_code = Some(0);
    let task = window.app.on_exit(typed);
    window.run(task);
    assert!(!window.app.tabs.contains_key(&typed));
}

#[test]
fn a_claude_that_needs_the_user_has_a_mark_and_a_shortcut() {
    use attention::Attention::{Asking, Finished};
    use lkterm_ipc::AgentEvent::{Done, Waiting, Working};
    use sidebar::Marker;

    let mut window = with_fake_shell("attention");
    let first = window.app.active.unwrap();
    let done = window.open_shell("pronto");
    let asks = window.open_shell("pergunta");
    let of = |window: &Window, id| window.app.tabs[&id].attention;

    // The user looks at the tab: nothing to tell.
    window.claude(first, Working, "s-0");
    window.claude(first, Done, "s-0");
    assert_eq!(of(&window, first), None);

    window.claude(done, Working, "s-1");
    window.claude(done, Done, "s-1");
    window.claude(asks, Working, "s-2");
    window.claude(asks, Waiting, "s-2");
    assert_eq!(window.app.tabs[&done].marker(), Marker::Finished);
    assert_eq!(window.app.tabs[&asks].marker(), Marker::Asking);
    assert!(window.shows("◆") && window.shows("!"));
    window.picture("attention");

    // The one that asks goes first. A look is not an answer: a key is.
    window.ask(Message::NextAttention);
    assert_eq!(window.app.active, Some(asks));
    assert_eq!(of(&window, asks), Some(Asking));
    window.step(simulator::typewrite("y").collect());
    assert_eq!(of(&window, asks), None);
    window.ask(Message::NextAttention);
    assert_eq!(window.app.active, Some(done));
    assert_eq!(of(&window, done), None);
    window.ask(Message::NextAttention);
    assert_eq!(window.app.active, Some(done));

    // In another program, the user does not see the tab on screen.
    window.ask(Message::WindowFocus(false));
    window.claude(done, Working, "s-1");
    window.claude(done, Done, "s-1");
    assert_eq!(of(&window, done), Some(Finished));
    let notice = window.app.notice(done).unwrap();
    assert_eq!(
        (notice.title.as_str(), notice.text),
        ("pronto", "O Claude terminou.")
    );
    window.claude(asks, Waiting, "s-2");
    let notified = |window: &Window| window.app.notified.iter().copied().collect::<Vec<_>>();
    assert_eq!(notified(&window), [done, asks]);

    // The notification goes away with the reason for it.
    window.ask(Message::WindowFocus(true));
    assert_eq!(of(&window, done), None);
    assert_eq!(notified(&window), [asks]);
    window.ask(Message::OpenNotified(asks));
    assert_eq!(window.app.active, Some(asks));
    window.ask(Message::Close(asks));
    assert!(notified(&window).is_empty());

    // The notification of a tab that closed does no harm.
    window.ask(Message::OpenNotified(asks));

    window.app.prefs.notifications = false;
    window.ask(Message::WindowFocus(false));
    window.claude(done, Waiting, "s-1");
    assert!(notified(&window).is_empty());
}

#[test]
fn an_answer_that_lk_reads_or_that_sleeps_keeps_the_right_mark() {
    use attention::Attention::Finished;
    use lkterm_ipc::AgentEvent::Done;

    let mut window = with_fake_shell("attention-lk");
    let id = window.open_shell("filha");
    window.claude(id, Done, "s-1");
    assert_eq!(window.app.tabs[&id].attention, Some(Finished));

    // The tab falls asleep by itself: the answer is still not seen.
    window
        .app
        .sleep_idle(Instant::now() + std::time::Duration::from_secs(3600));
    assert_eq!(window.state(id), NodeState::Sleeping);
    assert_eq!(window.app.tabs[&id].attention, Some(Finished));

    // Another Claude reads it.
    window.lk(Request::Read { id, lines: None });
    assert_eq!(window.app.tabs[&id].attention, None);
}
