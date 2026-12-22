//! Gives a tab another title or another place in the tree.

use iced::Task;
use iced::widget::operation;

use crate::app::{App, Message, Rename};
use crate::data::tabs::tree::NodeId;
use crate::view::sidebar;

impl App {
    /// Opens the field for the title of `tab`, with the title it has now.
    pub(in crate::app) fn rename_start(&mut self, tab: Option<NodeId>) -> Task<Message> {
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
    pub(in crate::app) fn rename_submit(&mut self) -> Task<Message> {
        if let Some(Rename { id, title }) = self.rename.take()
            && let Some(tab) = self.tabs.get_mut(&id)
        {
            tab.fixed_title = fixed_title(&title);
        }

        self.focus_active()
    }

    /// Puts `tab`, with the tabs below it, below `parent`. `None`: at the
    /// top level.
    pub(in crate::app) fn move_to(&mut self, tab: NodeId, parent: Option<NodeId>) -> Task<Message> {
        self.tree.move_to(tab, parent);

        self.focus_active()
    }

    /// Puts `tab`, with the tabs below it, right before `other` or right
    /// after it.
    pub(in crate::app) fn move_beside(
        &mut self,
        tab: NodeId,
        other: NodeId,
        after: bool,
    ) -> Task<Message> {
        self.tree.move_beside(tab, other, after);

        self.focus_active()
    }

    /// Moves `tab` by `step` places among the tabs with the same parent.
    pub(in crate::app) fn shift(&mut self, tab: Option<NodeId>, step: isize) -> Task<Message> {
        if let Some(tab) = tab {
            self.tree.shift(tab, step);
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
