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

use crate::data::tabs::tree::NodeId;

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
mod tests;
