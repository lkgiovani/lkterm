//! Tabs that share the screen.

use super::*;

#[test]
fn the_menu_of_the_terminal_splits_the_screen_with_a_new_child() {
    let mut window = Window::with_tabs(&["um"]);

    window.press_at(window.in_terminal(0.5, 0.5), mouse::Button::Right);
    assert!(matches!(
        window.app.menu,
        Some(Menu {
            target: Target::Terminal {
                in_split: false,
                ..
            },
            ..
        })
    ));
    window.click("Dividir à direita");

    // The new tab is a child, it is beside its parent, and it has the keys.
    assert_eq!(window.tree(), [(1, 0), (2, 1)]);
    assert_eq!(window.on_screen(), [1, 2]);
    assert_eq!(window.app.active, Some(2));
    assert_eq!(window.keys(), [Keys::Terminal(2)]);
    window.picture("split-right");

    // A press on the other pane gives it the keys.
    window.press_at(window.in_terminal(0.25, 0.5), mouse::Button::Left);
    assert_eq!(window.app.active, Some(1));
    assert_eq!(window.on_screen(), [1, 2]);
    assert_eq!(window.keys(), [Keys::Terminal(1)]);

    // The pane on the left gets a pane below it.
    window.ask(Message::Split {
        tab: None,
        side: Side::Below,
    });
    assert_eq!(window.tree(), [(1, 0), (2, 1), (3, 1)]);
    assert_eq!(window.on_screen(), [1, 2, 3]);
    assert_eq!(window.keys(), [Keys::Terminal(3)]);
    window.picture("split-three");

    // The menu of a pane is for that pane, also when another one had the keys.
    window.press_at(window.in_terminal(0.75, 0.5), mouse::Button::Right);
    assert_eq!(window.app.active, Some(2));
    window.click("Tirar da divisão");
    // That tab leaves the screen. The other two stay there together.
    assert_eq!(window.on_screen(), [1, 3]);
    assert_eq!(window.keys(), [Keys::Terminal(1)]);

    window.ask(Message::Select(2));
    assert_eq!(window.on_screen(), [2]);
    assert_eq!(window.keys(), [Keys::Terminal(2)]);
}

#[test]
fn a_tab_that_exists_joins_the_tab_on_screen() {
    let mut window = Window::with_tabs(&["um", "dois"]);

    window.right_click("dois");
    window.click("Mostrar abaixo da aba atual");

    assert_eq!(window.on_screen(), [1, 2]);
    assert_eq!(window.app.active, Some(2));
    assert_eq!(window.keys(), [Keys::Terminal(2)]);
    // The tree did not change: a split is not a place in the tree.
    assert_eq!(window.tree(), [(1, 0), (2, 0)]);
    window.picture("split-below");
}

#[test]
fn a_split_and_a_tab_alone_take_turns_on_screen() {
    let mut window = Window::with_tabs(&["um", "outra"]);
    window.ask(Message::Split {
        tab: None,
        side: Side::Right,
    });

    for _ in 0..2 {
        window.click("outra");
        assert_eq!(window.on_screen(), [2]);
        assert_eq!(window.keys(), [Keys::Terminal(2)]);

        window.click("um");
        assert_eq!(window.on_screen(), [1, 3]);
        assert_eq!(window.keys(), [Keys::Terminal(1)]);
    }

    // The same with the settings page between them.
    window.ask(Message::Settings(settings::Message::Toggle));
    window.click("um");
    assert_eq!(window.keys(), [Keys::Terminal(1)]);
}

#[test]
fn each_tab_has_the_size_of_its_place_on_screen() {
    let mut window = Window::with_tabs(&["um", "outra"]);
    let full = window.sizes[&1];
    // A tab that is alone on screen gives its size to the tabs to come.
    assert_eq!(window.app.layout, Some(full));

    window.ask(Message::Split {
        tab: None,
        side: Side::Right,
    });
    let pane = window.sizes[&1];
    assert!(window.have_size(&[3], pane));
    assert!(pane.width < full.width / 2.0 && pane.height < full.height);
    // The size of a pane is not the size of the tabs to come.
    assert_eq!(window.app.layout, Some(full));

    window.click("outra");
    window.ask(Message::Split {
        tab: None,
        side: Side::Right,
    });
    assert!(window.have_size(&[2, 4], pane));

    // The window gets smaller while the second split is on screen. The
    // first split gets the new size when it comes back.
    window.size = Size::new(800.0, 500.0);
    window.settle();
    let smaller = window.sizes[&2];
    assert!(smaller.width < pane.width - 50.0 && smaller.height < pane.height - 50.0);
    assert!(window.have_size(&[1, 3], pane));

    window.click("um");
    assert!(window.have_size(&[1, 3], smaller));
}

