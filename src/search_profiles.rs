//! The bot's search configs: one per game phase. `Default` is what the submitted bot
//! plays; the arena and replay tools override fields from `key=value` lists.

use crate::beam_config::BeamConfig;
use crate::game::State;
use crate::search_config::{num, SearchConfig};

/// The config used depends on how many players are alive at the root: duels reward
/// other trade-offs than crowded boards (Legend: risk wins duels, loses 4p games).
#[derive(Clone, Copy, Debug)]
pub struct Profiles {
    /// 3 players alive (from the start of a 3p game, or after one death in a 4p one).
    pub trio: SearchConfig,
    /// 4 players alive.
    pub quad: SearchConfig,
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
        // Off (versions/v10/experiments/endgame-press): fearless + press 1 ranked 340 / 822 on Legend (v10: 307-310).
        // v11 (versions/v10/experiments/beam-all): every profile plays the beam planner (arXiv 2203.09608,
        // plans/261202-1042-beam-search-prototype) instead of Smitsimax; the Smitsimax fields below stay for
        // `beam=false`. Arena: crowd beam vs Smitsimax +0.45..+0.71 avg rank (6 runs, logs/arena-beam.txt, Legend
        // 41874877); duel beam on top +0.74..+0.76 in 2p (85% wins), 3p/4p even (logs/arena-beam-duel.txt).
        // Legend 41877039: rank 40 / 825 (v10: 307).
        let base = SearchConfig { rollout_escape: true, beam: BeamConfig { enabled: true, ..BeamConfig::default() }, ..SearchConfig::default() };
        // GA (logs/ga-crowd, 3p+4p): +0.207 on 5 fresh seeds; with death=5 kept it was -0.06,
        // so the gain is the lower death penalty. Self-play favours risk: check Legend deaths.
        let crowd = SearchConfig {
            // Experiment (versions/v5/experiments/fast-depth15): 15 with the faster search (4p
            // iterations x2 on CodinGame). Depth 15 alone won the arena 6/6 runs, ranked 332 on
            // Legend (v5 itself: 308 / 346, versions/v5/experiments/depth-sweep).
            depth: 15,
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
            // Experiment (versions/v6/experiments/crowd-contest): the duel profile's contest in
            // crowds too. Gauntlet vs v6: 3p -0.13, 4p -0.33; Legend 297/816 (v6: 338), 4p wins
            // 31% -> 52%.
            contest: 0.75,
            // Off on Legend: opp_noise 0.3 (rank 360 vs v5's 294), item_curve with caps 4/5 and
            // item_scarcity (41847719, 347 at 60%), seal_veto (41848501, 336 vs 308).
            ..base
        };
        // GA (logs/ga): death 3.291 won duels 43% -> 68% on Legend. The logs/ga-duel best
        // (depth 13, gamma 0.99, item 0.389, death 2.662, ...) ranked ~460 on Legend (41828857).
        // v10 (versions/v9/experiments/duel-ga): GA on 2p vs v9, v4, v2 (logs/ga-duel-v9, dTop): +0.216 on 5
        // fresh seeds vs v9 (all ahead). Legend 307/819 (v9: 306); 2p 61% wins, inside the 47-65% spread of the
        // old duel profile. Mutual stays 3.291 (mutual = death was weaker in the arena).
        let duel = SearchConfig {
            depth: 14,
            gamma: 0.976,
            ucb_c: 0.589,
            bomb_item: 0.749,
            range_item: 0.749,
            death_value: 1.746,
            win_value: 0.907,
            potential_weight: 0.671,
            bomb_odds: 10,
            box_slope: 0.229,
            box_lead: -0.257,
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
            // (+0.062 on 5 fresh ones); crowd within noise then, on since v7. 0.866 since v10.
            contest: 0.866,
            ..base
        };
        // Arena 3p/4p, 3 seeds each: +0.18/+0.02/+0.06 and +0.04/+0.13/+0.18 avg rank, fewer deaths.
        // trio and quad start as the same crowd config (one GA tuned it on 3p and 4p) and are
        // tuned apart from v7 on.
        // v8 (versions/v7/experiments/trio-ga): GA on 3p vs v7..v2 (logs/ga-trio, candidate #3,
        // +0.097 over 30 batches). Legend 296/816 (v7: 297); 3p wins 27% -> 50%, avg rank
        // 1.07 -> 0.71. Death stays cheap (1.1): trio.death=6 halved deaths but not losses.
        let trio = SearchConfig {
            depth: 18,
            gamma: 0.976,
            ucb_c: 0.489,
            bomb_item: 0.742,
            range_item: 0.742,
            death_value: 1.112,
            win_value: 2.808,
            potential_weight: 1.319,
            bomb_odds: 7,
            box_slope: 0.02,
            box_lead: -0.254,
            contest: 0.789,
            // v9 (versions/v8/experiments/free-corner): the quadrant no living player spawned in,
            // priced through the boxes on the way (`free_quadrant.rs`). 3p vs v8: arena +0.08,
            // gauntlet -0.10 +- 0.19, Legend avg rank 0.71 -> 0.60 (all small, same side).
            free_weight: 0.5,
            door_cost: 6,
            ..crowd
        };
        Profiles { trio, quad: crowd, duel, duel_no_boxes: true }
    }
}

