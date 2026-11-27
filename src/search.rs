//! Smitsimax: decoupled MCTS for simultaneous moves.
//!
//! Each player has its own tree over its own actions. Every iteration both
//! players pick an action by UCB1 in their own tree (random rollout once out of
//! tree), the joint actions are simulated, and each player backs up its own
//! reward: its score minus the mean score of the others (zero-sum for 2 players).
//! Each opponent's most visited root action is our prediction of its move.

use crate::game::{xy, State, ACTIONS, ITEM_BOMB, P};
use crate::heuristic::{bombing_potential, chain_coverage};
use crate::rollout::{danger_map, rollout_action};
use crate::search_config::{Profiles, SearchConfig, MAX_DEPTH};
use crate::search_tree::{keep_subtree, Node, MAX_NODES};
use crate::trap_check::trap_mask;
use std::time::Instant;

const REWARD_SCALE: f32 = 0.2;
const NONE: u32 = u32::MAX;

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
    trees: [Vec<Node>; P],
    rng: Rng,
    profiles: Profiles,
    /// The profile of the current `run` (chosen by the players alive at its root).
    cfg: SearchConfig,
    /// `trees[p]` was rebased by `advance` and is the right root for the next `run`.
    reusable: [bool; P],
}

impl Search {
    pub fn new(seed: u64, profiles: Profiles) -> Search {
        // Grown on demand: the arena runs many searches with small trees.
        let trees = std::array::from_fn(|_| Vec::new());
        Search { trees, rng: Rng(seed | 1), profiles, cfg: profiles.crowd, reusable: [false; P] }
    }

