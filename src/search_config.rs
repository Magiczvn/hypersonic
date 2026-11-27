//! Tunable search parameters, one set per game phase (`Profiles`). `Default` is what
//! the submitted bot plays; the local arena overrides fields from `key=value` lists.

use crate::game::State;

/// Upper bound for `depth` (sizes the per-iteration path buffers).
pub const MAX_DEPTH: usize = 32;

#[derive(Clone, Copy, Debug)]
pub struct SearchConfig {
    /// Turns simulated per iteration.
    pub depth: usize,
    /// Per-turn discount: earlier gains are worth more.
    pub gamma: f32,
    /// UCB1 exploration constant.
    pub ucb_c: f32,
    /// Value of one picked bomb item, in boxes, while capacity (free bombs + own
    /// bombs on the map) is below `bomb_cap`.
    pub bomb_item: f32,
    /// Capacity from which a bomb item is worth `bomb_item * bomb_extra` (0 = no cap).
    /// Legend: win rate grows with capacity up to ~4, then stays flat.
    pub bomb_cap: u8,
    pub bomb_extra: f32,
    /// The same for range items (`range_cap` compares with the range before pickup).
    /// Legend: range 3 at round 50 wins 16%, 5 and more ~35% whatever the range.
    pub range_item: f32,
    pub range_cap: u8,
    pub range_extra: f32,
    /// Extra penalty, in boxes, for dying in the same round as a player with more boxes.
    pub mutual_value: f32,
    /// Penalty for being eliminated, in boxes.
    pub death_value: f32,
    /// false: a player's reward ignores the death penalty of opponents eliminated in
    /// the same round, so dying to take someone along is never worth it (crowded
    /// boards: a third player wins, game 929472188). true: lives can be traded.
    pub trade: bool,
    /// Bonus for the last player standing when the simulated game ends with
    /// eliminations, in boxes. Elimination order decides the real ranking whatever
    /// the boxes, and without it dying ends the simulation and freezes the
    /// opponent's score, which can make suicide look good when behind on boxes.
    pub win_value: f32,
    /// true, with at most 2 players alive at the root: the simulation goes on after
    /// the last elimination while anyone is alive, so the survivor keeps scoring.
    /// Without it the survivor's score is frozen, which made suicide look good when
    /// behind on boxes (game 928445002). Arena: 2 players 85-59 outright wins over
    /// 160 games, deaths 0.28 vs 0.50 per seat; with 4 players at the root it was
    /// slightly worse on average rank, hence the 2-player gate.
    pub play_on: bool,
    /// Penalty (in boxes) for dropping a bomb whose blast reaches no box that is
    /// not already targeted by a bomb on the map. 0 = off.
    pub waste_value: f32,
    /// Apply `waste_value` only when the bomb is the player's last free one.
    pub waste_last_only: bool,
    /// Leaf bonus per cell covered by the player's bomb chains if they went off
    /// now (`heuristic::chain_coverage`), in boxes. 0 = off.
    pub chain_value: f32,
    /// Weight of the leaf "bombing potential" heuristic.
    pub potential_weight: f32,
    /// Rollouts place a bomb 1 time in `bomb_odds` (when legal).
    pub bomb_odds: u64,
    /// Rollout bomb odds when the blast reaches a box no bomb targets yet (0 = use `bomb_odds`).
    pub fresh_odds: u64,
    /// Keep each player's subtree under its real move for the next turn's search.
    pub reuse_tree: bool,
    /// Share of the reused visit counts kept (see `search_tree::keep_subtree`).
    pub reuse_keep: f32,
    /// true: every player gets a UCB tree (Smitsimax, predicts opponents).
    /// false: only we get a tree, opponents play the rollout policy.
    pub opponent_trees: bool,
    /// k > 0: only we and the k nearest opponents are simulated; the other
    /// opponents stand still (their bombs already on the map still go off) and are
    /// left out of the reward. 0 = simulate everyone.
    pub nearest: usize,
    /// r > 0: only opponents within Manhattan distance r of us are simulated
    /// (overrides `nearest`); the rest are handled as `nearest` leaves them. 0 = off.
    pub radius: i32,
    /// Opponents left out by `nearest` or `radius` play the rollout policy instead of standing still.
    pub far_rollout: bool,
    /// r > 0: our root move avoids actions after which an opponent within distance r
    /// bombing in place would seal us in (`trap_check.rs`), when another action is safe. 0 = off.
    pub trap_near: i32,
    /// First-turn opening plan (`opening.rs`): depth of its solo search, 0 = off.
    pub plan_depth: usize,
    /// Follow the plan only while every opponent is farther than this (Manhattan).
    pub plan_far: i32,
    /// Play the planned move if its mean reward is at most this below the search's choice.
    pub plan_margin: f32,
}

