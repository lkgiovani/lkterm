//! Tabs that the user drags.

use super::*;

#[test]
fn a_dragged_tab_goes_where_the_user_lets_go() {
    let mut window = Window::with_tabs(&["um", "dois", "três"]);

    // The middle of a tab: the dragged tab becomes its last child.
    window.drag("três", "um", 0.5);
    assert_eq!(window.tree(), [(1, 0), (3, 1), (2, 0)]);
    // The drag selected no tab, and the keys are back in the terminal.
    assert!(window.app.drag.is_none());
    assert_eq!(window.app.active, Some(1));
    assert_eq!(window.keys(), [Keys::Terminal(1)]);

    // The top edge: right before that tab.
    window.drag("dois", "um", 0.1);
    assert_eq!(window.tree(), [(2, 0), (1, 0), (3, 1)]);

    // The bottom edge of a tab without children: right after it.
    window.drag("dois", "três", 0.9);
    assert_eq!(window.tree(), [(1, 0), (3, 1), (2, 1)]);

    // The bottom edge of a tab with children: its first child.
    window.drag("dois", "um", 0.9);
    assert_eq!(window.tree(), [(1, 0), (2, 1), (3, 1)]);

    // A child goes to the top level beside a tab of the top level.
    window.drag("três", "um", 0.1);
    assert_eq!(window.tree(), [(3, 0), (1, 0), (2, 1)]);
}

#[test]
fn the_tree_follows_the_mouse_during_a_drag() {
    let mut window = Window::with_tabs(&["um", "dois", "três"]);

    window.grab("três");
    assert_eq!(window.app.drag.as_ref().map(|drag| drag.tab), Some(3));
    // The dragged tab is not a place for itself.
    assert_eq!(window.drop_place(), None);
    // No program gets a key during a drag.
    assert_eq!(window.keys(), []);

    let middle = window.in_line("um", 0.5);
    window.point_at(middle);
    assert_eq!(window.drop_place(), Some(Landing::Line(1, Zone::Inside)));
    window.picture("drag-inside");

    // From a tab to the tab above it, and to the tab below it.
    let edge = window.in_line("dois", 0.1);
    window.point_at(edge);
    assert_eq!(window.drop_place(), Some(Landing::Line(2, Zone::Above)));
    window.picture("drag-above");
    let edge = window.in_line("um", 0.9);
    window.point_at(edge);
    assert_eq!(window.drop_place(), Some(Landing::Line(1, Zone::Below)));

    // Below the last line: the end of the top level.
    window.point_at(window.below_the_tabs());
    assert_eq!(window.drop_place(), Some(Landing::End));
    window.picture("drag-end");
    // Back on the dragged tab itself: no place.
    let own = window.in_line("três", 0.5);
    window.point_at(own);
    assert_eq!(window.drop_place(), None);

    // The mouse leaves the tree for the tab on screen: a place there.
    window.point_at(window.in_terminal(0.5, 0.9));
    assert_eq!(window.drop_place(), Some(Landing::Screen(1, Edge::Bottom)));

    // The title above the tree is no place. A drop there moves nothing.
    let title = window.place_of("abas");
    window.point_at(title);
    assert_eq!(window.drop_place(), None);
    window.let_go();
    assert!(window.app.drag.is_none());
    assert_eq!(window.tree(), [(1, 0), (2, 0), (3, 0)]);
    assert_eq!(window.keys(), [Keys::Terminal(1)]);
}

#[test]
fn a_tab_dropped_below_the_tabs_goes_to_the_end_of_the_top_level() {
    let mut window = Window::with_tabs(&["um", "outra"]);
    let child = window.open(Some(1), "dois");
    window.open(Some(child), "três");
    assert_eq!(window.tree(), [(1, 0), (3, 1), (4, 2), (2, 0)]);

    // A child leaves its parent. The tab below it goes with it.
    window.grab("dois");
    window.point_at(window.below_the_tabs());
    window.let_go();
    assert_eq!(window.tree(), [(1, 0), (2, 0), (3, 0), (4, 1)]);
    assert!(window.app.drag.is_none());
    assert_eq!(window.keys(), [Keys::Terminal(1)]);

    // A tab of the top level goes after the other ones.
    window.grab("um");
    window.point_at(window.below_the_tabs());
    window.let_go();
    assert_eq!(window.tree(), [(2, 0), (3, 0), (4, 1), (1, 0)]);

    // The last tab of the top level is there already.
    window.grab("um");
    window.point_at(window.below_the_tabs());
    window.let_go();
    assert_eq!(window.tree(), [(2, 0), (3, 0), (4, 1), (1, 0)]);
}