    /// Players the search simulates: everyone alive, or only `me` and the
    /// `cfg.nearest` nearest living opponents (Manhattan distance, lowest id on ties).
    fn simulated(&self, root: &State, me: usize) -> [bool; P] {
        let alive: [bool; P] = std::array::from_fn(|p| root.players[p].alive);
        if self.cfg.nearest == 0 && self.cfg.radius <= 0 {
            return alive;
        }
        let (mx, my) = xy(root.players[me].pos);
        let dist = |p: usize| {
            let (x, y) = xy(root.players[p].pos);
            (x - mx).abs() + (y - my).abs()
        };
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
        for (t, reuse) in self.trees.iter_mut().zip(&mut self.reusable) {
            if !std::mem::take(reuse) {
                t.clear();
                t.push(Node::default());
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
        let best = |t: &Vec<Node>| (0..ACTIONS).max_by_key(|&a| t[0].visits[a]).unwrap_or(0);
        let mut actions: [usize; P] = std::array::from_fn(|p| best(&self.trees[p]));
        if trap & (1 << actions[me]) != 0 {
            // Most visited action that is not a trap, if the search tried one.
            let root_me = &self.trees[me][0];
            let safe = (0..ACTIONS).filter(|&a| trap & (1 << a) == 0 && root_me.visits[a] > 0);
            if let Some(a) = safe.max_by_key(|&a| root_me.visits[a]) {
                actions[me] = a;
            }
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
            let child = self.trees[p].first().map_or(0, |n| n.child[actions[p]]);
            self.reusable[p] = child != 0;
            if child != 0 {
                keep_subtree(&mut self.trees[p], child, self.cfg.reuse_keep);
            }
        }
    }

    /// Root statistics of player `p` after `run`: (visits, mean reward) per action slot.
    pub fn root_stats(&self, p: usize) -> [(u32, f32); ACTIONS] {
        let n = &self.trees[p][0];
        std::array::from_fn(|a| (n.visits[a], n.value[a] / n.visits[a].max(1) as f32))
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
            n.value[a] / v + self.cfg.ucb_c * (log_total / v).sqrt()
        };
        (0..ACTIONS)
            .filter(|&a| mask & (1 << a) != 0)
            .max_by(|&a, &b| ucb(a).total_cmp(&ucb(b)))
            .unwrap_or(0)
    }

    /// One iteration; players with `sim[p] == false` get no tree and no reward, and
    /// stand still unless `far_rollout`.
    fn iterate(&mut self, root: &State, me: usize, sim: &[bool; P]) {
        let cfg = self.cfg;
        let mut s = root.clone();
        let in_game = *sim;
        let has_tree = |p: usize| in_game[p] && (p == me || cfg.opponent_trees);
        let mut node: [u32; P] = std::array::from_fn(|p| if has_tree(p) { 0 } else { NONE });
        let mut expanded = [false; P];
        let mut path = [[(0u32, 0u8); MAX_DEPTH]; P];
        let mut path_len = [0usize; P];
        // Per-player score in boxes: boxes + items - death penalty, discounted by turn.
        let mut score = [0.0f32; P];
        // Round of elimination (u8::MAX = alive) and its discounted penalty, for `cfg.trade`.
        let mut died_at = [u8::MAX; P];
        let mut penalty = [0.0f32; P];
        let mut discount = 1.0f32;

        let duel = root.alive_count() <= 2;
        let play_on = cfg.play_on && duel;
        let mut game_over = false;
        for round in 0..cfg.depth {
            let was_alive: [bool; P] = std::array::from_fn(|p| s.players[p].alive);
            let gains = s.explode();
            for p in 0..P {
                score[p] += discount * gains[p] as f32;
                if was_alive[p] && !s.players[p].alive {
                    score[p] -= discount * cfg.death_value;
                    died_at[p] = round as u8;
                    penalty[p] = discount * cfg.death_value;
                }
            }
            if cfg.mutual_value > 0.0 {
                // Players eliminated in the same round are ranked by boxes: without this
                // their death penalties cancel out and trading lives looks free when behind.
                let died = |p: &usize| was_alive[*p] && !s.players[*p].alive;
                if (0..P).filter(died).count() > 1 {
                    let best = (0..P).filter(died).map(|p| s.scored[p]).max().unwrap_or(0);
                    for p in (0..P).filter(died).filter(|&p| s.scored[p] < best) {
                        score[p] -= discount * cfg.mutual_value;
                    }
                }
            }
            let alive = s.alive_count();
            if alive <= 1 && was_alive.iter().filter(|&&a| a).count() > 1 {
                // The last elimination: the one left standing wins the real game.
                for p in (0..P).filter(|&p| s.players[p].alive) {
                    score[p] += discount * cfg.win_value;
                }
            }
            if alive == 0 || (alive == 1 && !play_on) {
                game_over = true; // last one standing wins; ties decided by boxes
                break;
            }
            let mut acts = [0usize; P];
            // Players without a tree play the rollout policy: simulated ones always,
            // far opponents (outside `nearest`) only with `far_rollout`, else they stand still.
            let moves = |p: usize| in_game[p] || cfg.far_rollout;
            let danger = (0..P).any(|p| moves(p) && node[p] == NONE).then(|| danger_map(&s));
            for p in 0..P {
                let mask = s.legal_mask(p);
                if node[p] == NONE {
                    acts[p] = match &danger {
                        Some(d) if moves(p) && s.players[p].alive => rollout_action(&s, p, d, cfg.bomb_odds, cfg.fresh_odds, self.rng.next()),
                        _ => 0,
                    };
                    continue;
                }
                let a = self.select(p, node[p], mask);
                acts[p] = a;
                path[p][path_len[p]] = (node[p], a as u8);
                path_len[p] += 1;
                node[p] = self.descend(p, node[p], a, &mut expanded[p]);
            }
            if cfg.waste_value > 0.0 && acts.iter().any(|&a| a >= 5) {
                // A bomb that reaches no box left untargeted wastes a slot for 8 turns.
                let targeted = danger.unwrap_or_else(|| danger_map(&s));
                let scarce = |p: usize| !cfg.waste_last_only || s.players[p].bombs_left == 1;
                for p in (0..P).filter(|&p| acts[p] >= 5 && scarce(p) && !s.bomb_has_fresh_box(p, &targeted)) {
                    score[p] -= discount * cfg.waste_value;
                }
            }
            let picked = s.act(acts);
            for p in (0..P).filter(|&p| picked[p] != 0) {
                score[p] += discount * item_worth(&cfg, &s, p, picked[p]);
            }
            discount *= cfg.gamma;
        }
        if !game_over {
            if cfg.chain_value > 0.0 {
                // Area the players' bomb chains threaten, before they are resolved below.
                let cover = chain_coverage(&s);
                for p in (0..P).filter(|&p| s.players[p].alive) {
                    score[p] += discount * cfg.chain_value * cover[p] as f32;
                }
            }
            // Let bombs still ticking go off so their boxes are credited. Players stand
            // still here, so deaths are ignored (they could still dodge in reality).
            for _ in 0..8 {
                if s.bombs().is_empty() {
                    break;
                }
                let gains = s.explode();
                for p in 0..P {
                    score[p] += discount * gains[p] as f32;
                }
                s.act([0; P]);
            }
            for p in (0..P).filter(|&p| s.players[p].alive) {
                score[p] += discount * cfg.potential_weight * bombing_potential(&s, p);
            }
        }

        // Reward of p = own score - mean score of the other players in the game
        // (zero-sum with two players).
        let players = in_game.iter().filter(|&&g| g).count().max(2) as f32;
        let total: f32 = (0..P).filter(|&p| in_game[p]).map(|p| score[p]).sum();
        for p in (0..P).filter(|&p| in_game[p]) {
            // Without trades, opponents eliminated with p don't count as dead for p.
            let traded: f32 = if cfg.trade || died_at[p] == u8::MAX {
                0.0
            } else {
                (0..P).filter(|&q| q != p && in_game[q] && died_at[q] == died_at[p]).map(|q| penalty[q]).sum()
            };
            let r = REWARD_SCALE * (score[p] - (total + traded - score[p]) / (players - 1.0));
            for &(n, a) in &path[p][..path_len[p]] {
                let node = &mut self.trees[p][n as usize];
                node.visits[a as usize] += 1;
                node.value[a as usize] += r;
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

/// Value of the item of kind `kind` that `p` just picked (its effect already applied).
fn item_worth(cfg: &SearchConfig, s: &State, p: usize, kind: u8) -> f32 {
    let pl = &s.players[p];
    let (value, cap, extra, before) = if kind == ITEM_BOMB {
        let on_map = s.bombs().iter().filter(|b| b.owner as usize == p).count();
        (cfg.bomb_item, cfg.bomb_cap, cfg.bomb_extra, pl.bombs_left as usize + on_map - 1)
    } else {
        (cfg.range_item, cfg.range_cap, cfg.range_extra, pl.range as usize - 1)
    };
    if cap > 0 && before >= cap as usize {
        value * extra
    } else {
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::ITEM_RANGE;

    #[test]
    fn items_past_the_cap_are_worth_less() {
        let cfg = SearchConfig { bomb_item: 2.0, bomb_cap: 4, bomb_extra: 0.25, range_cap: 5, range_extra: 0.5, ..Default::default() };
        let mut s = State::empty();
        s.players[0].bombs_left = 4; // just picked: capacity 3 -> 4
        assert_eq!(item_worth(&cfg, &s, 0, ITEM_BOMB), 2.0);
        s.players[0].bombs_left = 5; // capacity 4 -> 5
        assert_eq!(item_worth(&cfg, &s, 0, ITEM_BOMB), 0.5);
        s.players[0].range = 6; // range 5 -> 6
        assert_eq!(item_worth(&cfg, &s, 0, ITEM_RANGE), cfg.range_item * 0.5);
        let off = SearchConfig::default();
        assert_eq!(item_worth(&off, &s, 0, ITEM_BOMB), off.bomb_item, "no cap by default");
    }
}
