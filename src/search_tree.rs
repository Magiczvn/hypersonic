//! Per-player Smitsimax tree. A node only knows its own player's actions: the child
//! for action `a` is reached whatever the others played.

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

    /// Most visited root action (the last one on ties).
    pub fn best_root_action(&self) -> usize {
        (0..ACTIONS).max_by_key(|&a| self.nodes[0].visits[a]).unwrap_or(0)
    }

    /// The root action to play, among the visited ones outside `banned` (all of them
    /// when that leaves none): the most visited, or with `pick_share > 0` the best mean
    /// among those with at least `pick_share` of the top visit count. Visits alone can
    /// trail the mean: a fatal bomb drop with -0.80 still had more visits than the same
    /// step without the bomb at -0.03 (game 929599238, turn 58).
    pub fn choose_root_action(&self, banned: u16, pick_share: f32) -> usize {
        let stats = self.root_stats();
        let visited = |a: &usize| stats[*a].0 > 0;
        let allowed: Vec<usize> = match (0..ACTIONS).filter(visited).filter(|a| banned & (1 << a) == 0).collect::<Vec<_>>() {
            v if v.is_empty() => (0..ACTIONS).filter(visited).collect(),
            v => v,
        };
        let Some(&most) = allowed.iter().max_by_key(|&&a| stats[a].0) else { return self.best_root_action() };
        if pick_share <= 0.0 {
            return most;
        }
        let floor = stats[most].0 as f32 * pick_share;
        allowed.into_iter().filter(|&a| stats[a].0 as f32 >= floor).max_by(|&a, &b| stats[a].1.total_cmp(&stats[b].1)).unwrap_or(most)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_walk_expands_one_node_and_backup_credits_its_path() {
        let mut tree = Tree::new();
        tree.reset();
        let mut expanded = false;
        assert_eq!(tree.descend(0, 3, &mut expanded), OUT, "new child: the walk leaves the tree");
        assert!(expanded);
        tree.backup(&[(0, 3)], 0.5);
        assert_eq!(tree.root_stats()[3], (1, 0.5));
        assert_eq!(tree.best_root_action(), 3);
        assert_eq!(tree.descend(0, 3, &mut false), 1, "the child exists now");
    }

    #[test]
    fn root_choice_by_visits_mean_and_bans() {
        let mut tree = Tree::new();
        tree.reset();
        // Action 8: 10 visits, mean -0.8; action 3: 9 visits, mean 0.0; action 1: 2 visits, mean 1.0.
        for _ in 0..10 {
            tree.backup(&[(0, 8)], -0.8);
        }
        for _ in 0..9 {
            tree.backup(&[(0, 3)], 0.0);
        }
        tree.backup(&[(0, 1)], 1.0);
        tree.backup(&[(0, 1)], 1.0);
        assert_eq!(tree.choose_root_action(0, 0.0), 8, "most visited");
        assert_eq!(tree.choose_root_action(0, 0.5), 3, "best mean among those with >= half the top visits");
        assert_eq!(tree.choose_root_action(1 << 8, 0.0), 3, "banned action skipped");
        assert_eq!(tree.choose_root_action(1 << 8 | 1 << 3 | 1 << 1, 0.0), 8, "all visited banned: ban ignored");
        assert_eq!(tree.choose_root_action(0, 0.0), tree.best_root_action());
    }
}
