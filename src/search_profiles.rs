//! The bot's search configs: one per game phase. `Default` is what the submitted bot
//! plays; the arena and replay tools override fields from `key=value` lists.

use crate::game::State;
use crate::search_config::{num, SearchConfig};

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
        // Experiment (versions/v2/experiments/rollout-escape): rollout players in danger step
        // toward safety. Arena 2p vs v2 +0.23..+0.25 on 3 seeds. Seal veto/trade (seal-veto,
        // seal-trade) stay off: they cost most of that 2p gain in self-play.
        let base = SearchConfig { rollout_escape: true, ..SearchConfig::default() };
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
            // Experiment (versions/v3/experiments/box-value): a box is worth 1.25 with 3
            // players alive, 1.5 with 4. Arena vs v3: 4p +0.32..+0.43, 3p -0.04..+0.21, more
            // deaths. (crowd-seal-veto lost the arena everywhere: off.)
            box_slope: 0.25,
            // Experiment (versions/v3/experiments/item-void): items of a player that dies in
            // the simulation are void. Arena vs 41838816: 3p +0.01..+0.17, 4p +0.08..+0.21,
            // fewer deaths; 2p mixed, so the duel profile keeps it off.
            item_void: true,
            // (opp_noise 0.3 ranked 360 vs v5's 294 on Legend, worse in 3p/4p: off.)
            // Experiment (versions/v5/experiments/item-balance): diminishing item values
            // (x1/capacity for bombs, x3/range for range), worth a quarter past 4 bombs / range 5,
            // and cut once fewer than 20 boxes are left. Legend 4p: our capacity behind the best
            // opponent's at turn 40 (54% of games) goes with avg rank 1.03-1.54 vs 0.74 when even.
            item_curve: true,
            bomb_cap: 4,
            range_cap: 5,
            item_scarcity: 1.0,
            // Experiment (versions/v5/experiments/crowd-seal-veto): self-sealing caused 17 of v5's 23
            // Legend deaths, often while leading (930737699, 930777217: a bomb for 2-3 boxes covered
            // the last safe cell, death 2.0 was cheaper). Lost the arena in v3; tried on Legend.
            seal_veto: true,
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
            // Experiment (versions/v4/experiments/contest): leaf bombing spots the opponent
            // reaches first are worth 0.75. Arena 2p vs v4: 7 ahead, 1 even over 8 seeds
            // (+0.062 on 5 fresh ones); crowd within noise, so off there.
            contest: 0.75,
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
        assert!(Profiles::parse("depth=99").is_err(), "depth over MAX_DEPTH");
    }
}
