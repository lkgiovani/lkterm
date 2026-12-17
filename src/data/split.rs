//! Tabs that are on screen together.
//!
//! A split is a group of tabs, each one in a pane. When the user selects a
//! tab of a group, the whole group is on screen. A tab without a group is
//! on screen alone. A group has two tabs or more.
//!
//! The groups do not follow the tab tree: a tab can share the screen with
//! any other tab.

use iced::widget::pane_grid::{self, Axis, Configuration, Node, Pane, Split};
use iced::{Rectangle, Size};
use serde::{Deserialize, Serialize};

pub use lkterm_ipc::Side;

use super::tree::NodeId;

pub struct Group {
    /// A number that no other group has, also not a group that is gone.
    pub key: u64,
    /// The layout, and the tab of each pane.
    pub panes: pane_grid::State<NodeId>,
}

impl Group {
    /// The place of each tab in an area of this size. `gap` is the space
    /// between two panes, and `min` is the smallest side of a pane.
    pub fn places(&self, gap: f32, min: f32, size: Size) -> Vec<(NodeId, Rectangle)> {
        self.panes
            .layout()
            .pane_regions(gap, min, size)
            .into_iter()
            .filter_map(|(pane, place)| Some((*self.panes.get(pane)?, place)))
            .collect()
    }
}

/// The places of the tabs of a group, to save and to make again.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Layout {
    Tab(NodeId),
    /// Two parts with a line between them. `vertical`: the line is
    /// vertical, so `a` is at the left and `b` at the right. Otherwise `a`
    /// is above `b`. `ratio` is the part of the space that `a` takes.
    Split {
        vertical: bool,
        ratio: f32,
        a: Box<Layout>,
        b: Box<Layout>,
    },
}

impl Layout {
    /// The tabs, from the first part to the last.
    pub fn tabs(&self) -> Vec<NodeId> {
        match self {
            Layout::Tab(tab) => vec![*tab],
            Layout::Split { a, b, .. } => [a.tabs(), b.tabs()].concat(),
        }
    }

    /// The same layout with other tabs. `None`: a tab has no new id.
    pub fn map(&self, id: &impl Fn(NodeId) -> Option<NodeId>) -> Option<Layout> {
        Some(match self {
            Layout::Tab(tab) => Layout::Tab(id(*tab)?),
            Layout::Split {
                vertical,
                ratio,
                a,
                b,
            } => Layout::Split {
                vertical: *vertical,
                ratio: *ratio,
                a: Box::new(a.map(id)?),
                b: Box::new(b.map(id)?),
            },
        })
    }

    fn of(panes: &pane_grid::State<NodeId>, node: &Node) -> Option<Self> {
        Some(match node {
            Node::Pane(pane) => Layout::Tab(*panes.get(*pane)?),
            Node::Split {
                axis, ratio, a, b, ..
            } => Layout::Split {
                vertical: *axis == Axis::Vertical,
                ratio: *ratio,
                a: Box::new(Self::of(panes, a)?),
                b: Box::new(Self::of(panes, b)?),
            },
        })
    }

    fn configuration(&self) -> Configuration<NodeId> {
        match self {
            Layout::Tab(tab) => Configuration::Pane(*tab),
            Layout::Split {
                vertical,
                ratio,
                a,
                b,
            } => Configuration::Split {
                axis: if *vertical {
                    Axis::Vertical
                } else {
                    Axis::Horizontal
                },
                ratio: *ratio,
                a: Box::new(a.configuration()),
                b: Box::new(b.configuration()),
            },
        }
    }
}

#[derive(Default)]
pub struct Splits {
    groups: Vec<Group>,
    last_key: u64,
}

impl Splits {
    /// The group of `tab`. `None`: the tab is on screen alone.
    pub fn group_of(&self, tab: NodeId) -> Option<&Group> {
        let (index, _) = self.find(tab)?;

        Some(&self.groups[index])
    }

    /// The tabs that are on screen when `tab` is selected, `tab` included.
    pub fn shown_with(&self, tab: NodeId) -> Vec<NodeId> {
        match self.group_of(tab) {
            Some(group) => group.panes.iter().map(|(_, &tab)| tab).collect(),
            None => vec![tab],
        }
    }

