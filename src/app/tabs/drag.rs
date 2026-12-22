//! Drags a tab of the tree with the mouse.

use iced::Task;

use crate::app::{App, Landing, Message};
use crate::data::tabs::split::Side;
use crate::data::tabs::tree::NodeId;
use crate::widget::drag_area::Zone;
use crate::widget::drop_layer::Edge;

impl App {
    /// During a drag, the mouse is over a part of the tab `over`, or it
    /// left that tab.
    pub(in crate::app) fn drag_over(&mut self, over: NodeId, zone: Option<Zone>) {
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
    pub(in crate::app) fn landing(&self) -> Option<Landing> {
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
    pub(in crate::app) fn drag_end(&mut self) -> Task<Message> {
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
