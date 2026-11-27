//! Per-player Smitsimax tree, and its reuse from one turn to the next.
//!
//! A node only knows its own player's actions: the child for action `a` is reached
//! whatever the others played. After a real turn, the child for the action this
//! player really took is therefore the right root for the next search.

use crate::game::ACTIONS;
use crate::rng::Rng;

const MAX_NODES: usize = 100_000;
/// Node id of a player that has no tree or has left it for this iteration.
pub const OUT: u32 = u32::MAX;

#[derive(Clone, Copy, Default)]
struct Node {
    visits: [u32; ACTIONS],
    value: [f32; ACTIONS],
    child: [u32; ACTIONS], // 0 = not expanded (root is never a child)
    total: u32,
}

/// Node 0 is the root.
pub struct Tree {
    nodes: Vec<Node>,
}

impl Tree {
    /// Empty and grown on demand: the arena runs many searches with small trees.
    pub fn new() -> Tree {
        Tree { nodes: Vec::new() }
    }

    /// A fresh root, nothing else.
    pub fn reset(&mut self) {
        self.nodes.clear();
        self.nodes.push(Node::default());
    }

    /// UCB1 choice at `node` among the actions of `mask`; unvisited ones first, at random.
    pub fn select(&self, node: u32, mask: u16, ucb_c: f32, rng: &mut Rng) -> usize {
        let n = &self.nodes[node as usize];
        let unvisited = (0..ACTIONS).filter(|&a| mask & (1 << a) != 0 && n.visits[a] == 0);
        let unvisited_mask = unvisited.fold(0u16, |m, a| m | (1 << a));
        if unvisited_mask != 0 {
            return rng.pick(unvisited_mask);
        }
        let log_total = (n.total.max(1) as f32).ln();
        let ucb = |a: usize| {
            let v = n.visits[a] as f32;
            n.value[a] / v + ucb_c * (log_total / v).sqrt()
        };
        (0..ACTIONS)
            .filter(|&a| mask & (1 << a) != 0)
            .max_by(|&a, &b| ucb(a).total_cmp(&ucb(b)))
            .unwrap_or(0)
    }

    /// Child of `node` for action `a`. A missing child is created at most once per
    /// iteration (`expanded`), and the walk then leaves the tree (`OUT`).
    pub fn descend(&mut self, node: u32, a: usize, expanded: &mut bool) -> u32 {
        let child = self.nodes[node as usize].child[a];
        if child != 0 {
            return child;
        }
        if !*expanded && self.nodes.len() < MAX_NODES {
            *expanded = true;
            self.nodes.push(Node::default());
            self.nodes[node as usize].child[a] = (self.nodes.len() - 1) as u32;
        }
        OUT
    }

    /// Adds reward `r` to every (node, action) of `path`.
    pub fn backup(&mut self, path: &[(u32, u8)], r: f32) {
        for &(n, a) in path {
            let node = &mut self.nodes[n as usize];
            node.visits[a as usize] += 1;
            node.value[a as usize] += r;
            node.total += 1;
        }
    }

    /// Root statistics: (visits, mean reward) per action slot.
    pub fn root_stats(&self) -> [(u32, f32); ACTIONS] {
        let n = &self.nodes[0];
        std::array::from_fn(|a| (n.visits[a], n.value[a] / n.visits[a].max(1) as f32))
    }

    /// Most visited root action among those `allowed` accepts (the last one on ties).
    pub fn best_root_action(&self, allowed: impl Fn(usize) -> bool) -> Option<usize> {
        (0..ACTIONS).filter(|&a| allowed(a)).max_by_key(|&a| self.nodes[0].visits[a])
    }

    /// Makes the root's child for action `a` the new root (see `keep_subtree`).
    /// false when there is no such child: the tree is then left as it is.
    pub fn advance(&mut self, a: usize, keep: f32) -> bool {
        let child = self.nodes.first().map_or(0, |n| n.child[a]);
        if child != 0 {
            self.keep_subtree(child, keep);
        }
        child != 0
    }

    /// Keeps only the subtree under `root`, renumbered so that `root` becomes node 0.
    /// Visit counts are scaled by `keep` (means unchanged): old statistics were gathered
    /// before the opponents' real moves, so fresh iterations must be able to outvote them.
    /// Children whose action is left with no visit are dropped.
    fn keep_subtree(&mut self, root: u32, keep: f32) {
        let mut kept = vec![self.nodes[root as usize]];
        let mut i = 0;
        while i < kept.len() {
            let n = &mut kept[i];
            for a in 0..ACTIONS {
                let v = (n.visits[a] as f32 * keep) as u32;
                n.value[a] = if n.visits[a] > 0 { n.value[a] / n.visits[a] as f32 * v as f32 } else { 0.0 };
                n.visits[a] = v;
            }
            n.total = n.visits.iter().sum();
            for a in 0..ACTIONS {
                let c = kept[i].child[a];
                // A child left without visits would make the search play its subtree at
                // random (the tree policy is blind until visited), worse than a rollout.
                kept[i].child[a] = 0;
                if c != 0 && kept[i].visits[a] > 0 {
                    kept[i].child[a] = kept.len() as u32;
                    kept.push(self.nodes[c as usize]);
                }
            }
            i += 1;
        }
        self.nodes = kept;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keep_subtree_renumbers_the_kept_branch() {
        // 0 -a1-> 1 -a2-> 3 -a0-> 4, 0 -a0-> 2 (not under 1).
        let mut nodes = vec![Node::default(); 5];
        nodes[0].child[1] = 1;
        nodes[0].child[0] = 2;
        nodes[1].child[2] = 3;
        nodes[1].visits[2] = 8;
        nodes[1].value[2] = 4.0;
        nodes[3].visits[0] = 1;
        nodes[3].child[0] = 4;
        let mut tree = Tree { nodes };
        assert!(tree.advance(1, 0.5));
        let n = &tree.nodes;
        assert_eq!(n.len(), 2);
        assert_eq!((n[0].child[2], n[0].visits[2], n[0].value[2], n[0].total), (1, 4, 2.0, 4));
        assert_eq!((n[1].visits[0], n[1].value[0], n[1].total), (0, 0.0, 0), "one visit scaled to none");
        assert_eq!(n[1].child[0], 0, "node 4 is dropped: its action has no visit left");
        assert!(!tree.advance(5, 0.5), "no child for that action");
    }

    #[test]
    fn a_walk_expands_one_node_and_backup_credits_its_path() {
        let mut tree = Tree::new();
        tree.reset();
        let mut expanded = false;
        assert_eq!(tree.descend(0, 3, &mut expanded), OUT, "new child: the walk leaves the tree");
        assert!(expanded);
        tree.backup(&[(0, 3)], 0.5);
        assert_eq!(tree.root_stats()[3], (1, 0.5));
        assert_eq!(tree.best_root_action(|_| true), Some(3));
        assert_eq!(tree.best_root_action(|a| a != 3), Some(9), "ties go to the last action");
        assert_eq!(tree.descend(0, 3, &mut false), 1, "the child exists now");
    }
}
