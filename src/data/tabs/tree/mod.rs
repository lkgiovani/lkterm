//! The tab tree: which tab is the parent of which.
//!
//! It holds only ids and links. The terminals live in the application.

use std::collections::BTreeMap;

pub use lkterm_ipc::NodeId;

#[derive(Debug, Default)]
pub struct Tree {
    nodes: BTreeMap<NodeId, Node>,
    roots: Vec<NodeId>,
    last_id: NodeId,
}

#[derive(Debug, Default)]
struct Node {
    parent: Option<NodeId>,
    children: Vec<NodeId>,
}

impl Tree {
    /// Adds a node below `parent`, or at the top level. An id is never used
    /// twice. Returns `None` when the parent does not exist.
    pub fn add(&mut self, parent: Option<NodeId>) -> Option<NodeId> {
        let id = self.last_id + 1;

        match parent {
            Some(parent) => self.nodes.get_mut(&parent)?.children.push(id),
            None => self.roots.push(id),
        }
        self.nodes.insert(
            id,
            Node {
                parent,
                children: Vec::new(),
            },
        );
        self.last_id = id;

        Some(id)
    }

    pub fn contains(&self, id: NodeId) -> bool {
        self.nodes.contains_key(&id)
    }

    pub fn parent(&self, id: NodeId) -> Option<NodeId> {
        self.nodes.get(&id)?.parent
    }

    pub fn has_children(&self, id: NodeId) -> bool {
        self.nodes
            .get(&id)
            .is_some_and(|node| !node.children.is_empty())
    }

    /// True when `id` is `ancestor` or is somewhere below it.
    pub fn is_inside(&self, id: NodeId, ancestor: NodeId) -> bool {
        let mut current = Some(id);
        while let Some(node) = current {
            if node == ancestor {
                return true;
            }
            current = self.parent(node);
        }

        false
    }

    /// Puts `id`, with all nodes below it, below `parent`, or at the top
    /// level for `None`. It goes after the nodes that are already there,
    /// also when it has that parent already.
    ///
    /// A node cannot go below a node of its own branch. So when `parent` is
    /// somewhere below `id`, `parent` takes the place of `id` first, and
    /// then `id` goes below it: the two change roles.
    ///
    /// Returns false when nothing changed.
    pub fn move_to(&mut self, id: NodeId, parent: Option<NodeId>) -> bool {
        if !self.contains(id) || parent == Some(id) {
            return false;
        }
        // The node is there already, after the other ones.
        if self.parent(id) == parent && self.children(parent).last() == Some(&id) {
            return false;
        }

        if let Some(parent) = parent {
            if !self.contains(parent) {
                return false;
            }
            if self.is_inside(parent, id) {
                let place = self.parent(id);
                self.detach(parent);
                let siblings = self.children_mut(place);
                let position = siblings
                    .iter()
                    .position(|&sibling| sibling == id)
                    .unwrap_or(siblings.len());
                siblings.insert(position, parent);
                self.set_parent(parent, place);
            }
        }

        self.detach(id);
        self.children_mut(parent).push(id);
        self.set_parent(id, parent);

        true
    }

    /// Puts `id`, with all nodes below it, right before `anchor` or right
    /// after it, below the parent of `anchor`.
    ///
    /// Returns false when nothing changed. A node does not go beside a node
    /// of its own branch: there is no place for it there.
    pub fn move_beside(&mut self, id: NodeId, anchor: NodeId, after: bool) -> bool {
        if !self.contains(id) || !self.contains(anchor) || self.is_inside(anchor, id) {
            return false;
        }
        let parent = self.parent(anchor);
        let before = self.children(parent).to_vec();

        self.detach(id);
        let siblings = self.children_mut(parent);
        let position = siblings
            .iter()
            .position(|&sibling| sibling == anchor)
            .map_or(siblings.len(), |position| position + usize::from(after));
        siblings.insert(position, id);
        self.set_parent(id, parent);

        self.children(parent) != before
    }

    /// Puts `id`, with all nodes below it, below `parent`, before the nodes
    /// that are already there.
    ///
    /// Returns false when nothing changed. A node does not go below a node
    /// of its own branch here: see [`Tree::move_to`] for that.
    pub fn move_first(&mut self, id: NodeId, parent: NodeId) -> bool {
        if !self.contains(id) || !self.contains(parent) || self.is_inside(parent, id) {
            return false;
        }
        if self.children(Some(parent)).first() == Some(&id) {
            return false;
        }

        self.detach(id);
        self.children_mut(Some(parent)).insert(0, id);
        self.set_parent(id, Some(parent));

        true
    }

