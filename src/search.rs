//! Smitsimax: decoupled MCTS for simultaneous moves.
//!
//! Each player has its own tree over its own actions. Every iteration both
//! players pick an action by UCB1 in their own tree (random rollout once out of
//! tree), the joint actions are simulated, and each player backs up its own
//! reward: its score minus the mean score of the others (zero-sum for 2 players).
//! Each opponent's most visited root action is our prediction of its move.

use crate::escape::sealed_mask;
use crate::game::{State, ACTIONS, P};
use crate::reward::Tally;
use crate::rng::Rng;
use crate::rollout::{danger_map, escape_distance, rollout_action};
use crate::search_config::{SearchConfig, MAX_DEPTH};
use crate::search_profiles::Profiles;
use crate::search_tree::{Tree, OUT};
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
        Search { trees, rng: Rng::new(seed), profiles, cfg: profiles.crowd }
    }

    /// Searches from `root`. Every living player gets a tree, so the result holds our
    /// best move and the predicted move of every opponent alike.
    pub fn run(&mut self, root: &State, budget: Budget) -> SearchResult {
        self.cfg = self.profiles.for_root(root);
        let in_game: [bool; P] = std::array::from_fn(|p| root.players[p].alive);
        // Computed first so that its cost comes out of the budget.
        let sealed: [u16; P] = std::array::from_fn(|p| if self.cfg.seal_veto && in_game[p] { sealed_mask(root, p, self.cfg.seal_trade) } else { 0 });
        for tree in &mut self.trees {
            tree.reset();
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
            self.iterate(root, &in_game);
            iterations += 1;
        }
        let actions = std::array::from_fn(|p| self.trees[p].choose_root_action(sealed[p], self.cfg.pick_share));
        SearchResult { actions, iterations }
    }

    /// Root statistics of player `p` after `run`: (visits, mean reward) per action slot.
    #[allow(dead_code)] // used by the replay binary
    pub fn root_stats(&self, p: usize) -> [(u32, f32); ACTIONS] {
        self.trees[p].root_stats()
    }

    /// One iteration; players with `in_game[p] == false` (dead at the root) get no
    /// tree and no reward.
    fn iterate(&mut self, root: &State, in_game: &[bool; P]) {
        let cfg = self.cfg;
        let mut s = root.clone();
        let mut walk = Walk {
            node: std::array::from_fn(|p| if in_game[p] { 0 } else { OUT }),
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
            let acts = self.choose_actions(&s, &mut walk);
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
    /// their tree (recorded on `walk`), by the rollout policy once out of it.
    /// Players dead in the simulation stand still.
    fn choose_actions(&mut self, s: &State, walk: &mut Walk) -> [usize; P] {
        let cfg = self.cfg;
        let mut acts = [0usize; P];
        // Only the rollout policy of a living player needs the danger map (players out of
        // the game have no tree either, so `OUT` alone would compute it every round).
        let danger = (0..P).any(|p| walk.node[p] == OUT && s.players[p].alive).then(|| danger_map(s));
        let escape = danger.as_ref().filter(|_| cfg.rollout_escape).map(|d| escape_distance(s, d));
        for p in 0..P {
            if walk.node[p] == OUT {
                acts[p] = match &danger {
                    Some(d) if s.players[p].alive => rollout_action(s, p, d, escape.as_ref(), cfg.bomb_odds, self.rng.next_u64()),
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
        acts
    }
}
