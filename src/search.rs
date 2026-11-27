//! Smitsimax: decoupled MCTS for simultaneous moves.
//!
//! Each player has its own tree over its own actions. Every iteration both
//! players pick an action by UCB1 in their own tree (random rollout once out of
//! tree), the joint actions are simulated, and each player backs up its own
//! reward: its score minus the mean score of the others (zero-sum for 2 players).
//! Each opponent's most visited root action is our prediction of its move.

use crate::bitboard::Bits;
use crate::game::{manhattan, State, ACTIONS, P};
use crate::reward::Tally;
use crate::rng::Rng;
use crate::rollout::{danger_map, rollout_action};
use crate::search_config::{SearchConfig, MAX_DEPTH};
use crate::search_profiles::Profiles;
use crate::search_tree::{Tree, OUT};
use crate::trap_check::trap_mask;
use std::time::Instant;

pub struct SearchResult {
    /// Best action per player id (most visited at the root).
    pub actions: [usize; P],
    pub iterations: u32,
}

/// How long a search may run.
#[derive(Clone, Copy)]
pub enum Budget {
    /// Wall clock (the real bot).
    Until(Instant),
    /// Fixed iteration count (the local arena: reproducible, load-independent).
    #[allow(dead_code)] // used by the arena binary
    Iterations(u32),
}

pub struct Search {
    trees: [Tree; P],
    rng: Rng,
    profiles: Profiles,
    /// The profile of the current `run` (chosen from its root).
    cfg: SearchConfig,
    /// `trees[p]` was rebased by `advance` and is the right root for the next `run`.
    reusable: [bool; P],
}

/// Where each player stands in its tree during one iteration.
struct Walk {
    /// Current node, `OUT` without a tree or once out of it.
    node: [u32; P],
    expanded: [bool; P],
    /// (node, action) pairs to back the reward up to.
    path: [[(u32, u8); MAX_DEPTH]; P],
    len: [usize; P],
}

impl Search {
    pub fn new(seed: u64, profiles: Profiles) -> Search {
        let trees = std::array::from_fn(|_| Tree::new());
        Search { trees, rng: Rng::new(seed), profiles, cfg: profiles.crowd, reusable: [false; P] }
    }

    /// Players the search simulates: everyone alive, or only `me` and the
    /// `cfg.nearest` nearest living opponents (Manhattan distance, lowest id on ties).
    fn simulated(&self, root: &State, me: usize) -> [bool; P] {
        let alive: [bool; P] = std::array::from_fn(|p| root.players[p].alive);
        if self.cfg.nearest == 0 && self.cfg.radius <= 0 {
            return alive;
        }
        let dist = |p: usize| manhattan(root.players[p].pos, root.players[me].pos);
        let mut opponents: Vec<usize> = (0..P).filter(|&p| p != me && alive[p]).collect();
        opponents.sort_by_key(|&p| (dist(p), p));
        let mut sim = [false; P];
        sim[me] = true;
        if self.cfg.radius > 0 {
            opponents.retain(|&p| dist(p) <= self.cfg.radius);
        } else {
            opponents.truncate(self.cfg.nearest);
        }
        for &p in &opponents {
            sim[p] = true;
        }
        sim
    }

    /// Searches from `root` for player `me` (whose tree always exists).
    pub fn run(&mut self, root: &State, me: usize, budget: Budget) -> SearchResult {
        self.cfg = self.profiles.for_root(root);
        let sim = self.simulated(root, me);
        let trap = if self.cfg.trap_near > 0 { trap_mask(root, me, self.cfg.trap_near) } else { 0 };
        for (tree, reuse) in self.trees.iter_mut().zip(&mut self.reusable) {
            if !std::mem::take(reuse) {
                tree.reset();
            }
        }
        let mut iterations = 0u32;
        loop {
            let done = match budget {
                // Check the clock every 32 iterations. (`is_multiple_of` is too new for CodinGame's rustc.)
                #[allow(clippy::manual_is_multiple_of)]
                Budget::Until(deadline) => iterations % 32 == 0 && Instant::now() >= deadline,
                Budget::Iterations(n) => iterations >= n,
            };
            if done {
                break;
            }
            self.iterate(root, me, &sim);
            iterations += 1;
        }
        let mut actions: [usize; P] = std::array::from_fn(|p| self.trees[p].best_root_action(|_| true).unwrap_or(0));
        if trap & (1 << actions[me]) != 0 {
            // Most visited action that is not a trap, if the search tried one.
            let stats = self.trees[me].root_stats();
            let safe = self.trees[me].best_root_action(|a| trap & (1 << a) == 0 && stats[a].0 > 0);
            actions[me] = safe.unwrap_or(actions[me]);
        }
        SearchResult { actions, iterations }
    }

