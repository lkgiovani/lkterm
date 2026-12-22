//! Where a tab is: its place in the tree, its title, and the tabs that
//! share the screen with it.

use iced::Task;
use iced::widget::{operation, pane_grid};
use iced_term::TerminalView;

use super::{App, Landing, Message, Rename};
use crate::data::split::Side;
use crate::data::tree::NodeId;
use crate::view::sidebar;
use crate::widget::drag_area::Zone;
use crate::widget::drop_layer::Edge;

impl App {
    /// True when the tab is on screen: it is the selected one, or it shares
    /// the screen with the selected one.
    pub(super) fn is_shown(&self, id: NodeId) -> bool {
        self.active
            .is_some_and(|active| active == id || self.splits.shown_with(active).contains(&id))
    }

    /// Gives the keys to the terminal of the selected tab.
    ///
    /// A terminal that comes on screen, or that changes between a pane and
    /// the full area, is a new widget: it does not have the keys.
    pub(super) fn focus_active(&self) -> Task<Message> {
        // The field for a title has the keys while it is open.
        if self.rename.is_some() || self.naming.is_some() || self.palette.is_some() {
            return Task::none();
        }
        if self.search.is_some() && !self.settings.open {
            return iced::widget::operation::focus(crate::view::search::field());
        }

        match self.active.and_then(|id| self.tabs.get(&id)) {
            Some(tab) => TerminalView::focus(tab.term.widget_id().clone()),
            None => Task::none(),
        }
    }

    /// Gives the size of the full area to the tabs that are not in a split.
    /// A tab that left a split has the size of its pane until then.
    pub(super) fn fit_alone(&mut self) {
        let Some(layout) = self.layout else {
            return;
        };
        for (&id, tab) in &mut self.tabs {
            if self.splits.group_of(id).is_none() {
                tab.term.resize(layout);
            }
        }
    }

    /// Opens the shell of a new child of `parent`, and puts the two on
    /// screen together.
    pub(super) fn split(&mut self, parent: Option<NodeId>, side: Side) -> Task<Message> {
        let Some(parent) = parent else {
            return Task::none();
        };
        let Some(profile) = self.tabs.get(&parent).map(|tab| tab.profile) else {
            return Task::none();
        };

        let launch = self.profiles[profile].launch(&[], None);
        match self.open(Some(parent), profile, launch, None, false) {
            Ok(child) => {
                self.splits.dock(child, parent, side);
                self.select(child)
            }
            Err(_) => Task::none(),
        }
    }

    /// Puts `tab` on screen together with the selected tab.
    pub(super) fn show_with(&mut self, tab: NodeId, side: Side) -> Task<Message> {
        match self.active {
            Some(active) => self.show_beside(tab, active, side),
            None => Task::none(),
        }
    }

    /// Puts `tab` on screen at `side` of the tab `beside`, and gives it the
    /// keys. It leaves the split it was in.
    pub(super) fn show_beside(&mut self, tab: NodeId, beside: NodeId, side: Side) -> Task<Message> {
        if !self.tabs.contains_key(&tab) || !self.splits.dock(tab, beside, side) {
            return self.focus_active();
        }
        // The split that the tab left can be at its end.
        self.fit_alone();

        self.select(tab)
    }

    /// Takes `tab` out of its split. The other tabs of the split stay
    /// together, and they stay on screen when they are there: the tab
    /// that was taken out is the one that leaves the screen.
    pub(super) fn unsplit(&mut self, tab: Option<NodeId>) -> Task<Message> {
        let Some(beside) = tab.and_then(|tab| self.splits.undock(tab)) else {
            return self.focus_active();
        };
        self.fit_alone();

        // The tab that left had the keys. The tab that got its place takes
        // them, so the rest of the split is what the user sees.
        if self.active == tab {
            return self.select(beside);
        }

        self.focus_active()
    }

    pub(super) fn on_pane_click(&mut self, pane: pane_grid::Pane) -> Task<Message> {
        let group = self.active.and_then(|id| self.splits.group_of(id));
        let tab = group.and_then(|group| group.panes.get(pane)).copied();

        match tab {
            Some(tab) if self.active != Some(tab) => self.select(tab),
            // The press ended a rename or a move. The keys go back.
            _ => self.focus_active(),
        }
    }

    pub(super) fn on_pane_resize(&mut self, resize: pane_grid::ResizeEvent) {
        if let Some(key) = self
            .active
            .and_then(|id| self.splits.group_of(id))
            .map(|group| group.key)
        {
            self.splits.resize(key, resize.split, resize.ratio);
        }
    }

