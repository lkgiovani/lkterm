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
mod tests {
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
}
