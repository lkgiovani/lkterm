use super::*;

/// 1
/// ├─ 2
/// │  └─ 4
/// └─ 3
/// 5
fn sample() -> Tree {
    let mut tree = Tree::default();
    let a = tree.add(None).unwrap();
    let b = tree.add(Some(a)).unwrap();
    tree.add(Some(a)).unwrap();
    tree.add(Some(b)).unwrap();
    tree.add(None).unwrap();
    tree
}

#[test]
fn flatten_lists_children_below_their_parent() {
    assert_eq!(sample().flatten(), [(1, 0), (2, 1), (4, 2), (3, 1), (5, 0)]);
}

#[test]
fn add_rejects_an_unknown_parent() {
    let mut tree = sample();
    assert_eq!(tree.add(Some(99)), None);
    assert_eq!(tree.add(None), Some(6));
}

#[test]
fn remove_takes_the_whole_subtree() {
    let mut tree = sample();
    let mut removed = tree.remove(2);
    removed.sort();

    assert_eq!(removed, [2, 4]);
    assert_eq!(tree.flatten(), [(1, 0), (3, 1), (5, 0)]);
    assert!(!tree.contains(4));
    assert!(tree.remove(2).is_empty());
}

#[test]
fn ids_are_not_used_again_after_a_removal() {
    let mut tree = sample();
    tree.remove(5);
    assert_eq!(tree.add(None), Some(6));
}

#[test]
fn successor_prefers_the_next_sibling_then_previous_then_parent() {
    let tree = sample();
    assert_eq!(tree.successor(2), Some(3));
    assert_eq!(tree.successor(3), Some(2));
    assert_eq!(tree.successor(4), Some(2));
    assert_eq!(tree.successor(1), Some(5));
    assert_eq!(tree.successor(5), Some(1));

    let mut single = Tree::default();
    let only = single.add(None).unwrap();
    assert_eq!(single.successor(only), None);
}

#[test]
fn a_child_becomes_a_top_level_node() {
    let mut tree = sample();

    assert!(tree.move_to(2, None));
    // Its own child goes with it.
    assert_eq!(tree.flatten(), [(1, 0), (3, 1), (5, 0), (2, 0), (4, 1)]);
    assert_eq!(tree.parent(2), None);
}

#[test]
fn a_top_level_node_becomes_a_child() {
    let mut tree = sample();

    assert!(tree.move_to(5, Some(3)));
    assert_eq!(tree.flatten(), [(1, 0), (2, 1), (4, 2), (3, 1), (5, 2)]);
    assert!(tree.move_to(1, Some(5)));
    // 5 was below 1. It takes the place of 1, and 1 goes below it.
    assert_eq!(tree.flatten(), [(5, 0), (1, 1), (2, 2), (4, 3), (3, 2)]);
}

#[test]
fn a_parent_and_a_node_below_it_change_roles() {
    let mut tree = sample();

    assert!(tree.move_to(1, Some(4)));
    // 4 is where 1 was, before 5. 1 keeps its other children.
    assert_eq!(tree.flatten(), [(4, 0), (1, 1), (2, 2), (3, 2), (5, 0)]);
    assert_eq!(tree.parent(4), None);
    assert_eq!(tree.parent(1), Some(4));
    assert!(!tree.has_children(2));
}

#[test]
fn a_move_to_the_same_place_changes_nothing() {
    let mut tree = sample();
    let before = tree.flatten();

    assert!(!tree.move_to(3, Some(1)));
    assert!(!tree.move_to(5, None));
    assert!(!tree.move_to(2, Some(2)));
    assert!(!tree.move_to(2, Some(99)));
    assert!(!tree.move_to(99, None));
    assert_eq!(tree.flatten(), before);
}

#[test]
fn a_node_with_the_same_parent_goes_after_its_siblings() {
    let mut tree = sample();
    assert!(tree.move_to(2, Some(1)));
    assert_eq!(tree.flatten(), [(1, 0), (3, 1), (2, 1), (4, 2), (5, 0)]);

    assert!(tree.move_to(1, None));
    assert_eq!(tree.flatten(), [(5, 0), (1, 0), (3, 1), (2, 1), (4, 2)]);
}

