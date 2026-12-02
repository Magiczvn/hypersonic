//! Smitsimax: decoupled MCTS for simultaneous moves.
//!
//! Each player has its own tree over its own actions. Every iteration both
//! players pick an action by UCB1 in their own tree (random rollout once out of
//! tree), the joint actions are simulated, and each player backs up its own
//! reward: its score minus the mean score of the others (zero-sum for 2 players).
//! Each opponent's most visited root action is our prediction of its move.

use crate::beam_eval::Eval;
use crate::beam_turn;
use crate::escape::sealed_mask;
use crate::game::{State, ACTIONS, N, P};
use crate::heuristic::BoxRays;
use crate::reward::{Chase, Tally};
#[cfg(feature = "breakdown")]
use crate::reward::PARTS;
use crate::rng::Rng;
use crate::rollout::{danger_map, rollout_action, Policy};
use crate::rollout_targets::{box_distance, FAR};
use crate::search_config::{SearchConfig, MAX_DEPTH};
use crate::search_profiles::Profiles;
use crate::search_tree::{ln_table, Tree, OUT};
use crate::turn_diff::{infer_action, same_round};
use std::time::Instant;

#[cfg(feature = "profile")]
#[path = "search_probe.rs"]
pub mod probe;

/// `timed!(k, expr)`: with `--features profile`, adds the cycles of `expr` to section `k`
/// of `probe::NAMES`; otherwise just `expr`.
macro_rules! timed {
    ($k:expr, $e:expr) => {{
        #[cfg(feature = "profile")]
        let t = probe::now();
        let r = $e;
        #[cfg(feature = "profile")]
        probe::add($k, t);
        r
    }};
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
    trees: [Tree; P],
    rng: Rng,
    profiles: Profiles,
    /// The profile of the current `run` (chosen from its root).
    cfg: SearchConfig,
    /// With `tree_reuse`: the last root and who was in the game there.
    prev: Option<(State, [bool; P])>,
    /// Actions returned by the last `run`.
    last: [usize; P],
    /// With `rollout_boxes`: each player's `box_distance` map at the root.
    box_dist: [[u8; N]; P],
    /// Our player id (for `box_who`, `fearless`, `press`); 0 until `set_me`.
    me: usize,
    /// With `fearless` or `press`: set when we are locked last at the root of this `run`.
    chase: Option<Chase>,
    /// With `beam_leaf`: the beam evaluation of this run's root, scoring the iterations.
    leaf_eval: Option<Eval>,
    /// `search_tree::ln_table`, shared by the trees.
    ln: Vec<f32>,
    /// Feature `breakdown`: our reward split by source (`reward::PARTS`), summed per root action, and the count.
    #[cfg(feature = "breakdown")]
    breakdown: [([f64; PARTS.len()], u32); ACTIONS],
    /// Feature `breakdown`: our only root action (if legal), to price actions with equal effort.
    #[cfg(feature = "breakdown")]
    force: Option<usize>,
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
        Search {
            trees,
            rng: Rng::new(seed),
            profiles,
            cfg: profiles.quad,
            prev: None,
            last: [0; P],
            box_dist: [[FAR; N]; P],
            me: 0,
            chase: None,
            leaf_eval: None,
            ln: ln_table(),
            #[cfg(feature = "breakdown")]
            breakdown: [([0.0; PARTS.len()], 0); ACTIONS],
            #[cfg(feature = "breakdown")]
            force: None,
        }
    }

    /// Tells the search which player is ours (only `box_who` uses it).
    pub fn set_me(&mut self, me: usize) {
        self.me = me;
    }

    /// Searches from `root`. Every living player gets a tree, so the result holds our
    /// best move and the predicted move of every opponent alike.
    pub fn run(&mut self, root: &State, budget: Budget) -> SearchResult {
        let cfg = self.profiles.for_root(root);
        let in_game: [bool; P] = std::array::from_fn(|p| root.players[p].alive);
        if cfg.beam.enabled {
            // Stateless planner: no tree survives it, so a later Smitsimax turn starts clean.
            for tree in &mut self.trees {
                tree.reset();
            }
            self.cfg = cfg;
            self.prev = None;
            let (actions, iterations) = beam_turn::decide(root, self.me, &cfg.beam, budget);
            self.last = actions;
            return SearchResult { actions, iterations };
        }
        // Computed first so that their cost comes out of the budget.
        let reused = cfg.tree_reuse && self.reroot(root, &in_game, &cfg);
        if !reused {
            for tree in &mut self.trees {
                tree.reset();
            }
        }
        self.cfg = cfg;
        self.chase = if cfg.fearless || cfg.press > 0.0 { Chase::at(root, self.me) } else { None };
        self.prev = cfg.tree_reuse.then(|| (root.clone(), in_game));
        self.leaf_eval = cfg.beam.leaf.then(|| Eval::new(&cfg.beam, root));
        if cfg.rollout_boxes {
            let danger = danger_map(root);
            for p in (0..P).filter(|&p| in_game[p]) {
                self.box_dist[p] = box_distance(root, root.players[p].range, &danger);
            }
        }
        let sealed: [u16; P] = std::array::from_fn(|p| if cfg.seal_veto && in_game[p] { sealed_mask(root, p, cfg.seal_trade) } else { 0 });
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
            timed!(10, self.iterate(root, &in_game));
            iterations += 1;
        }
        let mut actions: [usize; P] = std::array::from_fn(|p| self.trees[p].choose_root_action(sealed[p], self.cfg.pick_share));
        if cfg.spare_margin > 0.0 && in_game[self.me] {
            actions[self.me] = self.spare_empty_bomb(root, actions[self.me], sealed[self.me]);
        }
        self.last = actions;
        SearchResult { actions, iterations }
    }

    /// `spare_margin`: our root bomb `a` that reaches no box becomes the same move without the
    /// bomb when that move is legal, not banned and its mean is within the margin. Forced-root
    /// replays priced such bombs like their twin; the free search favours the action it settled
    /// on (plans/reports/analysis-261202-0316-empty-bomb-premium.md).
    fn spare_empty_bomb(&self, root: &State, a: usize, banned: u16) -> usize {
        const BOMB: usize = 5;
        if a < BOMB {
            return a;
        }
        let twin = a - BOMB;
        let pl = &root.players[self.me];
        if root.legal_mask(self.me) & !banned & (1 << twin) == 0 || BoxRays::new(root).boxes_hit(pl.pos, pl.range) > 0 {
            return a;
        }
        let stats = self.trees[self.me].root_stats();
        let ((twin_visits, twin_mean), (_, mean)) = (stats[twin], stats[a]);
        if twin_visits > 0 && twin_mean >= mean - self.cfg.spare_margin {
            twin
        } else {
            a
        }
    }

    /// Moves every tree to the subtree of the action its player really played since the
    /// last `run`, when `root` is the round that followed it (same profile, same players
    /// in the game, and the simulator replays the inferred moves into `root`).
    fn reroot(&mut self, root: &State, in_game: &[bool; P], cfg: &SearchConfig) -> bool {
        let Some((before, was_in)) = &self.prev else { return false };
        if was_in != in_game || self.cfg != *cfg {
            return false;
        }
        let acts: [usize; P] = std::array::from_fn(|p| if in_game[p] { infer_action(before, root, p) } else { 0 });
        let mut sim = before.clone();
        sim.step(acts);
        if !same_round(&sim, root) {
            return false;
        }
        // A tree's statistics hold for the others' predicted moves (their most played
        // ones): keep it only when everyone else played those.
        let predicted = |q: usize| !in_game[q] || acts[q] == self.last[q];
        for p in 0..P {
            if in_game[p] && (0..P).filter(|&q| q != p).all(predicted) {
                self.trees[p].reroot(acts[p], root.legal_mask(p), cfg.reuse_keep);
            } else {
                self.trees[p].reset();
            }
        }
        true
    }

    /// Root statistics of player `p` after `run`: (visits, mean reward) per action slot.
    #[allow(dead_code)] // used by the replay binary
    pub fn root_stats(&self, p: usize) -> [(u32, f32); ACTIONS] {
        self.trees[p].root_stats()
    }

    /// Feature `breakdown`: our mean reward per root action split by source (`reward::PARTS`),
    /// over the iterations of every `run` so far (`None`: action never played).
    #[cfg(feature = "breakdown")]
    pub fn force_root(&mut self, action: Option<usize>) {
        self.force = action;
    }

    #[cfg(feature = "breakdown")]
    pub fn reward_parts(&self) -> [Option<[f64; PARTS.len()]>; ACTIONS] {
        self.breakdown.map(|(sum, n)| (n > 0).then(|| sum.map(|v| v / n as f64)))
    }

    /// One iteration; players with `in_game[p] == false` (dead at the root) get no
    /// tree and no reward.
    fn iterate(&mut self, root: &State, in_game: &[bool; P]) {
        let cfg = self.cfg;
        let (mut s, mut walk) = timed!(0, {
            let walk = Walk {
                node: std::array::from_fn(|p| if in_game[p] { 0 } else { OUT }),
                expanded: [false; P],
                path: [[(0u32, 0u8); MAX_DEPTH]; P],
                len: [0; P],
            };
            (root.clone(), walk)
        });
        let mut tally = Tally::new().with_chase(self.chase);
        // See `SearchConfig::play_on`.
        let play_on = cfg.play_on && root.alive_count() <= 2;
        let mut game_over = false;
        // With `tree_reuse`: rewards so far at the start of each round and its discount.
        // A node of round k is credited what was earned from round k on, undiscounted to
        // round k, so its value still holds once it becomes the root of the next search.
        let mut before = [([0f32; P], 1f32); MAX_DEPTH];
        let mut discount = 1f32;
        for round in 0..cfg.depth {
            if let Some(slot) = before.get_mut(round).filter(|_| cfg.tree_reuse && round > 0) {
                *slot = (tally.rewards(&cfg, in_game), discount);
            }
            discount *= cfg.gamma;
            let was_alive: [bool; P] = std::array::from_fn(|p| s.players[p].alive);
            let gains = timed!(1, s.explode());
            timed!(2, tally.explosions(&cfg, &s, &was_alive, &gains, round));
            let alive = s.alive_count();
            if alive == 0 || (alive == 1 && !play_on) {
                game_over = true; // last one standing wins; ties decided by boxes
                break;
            }
            let acts = self.choose_actions(&s, &mut walk);
            let picked = timed!(6, s.act(acts));
            timed!(7, {
                tally.items(&cfg, &s, &picked);
                tally.end_round(&cfg);
            });
        }
        let rewards = if let Some(eval) = &self.leaf_eval {
            eval.leaf_rewards(&cfg.beam, &s, in_game, cfg.death_value)
        } else {
            if !game_over {
                timed!(8, tally.leaf(&cfg, s));
            }
            tally.rewards(&cfg, in_game)
        };
        #[cfg(feature = "profile")]
        let t_backup = probe::now();
        #[cfg(feature = "breakdown")]
        if in_game[self.me] && walk.len[self.me] > 0 {
            let slot = &mut self.breakdown[walk.path[self.me][0].1 as usize];
            for (sum, part) in slot.0.iter_mut().zip(tally.reward_parts(&cfg, in_game, self.me)) {
                *sum += part as f64;
            }
            slot.1 += 1;
        }
        for p in (0..P).filter(|&p| in_game[p]) {
            let path = &walk.path[p][..walk.len[p]];
            if cfg.tree_reuse {
                for (k, &(n, a)) in path.iter().enumerate() {
                    let (earned, d) = before[k];
                    self.trees[p].add(n, a, (rewards[p] - earned[p]) / d);
                }
            } else {
                self.trees[p].backup(path, rewards[p]);
            }
        }
        #[cfg(feature = "profile")]
        probe::add(9, t_backup);
    }

    /// Everyone's action for this round of an iteration: by UCB for players still in
    /// their tree (recorded on `walk`), by the rollout policy once out of it.
    /// Players dead in the simulation stand still.
    fn choose_actions(&mut self, s: &State, walk: &mut Walk) -> [usize; P] {
        let cfg = self.cfg;
        let mut acts = [0usize; P];
        // Only the rollout policy of a living player needs the danger map (players out of
        // the game have no tree either, so `OUT` alone would compute it every round).
        let danger = (0..P).any(|p| walk.node[p] == OUT && s.players[p].alive).then(|| timed!(3, danger_map(s)));
        for p in 0..P {
            if walk.node[p] == OUT {
                acts[p] = match &danger {
                    Some(d) if s.players[p].alive => {
                        let seeks = match cfg.box_who {
                            1 => p != self.me,
                            2 => p == self.me,
                            _ => true,
                        };
                        let seek = (cfg.rollout_boxes && seeks).then(|| (&self.box_dist[p], cfg.box_odds, cfg.box_share));
                        let policy = Policy { escape: cfg.rollout_escape, bomb_odds: cfg.bomb_odds, seek };
                        timed!(4, rollout_action(s, p, d, &policy, self.rng.next_u64()))
                    }
                    _ => 0,
                };
                continue;
            }
            #[cfg(feature = "profile")]
            let t_select = probe::now();
            let mask = s.legal_mask(p);
            #[cfg(feature = "breakdown")]
            let mask = match self.force {
                Some(f) if p == self.me && walk.len[p] == 0 && mask & (1 << f) != 0 => 1 << f,
                _ => mask,
            };
            // `opp_noise`: an opponent in its tree sometimes plays a random legal move, so our
            // plan does not bet on a prediction that real opponents follow ~half the time.
            let noisy = p != self.me && cfg.opp_noise > 0.0 && unit(self.rng.next_u64()) < cfg.opp_noise;
            let a = if noisy { self.rng.pick(mask) } else { timed!(14, self.trees[p].select(walk.node[p], mask, cfg.ucb_c, &self.ln, &mut self.rng)) };
            acts[p] = a;
            walk.path[p][walk.len[p]] = (walk.node[p], a as u8);
            walk.len[p] += 1;
            walk.node[p] = self.trees[p].descend(walk.node[p], a, &mut walk.expanded[p]);
            #[cfg(feature = "profile")]
            probe::add(5, t_select);
        }
        acts
    }
}

/// A random u64 as a uniform float in [0, 1).
fn unit(r: u64) -> f32 {
    (r >> 40) as f32 / (1u64 << 24) as f32
}

#[cfg(test)]
#[path = "search_tests.rs"]
mod tests;