    /// Opens the field for the title of `tab`, with the title it has now.
    pub(super) fn rename_start(&mut self, tab: Option<NodeId>) -> Task<Message> {
        let Some((id, tab)) = tab.and_then(|id| Some((id, self.tabs.get(&id)?))) else {
            return Task::none();
        };
        self.rename = Some(Rename {
            id,
            title: tab.title().to_string(),
        });

        // All of the title is selected: the first key replaces it.
        Task::batch([
            operation::focus(sidebar::rename_field()),
            operation::select_all(sidebar::rename_field()),
        ])
    }

    /// The user accepted the title. An empty title gives the tab the title
    /// of its program again.
    pub(super) fn rename_submit(&mut self) -> Task<Message> {
        if let Some(Rename { id, title }) = self.rename.take()
            && let Some(tab) = self.tabs.get_mut(&id)
        {
            tab.fixed_title = fixed_title(&title);
        }

        self.focus_active()
    }

    /// Puts `tab`, with the tabs below it, below `parent`. `None`: at the
    /// top level.
    pub(super) fn move_to(&mut self, tab: NodeId, parent: Option<NodeId>) -> Task<Message> {
        self.tree.move_to(tab, parent);

        self.focus_active()
    }

    /// Puts `tab`, with the tabs below it, right before `other` or right
    /// after it.
    pub(super) fn move_beside(&mut self, tab: NodeId, other: NodeId, after: bool) -> Task<Message> {
        self.tree.move_beside(tab, other, after);

        self.focus_active()
    }

    /// Moves `tab` by `step` places among the tabs with the same parent.
    pub(super) fn shift(&mut self, tab: Option<NodeId>, step: isize) -> Task<Message> {
        if let Some(tab) = tab {
            self.tree.shift(tab, step);
        }

        self.focus_active()
    }

    /// During a drag, the mouse is over a part of the tab `over`, or it
    /// left that tab.
    pub(super) fn drag_over(&mut self, over: NodeId, zone: Option<Zone>) {
        let Some(drag) = &mut self.drag else {
            return;
        };

        match zone {
            Some(zone) => drag.over = Some((over, zone)),
            // The mouse can be over another tab already. That tab told so
            // before this one, when it is higher in the tree.
            None if drag.over.is_some_and(|(tab, _)| tab == over) => drag.over = None,
            None => {}
        }
    }

    /// Where the dragged tab goes when the user lets go now. `None`: it
    /// stays where it is.
    pub(super) fn landing(&self) -> Option<Landing> {
        let drag = self.drag.as_ref()?;

        match (drag.over, drag.screen) {
            // A tab does not go into its own branch. Its own lines are not
            // the free part of the tree: a drop there is no move at all.
            (Some((over, _)), _) if self.tree.is_inside(over, drag.tab) => None,
            (Some((over, zone)), _) => Some(Landing::Line(over, zone)),
            // A tab does not share the screen with itself.
            (None, Some((beside, edge))) if beside != drag.tab && self.is_shown(beside) => {
                Some(Landing::Screen(beside, edge))
            }
            (None, _) if drag.over_tree => Some(Landing::End),
            (None, _) => None,
        }
    }

    /// The user let go of the dragged tab. It goes to the place under the
    /// mouse. Without a place, nothing moves.
    pub(super) fn drag_end(&mut self) -> Task<Message> {
        let landing = self.landing();
        if let (Some(drag), Some(landing)) = (self.drag.take(), landing) {
            let tab = drag.tab;
            match landing {
                Landing::Line(other, Zone::Above) => self.tree.move_beside(tab, other, false),
                Landing::Line(other, Zone::Inside) => self.tree.move_to(tab, Some(other)),
                // Right below a tab with children is the place of its
                // first child.
                Landing::Line(other, Zone::Below) if self.tree.has_children(other) => {
                    self.tree.move_first(tab, other)
                }
                Landing::Line(other, Zone::Below) => self.tree.move_beside(tab, other, true),
                Landing::End => self.tree.move_to(tab, None),
                // The tab comes on screen at that side, and gets the keys.
                Landing::Screen(beside, edge) => {
                    let side = match edge {
                        Edge::Left => Side::Left,
                        Edge::Right => Side::Right,
                        Edge::Top => Side::Above,
                        Edge::Bottom => Side::Below,
                    };

                    return self.show_beside(tab, beside, side);
                }
            };
        }

        self.focus_active()
    }
}

/// The title that the user typed. `None`: the user typed no title.
fn fixed_title(typed: &str) -> Option<String> {
    let title = typed.trim();

    (!title.is_empty()).then(|| title.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_typed_title_loses_the_spaces_around_it() {
        assert_eq!(fixed_title("  api  ").as_deref(), Some("api"));
        assert_eq!(fixed_title("dois nomes").as_deref(), Some("dois nomes"));
    }

    #[test]
    fn an_empty_title_gives_the_title_of_the_program_back() {
        assert_eq!(fixed_title(""), None);
        assert_eq!(fixed_title("   "), None);
    }
}