#[test]
fn a_node_goes_before_or_after_another_node() {
    // 5 goes between 2 and 3, below 1.
    let mut tree = sample();
    assert!(tree.move_beside(5, 3, false));
    assert_eq!(tree.flatten(), [(1, 0), (2, 1), (4, 2), (5, 1), (3, 1)]);
    assert_eq!(tree.parent(5), Some(1));

    // 4 leaves its parent and goes after 1, at the top level.
    assert!(tree.move_beside(4, 1, true));
    assert_eq!(tree.flatten(), [(1, 0), (2, 1), (5, 1), (3, 1), (4, 0)]);
    assert_eq!(tree.parent(4), None);

    // The order of two siblings changes.
    assert!(tree.move_beside(3, 2, false));
    assert_eq!(tree.flatten(), [(1, 0), (3, 1), (2, 1), (5, 1), (4, 0)]);
}

#[test]
fn a_node_that_is_already_there_does_not_move() {
    let mut tree = sample();
    assert!(!tree.move_beside(2, 3, false));
    assert!(!tree.move_beside(3, 2, true));
    assert!(!tree.move_beside(2, 2, true));
    assert!(!tree.move_beside(2, 99, true));
    assert!(!tree.move_beside(99, 2, true));
    assert!(!tree.move_first(2, 1));
    assert_eq!(tree.flatten(), sample().flatten());
}

#[test]
fn a_node_does_not_go_beside_a_node_of_its_own_branch() {
    let mut tree = sample();
    assert!(!tree.move_beside(1, 4, false));
    assert!(!tree.move_first(1, 2));
    assert!(!tree.move_first(1, 1));
    assert_eq!(tree.flatten(), sample().flatten());
}

#[test]
fn a_node_becomes_the_first_child() {
    let mut tree = sample();
    assert!(tree.move_first(5, 1));
    assert_eq!(tree.flatten(), [(1, 0), (5, 1), (2, 1), (4, 2), (3, 1)]);

    // A node that is a child already goes to the front.
    assert!(tree.move_first(3, 1));
    assert_eq!(tree.flatten(), [(1, 0), (3, 1), (5, 1), (2, 1), (4, 2)]);
}

#[test]
fn a_node_moves_among_its_siblings() {
    let mut tree = sample();
    assert!(tree.can_shift(2, 1) && !tree.can_shift(2, -1));
    assert!(tree.shift(2, 1));
    assert_eq!(tree.flatten(), [(1, 0), (3, 1), (2, 1), (4, 2), (5, 0)]);
    assert!(!tree.shift(2, 1));
    assert!(tree.shift(2, -1));
    assert_eq!(tree.flatten(), sample().flatten());

    // The top level, and the two ends.
    assert!(tree.shift(5, -1));
    assert_eq!(tree.flatten(), [(5, 0), (1, 0), (2, 1), (4, 2), (3, 1)]);
    assert!(!tree.shift(5, -1) && !tree.can_shift(1, 1));
    // A node without siblings, and a node that does not exist.
    assert!(!tree.can_shift(4, 1) && !tree.can_shift(4, -1));
    assert!(!tree.shift(99, 1));
}

#[test]
fn a_moved_node_can_be_removed_with_its_branch() {
    let mut tree = sample();
    tree.move_to(2, Some(5));
    let mut removed = tree.remove(5);
    removed.sort();

    assert_eq!(removed, [2, 4, 5]);
    assert_eq!(tree.flatten(), [(1, 0), (3, 1)]);
}

#[test]
fn is_inside_follows_the_parent_links() {
    let tree = sample();
    assert!(tree.is_inside(4, 1));
    assert!(tree.is_inside(4, 4));
    assert!(!tree.is_inside(3, 2));
    assert!(!tree.is_inside(1, 4));
}

#[test]
fn neighbor_wraps_in_display_order() {
    let tree = sample();
    assert_eq!(tree.neighbor(1, 1), Some(2));
    assert_eq!(tree.neighbor(4, 1), Some(3));
    assert_eq!(tree.neighbor(5, 1), Some(1));
    assert_eq!(tree.neighbor(1, -1), Some(5));
    assert_eq!(tree.neighbor(99, 1), None);
}