#[test]
fn a_tab_dropped_on_a_side_of_the_screen_shares_the_screen() {
    // The point of the drop in the tab on screen, the side that the tree
    // shows for it, and where the middle of the new tab then is: at the
    // left of the middle of the other one, or above it.
    for (across, down, edge, left, above) in [
        (0.9, 0.5, Edge::Right, false, false),
        (0.1, 0.5, Edge::Left, true, false),
        (0.5, 0.9, Edge::Bottom, false, false),
        (0.5, 0.1, Edge::Top, false, true),
    ] {
        let mut window = Window::with_tabs(&["um", "dois"]);
        let full = window.sizes[&1];

        window.grab("dois");
        window.point_at(window.in_pane(1, across, down));
        assert_eq!(window.drop_place(), Some(Landing::Screen(1, edge)));
        window.picture(&format!("drop-screen-{edge:?}").to_lowercase());
        window.let_go();

        assert!(window.app.drag.is_none());
        assert_eq!(window.on_screen(), [1, 2], "{edge:?}");
        // The tab that came on screen has the keys.
        assert_eq!(window.app.active, Some(2));
        assert_eq!(window.keys(), [Keys::Terminal(2)], "{edge:?}");
        // The tree did not change: a split is not a place in the tree.
        assert_eq!(window.tree(), [(1, 0), (2, 0)]);

        let (new, other) = (window.pane_of(2).center(), window.pane_of(1).center());
        assert_eq!(
            (new.x < other.x, new.y < other.y),
            (left, above),
            "{edge:?}"
        );
        // Each terminal has the size of its half.
        let half = window.sizes[&1];
        assert!(window.have_size(&[2], half), "{edge:?}");
        assert!(half.width < full.width || half.height < full.height);
        assert!(half.width * half.height < full.width * full.height * 0.55);
    }
}

#[test]
fn a_tab_goes_to_any_side_of_any_tab_of_a_split() {
    let mut window = Window::with_tabs(&["um", "dois", "três", "quatro"]);

    // Tab 2 at the right of tab 1, then tab 3 below tab 2.
    window.drag_to_screen("dois", 1, 0.9, 0.5);
    window.drag_to_screen("três", 2, 0.5, 0.9);
    assert_eq!(window.on_screen(), [1, 2, 3]);
    assert_eq!(window.keys(), [Keys::Terminal(3)]);
    let (one, two, three) = (window.pane_of(1), window.pane_of(2), window.pane_of(3));
    assert!(two.x > one.center_x() && three.x > one.center_x());
    assert!(three.y > two.center_y());
    window.picture("drop-screen-three");

    // A tab of the split goes to another place of the same split: tab 1
    // leaves the left side and goes below tab 3.
    window.drag_to_screen("um", 3, 0.5, 0.9);
    assert_eq!(window.on_screen(), [2, 3, 1]);
    assert_eq!(window.app.active, Some(1));
    assert_eq!(window.keys(), [Keys::Terminal(1)]);
    let (one, two, three) = (window.pane_of(1), window.pane_of(2), window.pane_of(3));
    assert!(two.y < three.y && three.y < one.y);
    assert!(one.x == two.x && two.x == three.x);
    // Each terminal has the width of the full area again.
    let width = window.sizes[&1].width;
    assert!(width > 700.0);
    assert!((window.sizes[&2].width - width).abs() <= 1.0);
    assert!((window.sizes[&3].width - width).abs() <= 1.0);

    // The tabs of that split go to another one, one after the other. The
    // tab that stays alone gets the size of the full area.
    window.click("quatro");
    assert_eq!(window.on_screen(), [4]);
    let full = window.sizes[&4];
    window.drag_to_screen("dois", 4, 0.1, 0.5);
    assert_eq!(window.on_screen(), [4, 2]);
    assert!(window.pane_of(2).x < window.pane_of(4).x);
    window.drag_to_screen("três", 2, 0.5, 0.1);
    assert_eq!(window.on_screen(), [4, 2, 3]);
    assert!(window.pane_of(3).y < window.pane_of(2).y);
    assert_eq!(window.keys(), [Keys::Terminal(3)]);

    window.click("um");
    assert_eq!(window.on_screen(), [1]);
    assert!(window.have_size(&[1], full));
}