#[test]
fn a_tab_that_leaves_a_split_gets_the_size_of_the_full_area() {
    let mut window = Window::with_tabs(&["um", "outra"]);
    let full = window.sizes[&1];
    window.ask(Message::Split {
        tab: None,
        side: Side::Right,
    });
    assert!(window.sizes[&1].width < full.width / 2.0);

    // The other tab of the split goes away while another tab is on screen.
    window.click("outra");
    window.ask(Message::Close(3));
    assert!(window.app.splits.group_of(1).is_none());

    window.click("um");
    assert_eq!(window.sizes[&1], full);
    assert_eq!(window.keys(), [Keys::Terminal(1)]);
}

#[test]
fn the_line_between_two_panes_moves_with_the_mouse() {
    let mut window = Window::with_tabs(&["um"]);
    window.ask(Message::Split {
        tab: None,
        side: Side::Right,
    });
    let ratio = |window: &Window| match window.app.splits.group_of(1).unwrap().panes.layout() {
        pane_grid::Node::Split { ratio, .. } => *ratio,
        pane_grid::Node::Pane(_) => panic!("a split has a line"),
    };
    assert_eq!(ratio(&window), 0.5);
    let before = window.sizes[&1];

    window.point_at(window.in_terminal(0.5, 0.5));
    window.step(vec![Event::Mouse(mouse::Event::ButtonPressed(
        mouse::Button::Left,
    ))]);
    window.point_at(window.in_terminal(0.4, 0.5));
    window.point_at(window.in_terminal(0.3, 0.5));
    window.step(vec![Event::Mouse(mouse::Event::ButtonReleased(
        mouse::Button::Left,
    ))]);

    assert!(
        (ratio(&window) - 0.3).abs() < 0.02,
        "ratio: {}",
        ratio(&window)
    );
    assert!(window.sizes[&1].width < before.width && window.sizes[&2].width > before.width);
    // The press on the line gave the keys to no other pane.
    assert_eq!(window.app.active, Some(2));
    assert_eq!(window.keys(), [Keys::Terminal(2)]);
}

#[test]
fn a_closed_tab_leaves_its_split() {
    let mut window = Window::with_tabs(&["um"]);
    window.ask(Message::Split {
        tab: None,
        side: Side::Right,
    });
    window.ask(Message::Split {
        tab: None,
        side: Side::Below,
    });
    assert_eq!(window.tree(), [(1, 0), (2, 1), (3, 2)]);
    assert_eq!(window.on_screen(), [1, 2, 3]);

    // A tab without the keys goes away. The keys stay where they were.
    window.ask(Message::Select(2));
    window.ask(Message::Close(3));
    assert_eq!(window.on_screen(), [1, 2]);
    assert_eq!(window.keys(), [Keys::Terminal(2)]);

    // The tab that goes away is the one with the keys. The other one stays
    // on screen, alone, with the keys.
    window.ask(Message::CloseActive);
    assert_eq!(window.app.active, Some(1));
    assert_eq!(window.on_screen(), [1]);
    assert!(window.app.splits.group_of(1).is_none());
    assert_eq!(window.keys(), [Keys::Terminal(1)]);
}

#[test]
fn a_tab_in_a_split_is_seen_when_the_split_is_on_screen() {
    let mut window = Window::with_tabs(&["um", "outra"]);
    window.ask(Message::Split {
        tab: None,
        side: Side::Right,
    });
    let output = |window: &mut Window, id| {
        let wakeup =
            iced_term::BackendCommand::ProcessAlacrittyEvent(iced_term::AlacrittyEvent::Wakeup);
        window.ask(Message::Terminal(iced_term::Event::BackendCall(id, wakeup)));
    };

    // Tab 3 has the keys. Tab 1 is beside it, so its output is seen.
    output(&mut window, 1);
    assert!(!window.app.tabs[&1].unread);

    window.ask(Message::Select(2));
    output(&mut window, 1);
    output(&mut window, 3);
    assert!(window.app.tabs[&1].unread && window.app.tabs[&3].unread);

    // The split comes back on screen: both are seen.
    window.ask(Message::Select(1));
    assert!(!window.app.tabs[&1].unread && !window.app.tabs[&3].unread);
}

#[test]
fn a_tab_from_the_lk_command_joins_its_parent_and_takes_no_keys() {
    let mut window = Window::with_tabs(&["um"]);
    let child = window.open(Some(1), "filha");
    window.app.splits.dock(child, 1, Side::Below);
    let task = window.app.focus_active();
    window.run(task);
    window.settle();

    assert_eq!(window.on_screen(), [1, 2]);
    assert_eq!(window.app.active, Some(1));
    assert_eq!(window.keys(), [Keys::Terminal(1)]);
}