impl Profiles {
    /// The profile for a search from `root`.
    pub fn for_root(&self, root: &State) -> SearchConfig {
        let no_boxes = self.duel_no_boxes && !root.boxes.iter().any(|&b| b);
        match root.alive_count() {
            _ if no_boxes => self.duel,
            0..=2 => self.duel,
            3 => self.trio,
            _ => self.quad,
        }
    }

    /// Default profiles with overrides like `death=15,duel.depth=12,trio.ucb=0.5`:
    /// a bare key sets every profile, `duel.`, `trio.` or `quad.` only that one, and
    /// `crowd.` both trio and quad.
    #[allow(dead_code)] // used by the arena and replay binaries
    pub fn parse(spec: &str) -> Result<Profiles, String> {
        let mut pr = Profiles::default();
        for pair in spec.split(',').map(str::trim).filter(|p| !p.is_empty()) {
            let (key, value) = pair.split_once('=').ok_or(format!("expected key=value, got `{pair}`"))?;
            if key == "duel_no_boxes" {
                pr.duel_no_boxes = num(key, value)?;
            } else if let Some(k) = key.strip_prefix("duel.") {
                pr.duel.set(k, value)?;
            } else if let Some(k) = key.strip_prefix("trio.") {
                pr.trio.set(k, value)?;
            } else if let Some(k) = key.strip_prefix("quad.") {
                pr.quad.set(k, value)?;
            } else if let Some(k) = key.strip_prefix("crowd.") {
                pr.trio.set(k, value)?;
                pr.quad.set(k, value)?;
            } else {
                pr.duel.set(key, value)?;
                pr.trio.set(key, value)?;
                pr.quad.set(key, value)?;
            }
        }
        pr.duel.check()?;
        pr.trio.check()?;
        pr.quad.check()?;
        Ok(pr)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefixes_pick_the_profile() {
        let pr = Profiles::parse("depth=12,duel.death=2.5,crowd.ucb=0.5,quad.death=7").unwrap();
        assert_eq!((pr.duel.depth, pr.trio.depth, pr.quad.depth), (12, 12, 12), "bare key sets all");
        assert_eq!((pr.duel.death_value, pr.trio.death_value, pr.quad.death_value), (2.5, 1.112, 7.0));
        assert_eq!((pr.duel.ucb_c, pr.trio.ucb_c, pr.quad.ucb_c), (0.589, 0.5, 0.5), "crowd sets trio and quad");
        let mut s = State::empty();
        s.boxes[0] = true;
        for pl in s.players.iter_mut().skip(2) {
            pl.alive = false;
        }
        assert_eq!(pr.for_root(&s).death_value, 2.5, "2 alive: duel");
        s.players[2].alive = true;
        assert_eq!(pr.for_root(&s).death_value, 1.112, "3 alive: trio");
        s.players[3].alive = true;
        assert_eq!(pr.for_root(&s).death_value, 7.0, "4 alive: quad");
        s.boxes[0] = false;
        assert_eq!(pr.for_root(&s).death_value, 2.5, "no box left: duel");
        s.players[3].alive = false;
        let pr = Profiles::parse("duel.death=2.5,duel_no_boxes=false").unwrap();
        assert_eq!(pr.for_root(&s).death_value, 1.112, "no box left, flag off: trio");
        assert!(Profiles::parse("duel.nope=1").is_err());
        assert!(Profiles::parse("depth=99").is_err(), "depth over MAX_DEPTH");
    }
}