impl Default for SearchConfig {
    fn default() -> SearchConfig {
        SearchConfig {
            depth: 15, // GA (logs/ga), was 16
            gamma: 0.975, // GA, was 0.95
            ucb_c: 0.618, // GA, was 0.8
            bomb_item: 1.344, // GA, was 1.5 (one value for both items)
            bomb_cap: 0,
            bomb_extra: 0.25,
            range_item: 1.344,
            range_cap: 0,
            range_extra: 0.25,
            mutual_value: 0.0,
            death_value: 5.0, // Legend deaths with the GA's 3.291 (logs/battles): 4p 4% -> 18%
            trade: false,
            win_value: 0.0,
            play_on: true,
            waste_value: 0.0,
            waste_last_only: false,
            chain_value: 0.0,
            potential_weight: 0.768, // GA, was 0.5
            bomb_odds: 12, // GA, was 8
            fresh_odds: 0,
            reuse_tree: false,
            reuse_keep: 0.2,
            opponent_trees: true,
            nearest: 0,
            radius: 0,
            far_rollout: false,
            trap_near: 0,
            plan_depth: 0,
            plan_far: 6,
            plan_margin: 0.1,
        }
    }
}

#[allow(dead_code)] // used by the arena binary
fn num<T: std::str::FromStr>(key: &str, value: &str) -> Result<T, String> {
    value.parse().map_err(|_| format!("bad value for {key}: `{value}`"))
}

#[allow(dead_code)] // used by the arena and replay binaries
impl SearchConfig {
    /// Sets one field by its spec name (`depth`, `death`, `opp_trees`, ...).
    fn set(&mut self, key: &str, value: &str) -> Result<(), String> {
        let c = self;
        match key {
            "depth" => c.depth = num(key, value)?,
            "gamma" => c.gamma = num(key, value)?,
            "ucb" => c.ucb_c = num(key, value)?,
            "item" => {
                c.bomb_item = num(key, value)?;
                c.range_item = c.bomb_item;
            }
            "bomb_item" => c.bomb_item = num(key, value)?,
            "bomb_cap" => c.bomb_cap = num(key, value)?,
            "bomb_extra" => c.bomb_extra = num(key, value)?,
            "range_item" => c.range_item = num(key, value)?,
            "range_cap" => c.range_cap = num(key, value)?,
            "range_extra" => c.range_extra = num(key, value)?,
            "mutual" => c.mutual_value = num(key, value)?,
            "death" => c.death_value = num(key, value)?,
            "trade" => c.trade = num(key, value)?,
            "play_on" => c.play_on = num(key, value)?,
            "win" => c.win_value = num(key, value)?,
            "waste_last" => c.waste_last_only = num(key, value)?,
            "waste" => c.waste_value = num(key, value)?,
            "chain" => c.chain_value = num(key, value)?,
            "potential" => c.potential_weight = num(key, value)?,
            "bomb_odds" => c.bomb_odds = num(key, value)?,
            "fresh_odds" => c.fresh_odds = num(key, value)?,
            "reuse" => c.reuse_tree = num(key, value)?,
            "reuse_keep" => c.reuse_keep = num(key, value)?,
            "opp_trees" => c.opponent_trees = num(key, value)?,
            "nearest" => c.nearest = num(key, value)?,
            "radius" => c.radius = num(key, value)?,
            "far_rollout" => c.far_rollout = num(key, value)?,
            "trap_near" => c.trap_near = num(key, value)?,
            "plan_depth" => c.plan_depth = num(key, value)?,
            "plan_far" => c.plan_far = num(key, value)?,
            "plan_margin" => c.plan_margin = num(key, value)?,
                _ => return Err(format!("unknown key `{key}`")),
        }
        Ok(())
    }

    fn check(&self) -> Result<(), String> {
        if self.depth == 0 || self.depth > MAX_DEPTH || self.plan_depth > MAX_DEPTH {
            return Err(format!("depth and plan_depth must be <= {MAX_DEPTH}"));
        }
        if self.bomb_odds == 0 {
            return Err("bomb_odds must be >= 1".into());
        }
        Ok(())
    }
}

/// The config used depends on how many players are alive at the root: duels reward
/// other trade-offs than crowded boards (Legend: risk wins duels, loses 4p games).
#[derive(Clone, Copy, Debug)]
pub struct Profiles {
    /// 3 or more players alive.
    pub crowd: SearchConfig,
    /// 2 or fewer players alive (from the start of a 2p game, or late in a 3-4p one).
    pub duel: SearchConfig,
    /// Also play `duel` once no box is left: boxes can no longer change, only
    /// eliminations can (the game ends 20 turns later).
    pub duel_no_boxes: bool,
}