#[test]
fn a_tab_taken_out_of_a_split_leaves_the_screen() {
    let mut window = Window::with_tabs(&["um", "dois", "três"]);
    let full = window.sizes[&1];
    // Tab 1 at the left. At the right, tab 2 above tab 3.
    window.drag_to_screen("dois", 1, 0.9, 0.5);
    window.drag_to_screen("três", 2, 0.5, 0.9);
    assert_eq!(window.on_screen(), [1, 2, 3]);
    assert_eq!(window.app.active, Some(3));

    // The tab with the keys leaves. The rest of the split stays on screen,
    // and the tab that got its place takes the keys.
    window.ask(Message::Unsplit(None));
    assert_eq!(window.on_screen(), [1, 2]);
    assert_eq!(window.app.active, Some(2));
    assert_eq!(window.keys(), [Keys::Terminal(2)]);
    let half = window.sizes[&1];
    assert!(window.have_size(&[2], half));
    // The tab that left is still open, and it is alone.
    assert_eq!(window.tree(), [(1, 0), (2, 0), (3, 0)]);
    assert!(window.app.splits.group_of(3).is_none());

    // Another tab of the split leaves, from the menu of the tree. The tab
    // with the keys keeps them, and it has all of the screen now.
    window.right_click("um");
    window.click("Tirar da divisão");
    assert_eq!(window.on_screen(), [2]);
    assert_eq!(window.keys(), [Keys::Terminal(2)]);
    assert!(window.have_size(&[2], full));

    // A split of two: the tab that stays is the one on screen.
    window.drag_to_screen("um", 2, 0.1, 0.5);
    assert_eq!(window.app.active, Some(1));
    window.ask(Message::Unsplit(None));
    assert_eq!(window.on_screen(), [2]);
    assert_eq!(window.keys(), [Keys::Terminal(2)]);
    assert!(window.have_size(&[2], full));

    // A press on a tab that left shows it alone, with all of the screen.
    for (title, id) in [("um", 1), ("três", 3)] {
        window.click(title);
        assert_eq!(window.on_screen(), [id]);
        assert_eq!(window.keys(), [Keys::Terminal(id)]);
        assert!(window.have_size(&[id], full));
    }
}

#[test]
fn a_tab_of_a_split_has_a_mark_in_the_tree() {
    let mut window = Window::with_tabs(&["um", "dois", "três", "quatro"]);
    let marked = |window: &mut Window| -> Vec<NodeId> {
        (1..=4)
            .filter(|&id| window.find(sidebar::split_mark(id)).is_some())
            .collect()
    };
    assert!(marked(&mut window).is_empty());

    window.drag_to_screen("dois", 1, 0.9, 0.5);
    assert_eq!(marked(&mut window), [1, 2]);

    // Another tab is on screen. The split is not, and its marks stay: this
    // is how the user knows that those tabs have a split.
    window.click("quatro");
    assert_eq!(window.on_screen(), [4]);
    assert_eq!(marked(&mut window), [1, 2]);

    // The mark is at the end of the line, after the title. A press on it
    // selects the tab, as a press on the rest of the line does.
    let title = window.find("um").unwrap().bounds();
    let mark = window.find(sidebar::split_mark(1)).unwrap().bounds();
    assert!(mark.x > title.x + title.width);
    assert!(mark.x + mark.width < window.app.prefs.sidebar_width);
    assert!((mark.center_y() - title.center_y()).abs() < 1.5);
    window.point_at(mark.center());
    window.picture("split-mark");
    window.press_at(mark.center(), mouse::Button::Left);
    assert_eq!(window.on_screen(), [1, 2]);

    // A third tab comes to the split, and one leaves it.
    window.drag_to_screen("três", 2, 0.5, 0.9);
    assert_eq!(marked(&mut window), [1, 2, 3]);
    window.ask(Message::Unsplit(Some(1)));
    assert_eq!(marked(&mut window), [2, 3]);

    // One tab alone is not a split.
    window.ask(Message::Unsplit(Some(3)));
    assert!(marked(&mut window).is_empty());
}

