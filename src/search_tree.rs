//! Per-player Smitsimax tree, and its reuse from one turn to the next.
//!
//! A node only knows its own player's actions: the child for action `a` is reached
//! whatever the others played. After a real turn, the child for the action this
//! player really took is therefore the right root for the next search.

use crate::game::ACTIONS;

pub const MAX_NODES: usize = 100_000;

#[derive(Clone, Copy, Default)]
pub struct Node {
    pub visits: [u32; ACTIONS],
    pub value: [f32; ACTIONS],
    pub child: [u32; ACTIONS], // 0 = not expanded (root is never a child)
    pub total: u32,
}

/// Keeps only the subtree under `root`, renumbered so that `root` becomes node 0.
/// Visit counts are scaled by `keep` (means unchanged): old statistics were gathered
/// before the opponents' real moves, so fresh iterations must be able to outvote them.
/// Children whose action is left with no visit are dropped.
pub fn keep_subtree(tree: &mut Vec<Node>, root: u32, keep: f32) {
    let mut kept = vec![tree[root as usize]];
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
                kept.push(tree[c as usize]);
            }
        }
        i += 1;
    }
    *tree = kept;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keep_subtree_renumbers_the_kept_branch() {
        // 0 -a1-> 1 -a2-> 3 -a0-> 4, 0 -a0-> 2 (not under 1).
        let mut tree = vec![Node::default(); 5];
        tree[0].child[1] = 1;
        tree[0].child[0] = 2;
        tree[1].child[2] = 3;
        tree[1].visits[2] = 8;
        tree[1].value[2] = 4.0;
        tree[3].visits[0] = 1;
        tree[3].child[0] = 4;
        keep_subtree(&mut tree, 1, 0.5);
        assert_eq!(tree.len(), 2);
        assert_eq!((tree[0].child[2], tree[0].visits[2], tree[0].value[2], tree[0].total), (1, 4, 2.0, 4));
        assert_eq!((tree[1].visits[0], tree[1].value[0], tree[1].total), (0, 0.0, 0), "one visit scaled to none");
        assert_eq!(tree[1].child[0], 0, "node 4 is dropped: its action has no visit left");
    }
}