    /// After a real turn (`actions` = what everyone played), keeps each player's
    /// subtree under its own action as the root of the next search (`cfg.reuse_tree`).
    pub fn advance(&mut self, actions: [usize; P]) {
        if !self.cfg.reuse_tree {
            return;
        }
        for p in 0..P {
            self.reusable[p] = self.trees[p].advance(actions[p], self.cfg.reuse_keep);
        }
    }

    /// Root statistics of player `p` after `run`: (visits, mean reward) per action slot.
    pub fn root_stats(&self, p: usize) -> [(u32, f32); ACTIONS] {
        self.trees[p].root_stats()
    }

    /// One iteration; players with `in_game[p] == false` get no tree and no reward,
    /// and stand still unless `far_rollout`.
    fn iterate(&mut self, root: &State, me: usize, in_game: &[bool; P]) {
        let cfg = self.cfg;
        let mut s = root.clone();
        let has_tree = |p: usize| in_game[p] && (p == me || cfg.opponent_trees);
        let mut walk = Walk {
            node: std::array::from_fn(|p| if has_tree(p) { 0 } else { OUT }),
            expanded: [false; P],
            path: [[(0u32, 0u8); MAX_DEPTH]; P],
            len: [0; P],
        };
        let mut tally = Tally::new();
        // See `SearchConfig::play_on`.
        let play_on = cfg.play_on && root.alive_count() <= 2;
        let mut game_over = false;
        for round in 0..cfg.depth {
            let was_alive: [bool; P] = std::array::from_fn(|p| s.players[p].alive);
            let gains = s.explode();
            tally.explosions(&cfg, &s, &was_alive, &gains, round);
            let alive = s.alive_count();
            if alive == 0 || (alive == 1 && !play_on) {
                game_over = true; // last one standing wins; ties decided by boxes
                break;
            }
            let (acts, danger) = self.choose_actions(&s, in_game, &mut walk);
            tally.wasted_bombs(&cfg, &s, &acts, danger);
            let picked = s.act(acts);
            tally.items(&cfg, &s, &picked);
            tally.end_round(&cfg);
        }
        if !game_over {
            tally.leaf(&cfg, s);
        }
        let rewards = tally.rewards(&cfg, in_game);
        for p in (0..P).filter(|&p| in_game[p]) {
            self.trees[p].backup(&walk.path[p][..walk.len[p]], rewards[p]);
        }
    }

    /// Everyone's action for this round of an iteration: by UCB for players still in
    /// their tree (recorded on `walk`), by the rollout policy for the others. Also
    /// returns the danger map when the rollout policy needed it.
    fn choose_actions(&mut self, s: &State, in_game: &[bool; P], walk: &mut Walk) -> ([usize; P], Option<Bits>) {
        let cfg = self.cfg;
        let mut acts = [0usize; P];
        // Players without a tree play the rollout policy: simulated ones always,
        // far opponents (outside `nearest`) only with `far_rollout`, else they stand still.
        let moves = |p: usize| in_game[p] || cfg.far_rollout;
        let danger = (0..P).any(|p| moves(p) && walk.node[p] == OUT).then(|| danger_map(s));
        for p in 0..P {
            if walk.node[p] == OUT {
                acts[p] = match &danger {
                    Some(d) if moves(p) && s.players[p].alive => rollout_action(s, p, d, cfg.bomb_odds, cfg.fresh_odds, self.rng.next_u64()),
                    _ => 0,
                };
                continue;
            }
            let a = self.trees[p].select(walk.node[p], s.legal_mask(p), cfg.ucb_c, &mut self.rng);
            acts[p] = a;
            walk.path[p][walk.len[p]] = (walk.node[p], a as u8);
            walk.len[p] += 1;
            walk.node[p] = self.trees[p].descend(walk.node[p], a, &mut walk.expanded[p]);
        }
        (acts, danger)
    }
}