    /// Moves `id` by `step` places among the nodes with the same parent.
    /// A negative step is toward the first one. Returns false when the
    /// node is already at that end.
    pub fn shift(&mut self, id: NodeId, step: isize) -> bool {
        let Some(target) = self.shifted(id, step) else {
            return false;
        };
        let parent = self.parent(id);
        let siblings = self.children_mut(parent);
        siblings.retain(|&sibling| sibling != id);
        siblings.insert(target, id);

        true
    }

    /// True when [`Tree::shift`] with this step moves the node.
    pub fn can_shift(&self, id: NodeId, step: isize) -> bool {
        self.shifted(id, step).is_some()
    }

    /// The place of `id` among its siblings after a move by `step`. `None`
    /// when the node does not move.
    fn shifted(&self, id: NodeId, step: isize) -> Option<usize> {
        if !self.contains(id) {
            return None;
        }
        let siblings = self.children(self.parent(id));
        let position = siblings.iter().position(|&sibling| sibling == id)?;
        let target = position.saturating_add_signed(step).min(siblings.len() - 1);

        (target != position).then_some(target)
    }

    /// The nodes below `parent`, or the nodes of the top level.
    fn children(&self, parent: Option<NodeId>) -> &[NodeId] {
        match parent.and_then(|parent| self.nodes.get(&parent)) {
            Some(node) => &node.children,
            None => &self.roots,
        }
    }

    fn children_mut(&mut self, parent: Option<NodeId>) -> &mut Vec<NodeId> {
        match parent.and_then(|parent| self.nodes.get_mut(&parent)) {
            Some(node) => &mut node.children,
            None => &mut self.roots,
        }
    }

    /// Takes `id` out of the list of its parent. Its own link stays.
    fn detach(&mut self, id: NodeId) {
        let parent = self.parent(id);
        self.children_mut(parent).retain(|&sibling| sibling != id);
    }

    fn set_parent(&mut self, id: NodeId, parent: Option<NodeId>) {
        if let Some(node) = self.nodes.get_mut(&id) {
            node.parent = parent;
        }
    }

    /// All nodes in the order they are shown, each with its depth.
    pub fn flatten(&self) -> Vec<(NodeId, usize)> {
        let mut ordered = Vec::with_capacity(self.nodes.len());
        // Reversed, so the first sibling is on top of the stack.
        let mut pending: Vec<(NodeId, usize)> =
            self.roots.iter().rev().map(|&id| (id, 0)).collect();

        while let Some((id, depth)) = pending.pop() {
            ordered.push((id, depth));
            if let Some(node) = self.nodes.get(&id) {
                pending.extend(node.children.iter().rev().map(|&child| (child, depth + 1)));
            }
        }

        ordered
    }

    /// Removes a node and everything below it. Returns the removed ids.
    pub fn remove(&mut self, id: NodeId) -> Vec<NodeId> {
        let Some(node) = self.nodes.get(&id) else {
            return Vec::new();
        };

        let siblings = match node.parent {
            Some(parent) => self.nodes.get_mut(&parent).map(|node| &mut node.children),
            None => Some(&mut self.roots),
        };
        if let Some(siblings) = siblings {
            siblings.retain(|&sibling| sibling != id);
        }

        let mut removed = Vec::new();
        let mut pending = vec![id];
        while let Some(current) = pending.pop() {
            if let Some(node) = self.nodes.remove(&current) {
                pending.extend(node.children);
                removed.push(current);
            }
        }

        removed
    }

    /// The node to show when `id` goes away: the next sibling, then the
    /// previous sibling, then the parent.
    pub fn successor(&self, id: NodeId) -> Option<NodeId> {
        let node = self.nodes.get(&id)?;
        let siblings = match node.parent {
            Some(parent) => &self.nodes.get(&parent)?.children,
            None => &self.roots,
        };
        let position = siblings.iter().position(|&sibling| sibling == id)?;

        siblings
            .get(position + 1)
            .or_else(|| position.checked_sub(1).and_then(|i| siblings.get(i)))
            .copied()
            .or(node.parent)
    }

    /// The node `step` positions after `id` in display order. It wraps around.
    pub fn neighbor(&self, id: NodeId, step: isize) -> Option<NodeId> {
        let ordered = self.flatten();
        let position = ordered.iter().position(|&(node, _)| node == id)?;
        let count = ordered.len() as isize;
        let target = (position as isize + step).rem_euclid(count);

        Some(ordered[target as usize].0)
    }
}

#[cfg(test)]
mod tests;