#[test]
fn a_long_title_does_not_hide_the_mark_of_a_split() {
    let mut window = Window::with_tabs(&["um", "dois"]);
    window.drag_to_screen("dois", 1, 0.9, 0.5);
    let width = window.app.prefs.sidebar_width;
    let before = window.find(sidebar::split_mark(1)).unwrap().bounds();

    window.ask(Message::Rename(Some(1)));
    window.ask(Message::RenameInput(
        "um título muito comprido, bem maior que a largura da barra".to_string(),
    ));
    window.ask(Message::RenameSubmit);
    window.settle();

    let after = window.find(sidebar::split_mark(1)).unwrap().bounds();
    assert_eq!(after, before);
    assert!(after.x + after.width < width);
    window.picture("split-mark-long-title");
}

#[test]
fn a_tab_does_not_share_the_screen_with_itself() {
    let mut window = Window::with_tabs(&["um", "dois"]);

    // The tab on screen is alone there: the screen has no place for it.
    window.grab("um");
    window.point_at(window.in_pane(1, 0.9, 0.5));
    assert_eq!(window.drop_place(), None);
    window.let_go();
    assert_eq!(window.on_screen(), [1]);
    assert_eq!(window.keys(), [Keys::Terminal(1)]);

    // In a split, the place of the dragged tab is no place for it. The
    // places of the other tabs are.
    window.drag_to_screen("dois", 1, 0.9, 0.5);
    window.grab("dois");
    window.point_at(window.in_pane(2, 0.5, 0.5));
    assert_eq!(window.drop_place(), None);
    window.point_at(window.in_pane(1, 0.5, 0.1));
    assert_eq!(window.drop_place(), Some(Landing::Screen(1, Edge::Top)));

    // Back over the tree, the place on screen is forgotten.
    let line = window.in_line("um", 0.5);
    window.point_at(line);
    assert_eq!(window.drop_place(), Some(Landing::Line(1, Zone::Inside)));
    window.point_at(window.in_pane(1, 0.5, 0.1));
    window.ask(Message::Cancel);
    assert!(window.app.drag.is_none());
    assert_eq!(window.on_screen(), [1, 2]);
    assert!(window.pane_of(2).x > window.pane_of(1).x);
}

#[test]
fn a_tab_is_not_dragged_into_its_own_branch() {
    let mut window = Window::with_tabs(&["um", "outra"]);
    let child = window.open(Some(1), "dois");
    window.open(Some(child), "três");

    for part in [0.1, 0.5, 0.9] {
        window.grab("um");
        let place = window.in_line("três", part);
        window.point_at(place);
        assert_eq!(window.drop_place(), None);
        window.let_go();
    }

    assert_eq!(window.tree(), [(1, 0), (3, 1), (4, 2), (2, 0)]);
}

#[test]
fn a_short_move_of_the_mouse_is_a_click() {
    let mut window = Window::with_tabs(&["um", "dois"]);

    let start = window.place_of("dois");
    window.point_at(start);
    window.step(vec![Event::Mouse(mouse::Event::ButtonPressed(
        mouse::Button::Left,
    ))]);
    window.point_at(Point::new(start.x + 2.0, start.y + 3.0));
    assert!(window.app.drag.is_none());
    window.let_go();

    assert_eq!(window.app.active, Some(2));
    assert_eq!(window.tree(), [(1, 0), (2, 0)]);
    assert_eq!(window.keys(), [Keys::Terminal(2)]);
}

#[test]
fn escape_ends_a_drag() {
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
    let message = drag_events(escape, event::Status::Ignored, window::Id::unique());
    assert!(matches!(message, Some(Message::Cancel)));
    // The same when the user goes to another window with the button down.
    let unfocused = Event::Window(window::Event::Unfocused);
    let message = drag_events(unfocused, event::Status::Ignored, window::Id::unique());
    assert!(matches!(message, Some(Message::Cancel)));

    let mut window = Window::with_tabs(&["um", "dois"]);
    window.grab("dois");
    let place = window.in_line("um", 0.5);
    window.point_at(place);
    assert_eq!(window.drop_place(), Some(Landing::Line(1, Zone::Inside)));

    window.ask(Message::Cancel);
    assert!(window.app.drag.is_none());
    window.let_go();

    assert_eq!(window.tree(), [(1, 0), (2, 0)]);
    assert_eq!(window.app.active, Some(1));
    assert_eq!(window.keys(), [Keys::Terminal(1)]);
}