impl Default for Profiles {
    fn default() -> Profiles {
        let base = SearchConfig::default();
        // GA (logs/ga-crowd, 3p+4p): +0.207 on 5 fresh seeds; with death=5 kept it was -0.06,
        // so the gain is the lower death penalty. Self-play favours risk: check Legend deaths.
        let crowd = SearchConfig {
            depth: 13,
            gamma: 0.994,
            ucb_c: 0.791,
            bomb_item: 1.165,
            range_item: 1.165,
            death_value: 2.0,
            win_value: 0.753,
            potential_weight: 1.003,
            bomb_odds: 7,
            ..base
        };
        // GA (logs/ga): death 3.291 won duels 43% -> 68% on Legend. The logs/ga-duel best
        // (depth 13, gamma 0.99, item 0.389, death 2.662, ...) ranked ~460 on Legend (41828857).
        let duel = SearchConfig {
            bomb_item: 1.5,
            range_item: 1.5,
            death_value: 3.291,
            // Trading lives in a duel is fine, but the one with fewer total boxes
            // loses the tie: as bad as dying alone.
            trade: true,
            mutual_value: 3.291,
            // Items past 4 bombs / range 5 are worth a quarter: arena 2p +0.19/+0.30 (seeds 7/11),
            // +0.062 over 5 fresh seeds; 4p unchanged (logs/validate-duel-item-caps.txt).
            bomb_cap: 4,
            range_cap: 5,
            ..base
        };
        // Arena 3p/4p, 3 seeds each: +0.18/+0.02/+0.06 and +0.04/+0.13/+0.18 avg rank, fewer deaths.
        Profiles { crowd, duel, duel_no_boxes: true }
    }
}

impl Profiles {
    /// The profile for a search from `root`.
    pub fn for_root(&self, root: &State) -> SearchConfig {
        let no_boxes = self.duel_no_boxes && !root.boxes.iter().any(|&b| b);
        if root.alive_count() <= 2 || no_boxes {
            self.duel
        } else {
            self.crowd
        }
    }

    /// Default profiles with overrides like `death=15,duel.depth=12,crowd.ucb=0.5`:
    /// a bare key sets both profiles, a `duel.` or `crowd.` prefix only that one.
    #[allow(dead_code)] // used by the arena and replay binaries
    pub fn parse(spec: &str) -> Result<Profiles, String> {
        let mut pr = Profiles::default();
        for pair in spec.split(',').map(str::trim).filter(|p| !p.is_empty()) {
            let (key, value) = pair.split_once('=').ok_or(format!("expected key=value, got `{pair}`"))?;
            if key == "duel_no_boxes" {
                pr.duel_no_boxes = num(key, value)?;
            } else if let Some(k) = key.strip_prefix("duel.") {
                pr.duel.set(k, value)?;
            } else if let Some(k) = key.strip_prefix("crowd.") {
                pr.crowd.set(k, value)?;
            } else {
                pr.duel.set(key, value)?;
                pr.crowd.set(key, value)?;
            }
        }
        pr.duel.check()?;
        pr.crowd.check()?;
        Ok(pr)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefixes_pick_the_profile() {
        let pr = Profiles::parse("depth=12,duel.death=2.5,crowd.ucb=0.5").unwrap();
        assert_eq!((pr.duel.depth, pr.crowd.depth), (12, 12), "bare key sets both");
        assert_eq!((pr.duel.death_value, pr.crowd.death_value), (2.5, 2.0));
        assert_eq!((pr.duel.ucb_c, pr.crowd.ucb_c), (0.618, 0.5));
        let mut s = State::empty();
        s.boxes[0] = true;
        for pl in s.players.iter_mut().skip(2) {
            pl.alive = false;
        }
        assert_eq!(pr.for_root(&s).death_value, 2.5, "2 alive: duel");
        s.players[2].alive = true;
        assert_eq!(pr.for_root(&s).death_value, 2.0, "3 alive: crowd");
        s.boxes[0] = false;
        assert_eq!(pr.for_root(&s).death_value, 2.5, "no box left: duel");
        let pr = Profiles::parse("duel.death=2.5,duel_no_boxes=false").unwrap();
        assert_eq!(pr.for_root(&s).death_value, 2.0, "no box left, flag off: crowd");
        assert!(Profiles::parse("duel.nope=1").is_err());
    }
}
