//! The terminal of a new tab.

use super::*;

/// A window with one tab and two profiles: "sh" and "outro".
fn with_two_profiles() -> Window {
    let mut window = Window::with_tabs(&["um"]);
    window
        .app
        .profiles
        .push(Profile::native("outro", "/bin/sh"));
    window.settle();

    window
}

#[test]
fn the_settings_page_sets_the_terminal_of_a_new_tab() {
    let mut window = with_two_profiles();
    let profile_of = |window: &Window, id: NodeId| window.app.tabs[&id].profile;
    assert_eq!(window.app.default_profile(), 0);

    // The list of profiles for a new tab is not in the tree any more.
    assert!(!window.shows("nova aba"));

    window.ask(Message::Settings(settings::Message::Toggle));
    assert!(window.shows("terminal padrão"));
    window.click("outro");
    assert_eq!(window.app.prefs.default_profile.as_deref(), Some("outro"));
    assert_eq!(window.app.default_profile(), 1);
    // The page stays open: the user can change more.
    assert!(window.app.settings.open);
    window.picture("settings-terminal");

    // The button of the tree and the shortcut open a tab with that one.
    window.click("+");
    assert_eq!(window.tree(), [(1, 0), (2, 0)]);
    assert_eq!(profile_of(&window, 2), 1);
    assert_eq!(window.keys(), [Keys::Terminal(2)]);
    window.ask(Message::New {
        profile: None,
        child: false,
    });
    assert_eq!(profile_of(&window, 3), 1);

    // A child has the profile of its parent, not the default one.
    window.click("um");
    window.ask(Message::New {
        profile: None,
        child: true,
    });
    assert_eq!(window.app.tree.parent(4), Some(1));
    assert_eq!(profile_of(&window, 4), 0);

    // A tab from `lk` without a parent gets the default one too.
    let (response, _) = window.app.answer(Request::Spawn(lkterm_ipc::Spawn {
        parent: None,
        profile: None,
        title: None,
        cwd: None,
        command: vec![],
        focus: false,
        env: Default::default(),
        split: None,
    }));
    assert!(matches!(response, Response::Spawned { id: 5 }));
    assert_eq!(profile_of(&window, 5), 1);

    // A profile that is gone gives the first one.
    window.app.prefs.default_profile = Some("removido".to_string());
    assert_eq!(window.app.default_profile(), 0);
}

#[test]
fn the_menu_has_a_page_to_choose_the_terminal() {
    let mut window = with_two_profiles();
    window.open(None, "dois");
    window.settle();

    window.right_click("dois");
    assert!(window.shows("Nova aba") && window.shows("Nova filha"));
    assert!(!window.shows("Nova aba outro"));

    // The item shows the other page of the same menu, at the same place.
    let position = window.app.menu.map(|menu| menu.position);
    window.click("Escolher terminal…");
    assert_eq!(window.app.menu.map(|menu| menu.page), Some(Page::Profiles));
    assert_eq!(window.app.menu.map(|menu| menu.position), position);
    assert!(window.shows("Nova aba sh") && window.shows("Nova filha outro"));
    window.picture("menu-profiles");

    // And back.
    window.click("‹ Voltar");
    assert_eq!(window.app.menu.map(|menu| menu.page), Some(Page::Main));
    assert!(window.shows("Escolher terminal…"));

    // A child of the tab of the menu, with the chosen profile.
    window.click("Escolher terminal…");
    window.click("Nova filha outro");
    assert!(window.app.menu.is_none());
    assert_eq!(window.tree(), [(1, 0), (2, 0), (3, 1)]);
    assert_eq!(window.app.tabs[&3].profile, 1);
    assert_eq!(window.keys(), [Keys::Terminal(3)]);

    // A tab at the top level with the chosen profile, from the free part
    // of the tree.
    window.press_at(window.below_the_tabs(), mouse::Button::Right);
    window.click("Escolher terminal…");
    window.click("Nova aba outro");
    assert_eq!(window.tree(), [(1, 0), (2, 0), (3, 1), (4, 0)]);
    assert_eq!(window.app.tabs[&4].profile, 1);

    // "Nova filha" alone: the profile of the parent.
    window.right_click("dois");
    window.click("Nova filha");
    assert_eq!(window.app.tree.parent(5), Some(2));
    assert_eq!(window.app.tabs[&5].profile, 0);

    // Escape closes the menu on the page of profiles too.
    window.right_click("dois");
    window.click("Escolher terminal…");
    window.ask(Message::MenuClose);
    assert!(window.app.menu.is_none());
}
