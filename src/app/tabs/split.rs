//! Puts tabs on screen together.

use iced::Task;
use iced::widget::pane_grid;
use iced_term::TerminalView;

use crate::app::{App, Message};
use crate::data::tabs::split::Side;
use crate::data::tabs::tree::NodeId;

impl App {
    /// True when the tab is on screen: it is the selected one, or it shares
    /// the screen with the selected one.
    pub(in crate::app) fn is_shown(&self, id: NodeId) -> bool {
        self.active
            .is_some_and(|active| active == id || self.splits.shown_with(active).contains(&id))
    }

    /// Gives the keys to the terminal of the selected tab.
    ///
    /// A terminal that comes on screen, or that changes between a pane and
    /// the full area, is a new widget: it does not have the keys.
    pub(in crate::app) fn focus_active(&self) -> Task<Message> {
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
    pub(in crate::app) fn fit_alone(&mut self) {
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
    pub(in crate::app) fn split(&mut self, parent: Option<NodeId>, side: Side) -> Task<Message> {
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
    pub(in crate::app) fn show_with(&mut self, tab: NodeId, side: Side) -> Task<Message> {
        match self.active {
            Some(active) => self.show_beside(tab, active, side),
            None => Task::none(),
        }
    }

    /// Puts `tab` on screen at `side` of the tab `beside`, and gives it the
    /// keys. It leaves the split it was in.
    pub(in crate::app) fn show_beside(
        &mut self,
        tab: NodeId,
        beside: NodeId,
        side: Side,
    ) -> Task<Message> {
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
    pub(in crate::app) fn unsplit(&mut self, tab: Option<NodeId>) -> Task<Message> {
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

    pub(in crate::app) fn on_pane_click(&mut self, pane: pane_grid::Pane) -> Task<Message> {
        let group = self.active.and_then(|id| self.splits.group_of(id));
        let tab = group.and_then(|group| group.panes.get(pane)).copied();

        match tab {
            Some(tab) if self.active != Some(tab) => self.select(tab),
            // The press ended a rename or a move. The keys go back.
            _ => self.focus_active(),
        }
    }

    pub(in crate::app) fn on_pane_resize(&mut self, resize: pane_grid::ResizeEvent) {
        if let Some(key) = self
            .active
            .and_then(|id| self.splits.group_of(id))
            .map(|group| group.key)
        {
            self.splits.resize(key, resize.split, resize.ratio);
        }
    }
}
