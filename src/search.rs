//! Smitsimax: decoupled MCTS for simultaneous moves.
//!
//! Each player has its own tree over its own actions. Every iteration both
//! players pick an action by UCB1 in their own tree (random rollout once out of
//! tree), the joint actions are simulated, and the reward is backed up:
//! +reward for player 0, -reward for player 1 (zero-sum on score difference).
//! The opponent's most visited root action is our prediction of its move.

use crate::game::{State, ACTIONS};
use crate::heuristic::bombing_potential;
use std::time::Instant;

const DEPTH: usize = 14;
const GAMMA: f32 = 0.95;
const POTENTIAL_WEIGHT: f32 = 0.5;
/// Reward for picking an item, in boxes (more range / bombs = more boxes later).
const ITEM_VALUE: f32 = 0.6;
/// Reward for outliving the opponent (game over), in boxes.
const DEATH_VALUE: f32 = 30.0;
const REWARD_SCALE: f32 = 0.2;
const UCB_C: f32 = 0.8;
const MAX_NODES: usize = 150_000;
const NONE: u32 = u32::MAX;

#[derive(Clone, Copy, Default)]
struct Node {
    visits: [u32; ACTIONS],
    value: [f32; ACTIONS],
    child: [u32; ACTIONS], // 0 = not expanded (root is never a child)
    total: u32,
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// Uniform pick among the set bits of a non-empty mask.
    fn pick(&mut self, mask: u16) -> usize {
        let k = (self.next() % mask.count_ones() as u64) as u32;
        let mut m = mask;
        for _ in 0..k {
            m &= m - 1;
        }
        m.trailing_zeros() as usize
    }
}

pub struct SearchResult {
    /// Best action per player id (most visited at the root).
    pub actions: [usize; 2],
    pub iterations: u32,
}

pub struct Search {
    trees: [Vec<Node>; 2],
    rng: Rng,
}

impl Search {
    pub fn new(seed: u64) -> Search {
        let pool = || Vec::with_capacity(MAX_NODES);
        Search { trees: [pool(), pool()], rng: Rng(seed | 1) }
    }

    pub fn run(&mut self, root: &State, deadline: Instant) -> SearchResult {
        for t in &mut self.trees {
            t.clear();
            t.push(Node::default());
        }
        let mut iterations = 0u32;
        // Check the clock every 32 iterations. (`is_multiple_of` is too new for CodinGame's rustc.)
        #[allow(clippy::manual_is_multiple_of)]
        while iterations % 32 != 0 || Instant::now() < deadline {
            self.iterate(root);
            iterations += 1;
        }
        let best = |t: &Vec<Node>| (0..ACTIONS).max_by_key(|&a| t[0].visits[a]).unwrap_or(0);
        SearchResult { actions: [best(&self.trees[0]), best(&self.trees[1])], iterations }
    }

    fn select(&mut self, p: usize, node: u32, mask: u16) -> usize {
        let n = &self.trees[p][node as usize];
        let unvisited = (0..ACTIONS).filter(|&a| mask & (1 << a) != 0 && n.visits[a] == 0);
        let unvisited_mask = unvisited.fold(0u16, |m, a| m | (1 << a));
        if unvisited_mask != 0 {
            return self.rng.pick(unvisited_mask);
        }
        let log_total = (n.total.max(1) as f32).ln();
        let ucb = |a: usize| {
            let v = n.visits[a] as f32;
            n.value[a] / v + UCB_C * (log_total / v).sqrt()
        };
        (0..ACTIONS)
            .filter(|&a| mask & (1 << a) != 0)
            .max_by(|&a, &b| ucb(a).total_cmp(&ucb(b)))
            .unwrap_or(0)
    }

    fn iterate(&mut self, root: &State) {
        let mut s = root.clone();
        let mut node = [0u32; 2];
        let mut expanded = [false; 2];
        let mut path = [[(0u32, 0u8); DEPTH]; 2];
        let mut path_len = [0usize; 2];
        let (mut reward, mut discount) = (0.0f32, 1.0f32);

        let mut game_over = false;
        for _ in 0..DEPTH {
            let g = s.explode();
            reward += discount * (g[0] - g[1]) as f32;
            let alive = [s.players[0].alive, s.players[1].alive];
            if alive != [true, true] {
                // Survivor wins; both dead = decided by boxes (already counted).
                reward += discount * DEATH_VALUE * (alive[0] as i32 - alive[1] as i32) as f32;
                game_over = true;
                break;
            }
            let mut acts = [0usize; 2];
            for p in 0..2 {
                let mask = s.legal_mask(p);
                if node[p] == NONE {
                    acts[p] = self.rng.pick(mask);
                    continue;
                }
                let a = self.select(p, node[p], mask);
                acts[p] = a;
                path[p][path_len[p]] = (node[p], a as u8);
                path_len[p] += 1;
                node[p] = self.descend(p, node[p], a, &mut expanded[p]);
            }
            let picked = s.act(acts);
            reward += discount * ITEM_VALUE * (picked[0] - picked[1]) as f32;
            discount *= GAMMA;
        }
        // Let bombs still ticking go off so their boxes are credited. Players stand
        // still here, so deaths are ignored (they could still dodge in reality).
        for _ in 0..8 {
            if game_over || s.bombs.is_empty() {
                break;
            }
            let g = s.explode();
            reward += discount * (g[0] - g[1]) as f32;
            s.act([0, 0]);
        }
        if !game_over {
            reward += discount * POTENTIAL_WEIGHT * (bombing_potential(&s, 0) - bombing_potential(&s, 1));
        }
        let r = reward * REWARD_SCALE;

        for p in 0..2 {
            let signed = if p == 0 { r } else { -r };
            for &(n, a) in &path[p][..path_len[p]] {
                let node = &mut self.trees[p][n as usize];
                node.visits[a as usize] += 1;
                node.value[a as usize] += signed;
                node.total += 1;
            }
        }
    }

    /// Child of `node` for action `a`; creates it once per iteration, else leaves the tree.
    fn descend(&mut self, p: usize, node: u32, a: usize, expanded: &mut bool) -> u32 {
        let child = self.trees[p][node as usize].child[a];
        if child != 0 {
            return child;
        }
        let tree = &mut self.trees[p];
        if !*expanded && tree.len() < MAX_NODES {
            *expanded = true;
            tree.push(Node::default());
            let id = (tree.len() - 1) as u32;
            tree[node as usize].child[a] = id;
        }
        NONE
    }
}
