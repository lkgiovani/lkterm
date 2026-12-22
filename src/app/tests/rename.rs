//! The title of a tab.

use super::*;

#[test]
fn the_menu_of_a_tab_renames_it() {
    let mut window = Window::with_tabs(&["um", "dois"]);
    assert_eq!(window.keys(), [Keys::Terminal(1)]);

    window.right_click("dois");
    assert!(matches!(
        window.app.menu,
        Some(Menu {
            target: Target::Tab { id: 2, .. },
            ..
        })
    ));
    window.click("Renomear aba");

    // The field has the title of the tab, and the keys. The menu is closed.
    assert!(window.app.menu.is_none());
    let rename = window.app.rename.as_ref().unwrap();
    assert_eq!((rename.id, rename.title.as_str()), (2, "dois"));
    assert_eq!(window.keys(), [Keys::Field]);
    window.picture("rename");

    // The old title is selected, so the first key takes its place. The tab
    // keeps its title until the user accepts the new one.
    window.step(simulator::typewrite("api").collect());
    assert_eq!(window.app.rename.as_ref().unwrap().title, "api");
    assert_eq!(window.title(2), "dois");

    window.tap(Named::Enter);

    assert!(window.app.rename.is_none());
    assert_eq!(window.title(2), "api");
    assert!(window.shows("api") && !window.shows("dois"));
    // The terminal on screen has the keys again.
    assert_eq!(window.keys(), [Keys::Terminal(1)]);
}

#[test]
fn spaces_around_a_title_are_not_part_of_it() {
    let mut window = Window::with_tabs(&["um"]);
    window.ask(Message::Rename(None));
    window.ask(Message::RenameInput("  servidor ".to_string()));

    window.tap(Named::Enter);

    assert_eq!(window.title(1), "servidor");
}

#[test]
fn an_empty_title_gives_the_tab_its_first_title_again() {
    let mut window = Window::with_tabs(&["um"]);

    window.ask(Message::Rename(Some(1)));
    window.ask(Message::RenameInput(String::new()));
    window.ask(Message::RenameSubmit);

    assert_eq!(window.title(1), "sh");
}

#[test]
fn another_action_leaves_the_rename_without_a_change() {
    let mut window = Window::with_tabs(&["um", "dois"]);
    window.ask(Message::Rename(Some(1)));
    window.ask(Message::RenameInput("outro".to_string()));

    window.click("dois");

    assert!(window.app.rename.is_none());
    assert_eq!(window.title(1), "um");
    assert_eq!(window.app.active, Some(2));
    assert_eq!(window.keys(), [Keys::Terminal(2)]);

    // A press on the terminal does the same.
    window.ask(Message::Rename(Some(1)));
    assert_eq!(window.keys(), [Keys::Field]);
    window.press_at(window.in_terminal(0.5, 0.5), mouse::Button::Left);
    assert!(window.app.rename.is_none());
    assert_eq!(window.keys(), [Keys::Terminal(2)]);
}

#[test]
fn the_output_of_a_program_does_not_end_the_rename() {
    let mut window = Window::with_tabs(&["um"]);
    window.ask(Message::Rename(Some(1)));

    let wakeup =
        iced_term::BackendCommand::ProcessAlacrittyEvent(iced_term::AlacrittyEvent::Wakeup);
    window.ask(Message::Terminal(iced_term::Event::BackendCall(1, wakeup)));

    assert!(window.app.rename.is_some());
    assert_eq!(window.keys(), [Keys::Field]);
}

#[test]
fn escape_leaves_the_rename_and_the_move() {
    let escape = Event::Keyboard(keyboard::Event::KeyPressed {
        key: Key::Named(Named::Escape),
        modified_key: Key::Named(Named::Escape),
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        location: keyboard::Location::Standard,
        modifiers: keyboard::Modifiers::empty(),
        text: None,
        repeat: false,
    });
    let message = cancel_events(escape, event::Status::Ignored, window::Id::unique());
    assert!(matches!(message, Some(Message::Cancel)));

    let mut window = Window::with_tabs(&["um", "dois"]);
    window.ask(Message::Move(Some(2)));
    window.ask(Message::Cancel);
    assert_eq!(window.app.moving, None);
    assert_eq!(window.tree(), [(1, 0), (2, 0)]);
    assert_eq!(window.keys(), [Keys::Terminal(1)]);

    window.ask(Message::Rename(None));
    window.ask(Message::RenameInput("outro".to_string()));
    window.ask(Message::Cancel);
    assert_eq!(window.title(1), "um");
    assert_eq!(window.keys(), [Keys::Terminal(1)]);
}