    /// Puts `tab` on screen together with `beside`, in a new pane on that
    /// side of it. The tab leaves the group it was in. Returns false when
    /// nothing changed.
    pub fn dock(&mut self, tab: NodeId, beside: NodeId, side: Side) -> bool {
        if tab == beside {
            return false;
        }
        self.undock(tab);

        let (index, pane) = match self.find(beside) {
            Some(found) => found,
            None => {
                let (panes, pane) = pane_grid::State::new(beside);
                self.last_key += 1;
                self.groups.push(Group {
                    key: self.last_key,
                    panes,
                });
                (self.groups.len() - 1, pane)
            }
        };
        let (axis, first) = match side {
            // The axis is the one of the line between the two panes.
            Side::Right => (Axis::Vertical, false),
            Side::Left => (Axis::Vertical, true),
            Side::Below => (Axis::Horizontal, false),
            Side::Above => (Axis::Horizontal, true),
        };

        let panes = &mut self.groups[index].panes;
        let Some((new, _)) = panes.split(axis, pane, tab) else {
            return false;
        };
        // A new pane is at the right or below. For the other two sides, the
        // two panes change places.
        if first {
            panes.swap(pane, new);
        }

        true
    }

    /// Takes `tab` out of its group. A group with one tab left is no group
    /// any more. Returns the tab that got the place of `tab` on screen.
    /// `None`: the tab had no group.
    pub fn undock(&mut self, tab: NodeId) -> Option<NodeId> {
        let (index, pane) = self.find(tab)?;

        let panes = &mut self.groups[index].panes;
        let beside = panes
            .close(pane)
            .and_then(|(_, beside)| panes.get(beside).copied());
        if panes.len() < 2 {
            self.groups.remove(index);
        }

        beside
    }

    /// The user moved the line between two panes of the group with `key`.
    pub fn resize(&mut self, key: u64, split: Split, ratio: f32) {
        if let Some(group) = self.groups.iter_mut().find(|group| group.key == key) {
            group.panes.resize(split, ratio);
        }
    }

    /// The layout of each group.
    pub fn layouts(&self) -> Vec<Layout> {
        self.groups
            .iter()
            .filter_map(|group| Layout::of(&group.panes, group.panes.layout()))
            .collect()
    }

    /// Makes a group with this layout. A layout with fewer than two tabs,
    /// or with a tab that has a group already, makes none.
    pub fn add(&mut self, layout: &Layout) -> bool {
        let tabs = layout.tabs();
        let mut unique = tabs.clone();
        unique.sort_unstable();
        unique.dedup();
        if tabs.len() < 2
            || unique.len() != tabs.len()
            || tabs.iter().any(|&tab| self.find(tab).is_some())
        {
            return false;
        }

        self.last_key += 1;
        self.groups.push(Group {
            key: self.last_key,
            panes: pane_grid::State::with_configuration(layout.configuration()),
        });

        true
    }

