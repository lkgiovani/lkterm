//! The place of a tab in the tree.

use super::*;

#[test]
fn a_press_on_another_tab_makes_it_the_parent() {
    let mut window = Window::with_tabs(&["um", "dois", "três"]);

    window.right_click("três");
    window.click("Mover para outra aba…");

    assert_eq!(window.app.moving, Some(3));
    assert!(window.shows("Mover a aba 3"));
    // No program gets a key while the user chooses.
    assert_eq!(window.keys(), []);
    window.picture("move");

    window.click("dois");

    // The press named the parent. It did not select that tab.
    assert_eq!(window.tree(), [(1, 0), (2, 0), (3, 1)]);
    assert_eq!(window.app.moving, None);
    assert_eq!(window.app.active, Some(1));
    assert!(!window.shows("Mover a aba 3"));
    assert_eq!(window.keys(), [Keys::Terminal(1)]);
}

#[test]
fn a_parent_goes_below_its_own_child() {
    let mut window = Window::with_tabs(&["um"]);
    window.open(Some(1), "dois");
    window.open(Some(1), "três");

    window.right_click("um");
    window.click("Mover para outra aba…");
    window.click("dois");

    // The child takes the place of the parent. The other child stays with
    // the tab that moved.
    assert_eq!(window.tree(), [(2, 0), (1, 1), (3, 2)]);
}

#[test]
fn the_move_has_three_ways_out() {
    let mut window = Window::with_tabs(&["um"]);
    window.open(Some(1), "dois");

    window.ask(Message::Move(Some(2)));
    window.click("cancelar");
    assert_eq!(window.app.moving, None);
    assert_eq!(window.tree(), [(1, 0), (2, 1)]);
    assert_eq!(window.keys(), [Keys::Terminal(1)]);

    // A press beside the tree.
    window.ask(Message::Move(Some(2)));
    window.press_at(window.in_terminal(0.5, 0.5), mouse::Button::Left);
    assert_eq!(window.app.moving, None);
    assert_eq!(window.tree(), [(1, 0), (2, 1)]);
    assert_eq!(window.keys(), [Keys::Terminal(1)]);

    window.ask(Message::Move(Some(2)));
    window.click("aba principal");
    assert_eq!(window.app.moving, None);
    assert_eq!(window.tree(), [(1, 0), (2, 0)]);
}

#[test]
fn the_menu_makes_a_child_a_tab_of_the_top_level() {
    let mut window = Window::with_tabs(&["um"]);
    window.open(Some(1), "dois");
    window.open(Some(2), "três");

    window.right_click("dois");
    window.click("Tornar aba principal");

    // The tab below it goes with it.
    assert_eq!(window.tree(), [(1, 0), (2, 0), (3, 1)]);
}

#[test]
fn a_tab_goes_up_and_down_among_its_siblings() {
    let mut window = Window::with_tabs(&["um", "dois", "três"]);

    window.right_click("três");
    window.click("Mover para cima");
    assert_eq!(window.tree(), [(1, 0), (3, 0), (2, 0)]);

    // The shortcut is for the tab on screen.
    window.ask(Message::Shift { tab: None, step: 1 });
    assert_eq!(window.tree(), [(3, 0), (1, 0), (2, 0)]);
    assert_eq!(window.keys(), [Keys::Terminal(1)]);

    // The first tab does not go up: the item is there, but it does nothing.
    window.right_click("três");
    window.click("Mover para cima");
    assert_eq!(window.tree(), [(3, 0), (1, 0), (2, 0)]);
}

#[test]
fn the_lk_command_puts_a_tab_at_a_place_of_the_tree() {
    let mut window = Window::with_tabs(&["um", "dois", "três"]);
    let put = |window: &mut Window, id, to| {
        let (response, task) = window.app.answer(Request::Move { id, to });
        window.run(task);
        window.settle();

        response
    };

    assert_eq!(put(&mut window, 3, Position::Before(1)), Response::Done);
    assert_eq!(window.tree(), [(3, 0), (1, 0), (2, 0)]);
    assert_eq!(put(&mut window, 3, Position::After(1)), Response::Done);
    assert_eq!(window.tree(), [(1, 0), (3, 0), (2, 0)]);
    assert_eq!(put(&mut window, 3, Position::Parent(1)), Response::Done);
    assert_eq!(window.tree(), [(1, 0), (3, 1), (2, 0)]);
    assert_eq!(put(&mut window, 2, Position::Before(3)), Response::Done);
    assert_eq!(window.tree(), [(1, 0), (2, 1), (3, 1)]);
    assert_eq!(put(&mut window, 3, Position::Root), Response::Done);
    assert_eq!(window.tree(), [(1, 0), (2, 1), (3, 0)]);

    // A tab does not go beside itself, or beside a tab below it.
    for to in [Position::Before(1), Position::After(2), Position::Parent(1)] {
        assert!(matches!(put(&mut window, 1, to), Response::Error { .. }));
    }
    assert!(matches!(
        put(&mut window, 1, Position::After(9)),
        Response::Error { .. }
    ));
    assert_eq!(window.tree(), [(1, 0), (2, 1), (3, 0)]);
}
