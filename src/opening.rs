//! Opening plan: on the first turn (1000 ms) a deep search for us alone, with the
//! opponents standing still (they start in other corners), finds a route of box
//! bombing and item pickups longer than the normal search horizon. Later turns play
//! the planned move while it stays close to the normal search's best and nobody is near.

use crate::game::{manhattan, State, ACTIONS, P};
use crate::search::{Budget, Search};
use crate::search_config::SearchConfig;
use crate::search_profiles::Profiles;
use std::time::Instant;

/// Turns planned. A single search's most visited line thins out after ~4 turns, so
/// the plan is built one turn at a time, each with a share of the budget.
const PLAN_TURNS: usize = 15;

/// Part of a first turn of `first_turn_ms` spent on the plan (650 of the bot's 900 ms).
pub fn plan_ms(first_turn_ms: u64) -> u64 {
    first_turn_ms * 650 / 900
}

pub struct Opening {
    /// (our cell before the move, planned action) per turn from the first one.
    steps: Vec<(u8, usize)>,
    active: bool,
}

impl Opening {
    pub fn none() -> Opening {
        Opening { steps: Vec::new(), active: false }
    }

    /// Deep solo searches from the first state (`cfg.plan_depth` turns per iteration),
    /// one per planned turn, sharing `budget`.
    pub fn plan(root: &State, me: usize, cfg: &SearchConfig, budget: Budget, seed: u64) -> Opening {
        // radius 1: only opponents next to us are simulated, the rest stand still.
        let solo = SearchConfig { depth: cfg.plan_depth, radius: 1, ..*cfg };
        let mut search = Search::new(seed, Profiles::uniform(solo));
        let start = Instant::now();
        let mut s = root.clone();
        let mut steps = Vec::new();
        for k in 0..PLAN_TURNS {
            if !s.players[me].alive {
                break;
            }
            let step = match budget {
                Budget::Until(end) => {
                    let total = end.saturating_duration_since(start);
                    Budget::Until(start + total * (k as u32 + 1) / PLAN_TURNS as u32)
                }
                Budget::Iterations(n) => Budget::Iterations(n / PLAN_TURNS as u32),
            };
            let a = search.run(&s, me, step).actions[me];
            steps.push((s.players[me].pos, a));
            let mut acts = [0usize; P];
            acts[me] = a;
            s.step(acts);
        }
        Opening { active: !steps.is_empty(), steps }
    }

    pub fn len(&self) -> usize {
        if self.active { self.steps.len() } else { 0 }
    }

    /// The planned action for `turn` if the plan still holds: we are where it expects,
    /// no opponent is within `cfg.plan_far`, the action is legal, and its mean reward
    /// (`stats` from the normal search) is within `cfg.plan_margin` of `chosen`'s.
    /// Once the plan is left it stays off.
    pub fn follow(&mut self, turn: usize, s: &State, me: usize, chosen: usize, stats: &[(u32, f32); ACTIONS], cfg: &SearchConfig) -> Option<usize> {
        let a = self.check(turn, s, me, chosen, stats, cfg);
        if a.is_none() {
            self.active = false;
        }
        a
    }

    fn check(&self, turn: usize, s: &State, me: usize, chosen: usize, stats: &[(u32, f32); ACTIONS], cfg: &SearchConfig) -> Option<usize> {
        let &(pos, a) = self.steps.get(turn).filter(|_| self.active)?;
        let near = (0..P).any(|p| p != me && s.players[p].alive && manhattan(s.players[p].pos, s.players[me].pos) <= cfg.plan_far);
        let legal = s.legal_mask(me) & (1 << a) != 0;
        let close = stats[a].0 > 0 && stats[a].1 >= stats[chosen].1 - cfg.plan_margin;
        (pos == s.players[me].pos && !near && legal && close).then_some(a)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::idx;

    #[test]
    fn plan_starts_at_our_cell_and_is_left_once_an_opponent_is_near() {
        let mut s = State::empty();
        s.players[0].pos = idx(0, 0);
        s.players[1].pos = idx(12, 10);
        for x in [2, 4, 6] {
            s.boxes[idx(x, 0) as usize] = true;
        }
        let cfg = SearchConfig { plan_depth: 20, ..Default::default() };
        let mut plan = Opening::plan(&s, 0, &cfg, Budget::Iterations(60_000), 7);
        assert!(plan.len() >= 5, "plan of {} turns", plan.len());
        assert_eq!(plan.steps[0].0, s.players[0].pos);
        let a = plan.steps[0].1;
        let mut stats = [(0u32, 0.0f32); ACTIONS];
        stats[a] = (10, 1.0);
        assert_eq!(plan.follow(0, &s, 0, a, &stats, &cfg), Some(a));
        s.players[1].pos = idx(1, 0); // opponent next to us: the plan is dropped for good
        assert_eq!(plan.follow(1, &s, 0, a, &stats, &cfg), None);
        assert_eq!(plan.len(), 0);
    }
}