    /// The group of `tab` and the pane of the tab in it.
    fn find(&self, tab: NodeId) -> Option<(usize, Pane)> {
        self.groups.iter().enumerate().find_map(|(index, group)| {
            let (pane, _) = group.panes.iter().find(|&(_, &shown)| shown == tab)?;

            Some((index, *pane))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tab_without_a_group_is_alone() {
        let splits = Splits::default();

        assert!(splits.group_of(1).is_none());
        assert_eq!(splits.shown_with(1), [1]);
    }

    #[test]
    fn a_docked_tab_shares_the_screen() {
        let mut splits = Splits::default();

        assert!(splits.dock(2, 1, Side::Right));
        assert_eq!(splits.shown_with(1), [1, 2]);
        assert_eq!(splits.shown_with(2), [1, 2]);
        assert!(splits.dock(3, 2, Side::Below));
        assert_eq!(splits.shown_with(1), [1, 2, 3]);
        assert_eq!(splits.shown_with(4), [4]);
    }

    #[test]
    fn the_side_sets_the_axis_of_the_line() {
        let mut splits = Splits::default();
        splits.dock(2, 1, Side::Right);
        splits.dock(4, 3, Side::Below);

        let axis = |tab| match splits.group_of(tab).unwrap().panes.layout() {
            pane_grid::Node::Split { axis, .. } => *axis,
            pane_grid::Node::Pane(_) => panic!("a group has a split"),
        };
        assert_eq!(axis(1), Axis::Vertical);
        assert_eq!(axis(3), Axis::Horizontal);
    }

    #[test]
    fn a_tab_cannot_share_the_screen_with_itself() {
        let mut splits = Splits::default();

        assert!(!splits.dock(1, 1, Side::Right));
        assert!(splits.group_of(1).is_none());
    }

    #[test]
    fn a_group_with_one_tab_left_is_gone() {
        let mut splits = Splits::default();
        splits.dock(2, 1, Side::Right);
        splits.dock(3, 1, Side::Below);

        // Tab 1 is at the left, above tab 3. Tab 2 is at the right. The
        // tab that gets the place of a tab is the first one beside it.
        assert_eq!(splits.undock(2), Some(1));
        assert_eq!(splits.shown_with(1), [1, 3]);
        assert_eq!(splits.undock(1), Some(3));
        assert!(splits.group_of(3).is_none());
        assert_eq!(splits.undock(3), None);
    }

    #[test]
    fn a_tab_goes_to_each_of_the_four_sides() {
        // The corners of the new tab and of the other one, in a square
        // with sides of 100.
        for (side, new, other) in [
            (Side::Right, (50.0, 0.0), (0.0, 0.0)),
            (Side::Left, (0.0, 0.0), (50.0, 0.0)),
            (Side::Below, (0.0, 50.0), (0.0, 0.0)),
            (Side::Above, (0.0, 0.0), (0.0, 50.0)),
        ] {
            let mut splits = Splits::default();
            assert!(splits.dock(2, 1, side));

            let panes = &splits.group_of(1).unwrap().panes;
            let places = panes
                .layout()
                .pane_regions(0.0, 0.0, iced::Size::new(100.0, 100.0));
            let corner = |tab| {
                let (pane, _) = panes.iter().find(|&(_, &shown)| shown == tab)?;

                places.get(pane).map(|place| (place.x, place.y))
            };
            assert_eq!(corner(2), Some(new), "{side:?}");
            assert_eq!(corner(1), Some(other), "{side:?}");
        }
    }

    #[test]
    fn a_tab_moves_from_one_group_to_another() {
        let mut splits = Splits::default();
        splits.dock(2, 1, Side::Right);
        splits.dock(4, 3, Side::Right);
        splits.dock(5, 3, Side::Right);

        assert!(splits.dock(4, 1, Side::Below));
        assert_eq!(splits.shown_with(1), [1, 2, 4]);
        assert_eq!(splits.shown_with(3), [3, 5]);
        // The two tabs of a group change sides: the group is made again.
        assert!(splits.dock(5, 3, Side::Below));
        assert_eq!(splits.shown_with(3), [3, 5]);
    }

    #[test]
    fn each_group_has_its_own_key() {
        let mut splits = Splits::default();
        splits.dock(2, 1, Side::Right);
        let first = splits.group_of(1).unwrap().key;
        splits.undock(2);
        splits.dock(2, 1, Side::Right);
        splits.dock(4, 3, Side::Right);

        assert_ne!(splits.group_of(1).unwrap().key, first);
        assert_ne!(
            splits.group_of(1).unwrap().key,
            splits.group_of(3).unwrap().key
        );
    }

    #[test]
    fn a_layout_makes_the_same_groups_again() {
        let mut splits = Splits::default();
        splits.dock(2, 1, Side::Right);
        splits.dock(3, 2, Side::Below);
        splits.dock(5, 4, Side::Left);
        let key = splits.group_of(1).unwrap().key;
        let Node::Split { id, .. } = *splits.group_of(1).unwrap().panes.layout() else {
            panic!("a group has a split");
        };
        splits.resize(key, id, 0.3);

        let layouts = splits.layouts();
        assert_eq!(
            layouts[0],
            Layout::Split {
                vertical: true,
                ratio: 0.3,
                a: Box::new(Layout::Tab(1)),
                b: Box::new(Layout::Split {
                    vertical: false,
                    ratio: 0.5,
                    a: Box::new(Layout::Tab(2)),
                    b: Box::new(Layout::Tab(3)),
                }),
            }
        );

        // The tabs of a new window have other ids.
        let mut again = Splits::default();
        for layout in &layouts {
            let moved = layout.map(&|tab| Some(tab + 10)).unwrap();
            assert!(again.add(&moved));
        }
        assert_eq!(again.shown_with(11), [11, 12, 13]);
        assert_eq!(again.shown_with(14), [15, 14]);
        assert_eq!(
            again.layouts()[0].map(&|tab| Some(tab - 10)).unwrap(),
            layouts[0]
        );
    }

    #[test]
    fn a_layout_that_does_not_fit_makes_no_group() {
        let mut splits = Splits::default();
        assert!(!splits.add(&Layout::Tab(1)));
        splits.dock(2, 1, Side::Right);
        let pair = |a, b| Layout::Split {
            vertical: true,
            ratio: 0.5,
            a: Box::new(Layout::Tab(a)),
            b: Box::new(Layout::Tab(b)),
        };

        assert!(!splits.add(&pair(1, 3)));
        assert!(!splits.add(&pair(4, 4)));
        assert!(splits.add(&pair(3, 4)));
    }

    #[test]
    fn resize_changes_the_line_of_that_group() {
        let mut splits = Splits::default();
        splits.dock(2, 1, Side::Right);
        let key = splits.group_of(1).unwrap().key;
        let pane_grid::Node::Split { id, .. } = *splits.group_of(1).unwrap().panes.layout() else {
            panic!("a group has a split");
        };

        splits.resize(key, id, 0.25);

        assert!(matches!(
            splits.group_of(1).unwrap().panes.layout(),
            pane_grid::Node::Split { ratio, .. } if *ratio == 0.25
        ));
    }
}
