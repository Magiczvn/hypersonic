//! Score bookkeeping of one search iteration: what every simulated player earned
//! (boxes, items, eliminations, leaf heuristics) and the reward backed up from it.

use crate::free_quadrant;
use crate::game::{State, ITEM_BOMB, P};
use crate::heuristic::{potentials, BoxRays};
use crate::search_config::SearchConfig;

const REWARD_SCALE: f32 = 0.2;
/// `died_at` of a player that was not eliminated.
const ALIVE: u8 = u8::MAX;

/// Sources of the score, for the debug breakdown (feature `breakdown`, `replay`).
pub const BOXES: usize = 0;
pub const DEATH: usize = 1;
pub const WIN: usize = 2;
pub const ITEMS: usize = 3;
pub const LEAF_BOXES: usize = 4;
pub const POTENTIAL: usize = 5;
pub const FREE: usize = 6;
#[allow(dead_code)]
pub const TRADED: usize = 7;
#[allow(dead_code)]
pub const PARTS: [&str; 8] = ["boxes", "death", "win", "items", "leaf_box", "potential", "free", "traded"];

pub struct Tally {
    /// Per-player score in boxes: boxes + items - death penalty, discounted by turn.
    score: [f32; P],
    /// `score` split by source (`BOXES`..`FREE`).
    #[cfg(feature = "breakdown")]
    parts: [[f32; P]; 7],
    /// Round of elimination (`ALIVE` if none) and its discounted penalty, for `cfg.trade`.
    died_at: [u8; P],
    penalty: [f32; P],
    /// Discounted value of the items each player picked in this iteration (`cfg.item_void`).
    picked: [f32; P],
    discount: f32,
}

impl Tally {
    pub fn new() -> Tally {
        Tally {
            score: [0.0; P],
            #[cfg(feature = "breakdown")]
            parts: [[0.0; P]; 7],
            died_at: [ALIVE; P],
            penalty: [0.0; P],
            picked: [0.0; P],
            discount: 1.0,
        }
    }

    /// Adds `v` to the score of `p`, from source `_part`.
    #[inline(always)]
    fn credit(&mut self, _part: usize, p: usize, v: f32) {
        self.score[p] += v;
        #[cfg(feature = "breakdown")]
        {
            self.parts[_part][p] += v;
        }
    }

    /// Credits what `State::explode` just did in `round`: boxes (`gains`), eliminations
    /// (players of `was_alive` no longer alive in `s`) and the last-one-standing bonus.
    pub fn explosions(&mut self, cfg: &SearchConfig, s: &State, was_alive: &[bool; P], gains: &[i32; P], round: usize) {
        let discount = self.discount;
        let died = |p: &usize| was_alive[*p] && !s.players[*p].alive;
        let alive = was_alive.iter().filter(|&&a| a).count();
        // Box counts before this explosion: `explode` has already added `gains`.
        let before: [i32; P] = std::array::from_fn(|p| s.scored[p] - gains[p]);
        for p in 0..P {
            if gains[p] != 0 {
                let per_box = box_value(cfg, alive, behind_leader(&before, was_alive, p));
                self.credit(BOXES, p, discount * per_box * gains[p] as f32);
            }
            if died(&p) {
                self.credit(DEATH, p, -(discount * cfg.death_value));
                self.died_at[p] = round as u8;
                self.penalty[p] = discount * cfg.death_value;
                if cfg.item_void {
                    // A dead player gets no use of its items: without this, items on the
                    // way to a dead end paid for the death (game 929854019, turn 46).
                    // Booked as an item loss (with `ITEMS`): the death itself is `DEATH`.
                    self.credit(ITEMS, p, -self.picked[p]);
                    self.picked[p] = 0.0;
                }
            }
        }
        if cfg.mutual_value > 0.0 && (0..P).filter(died).count() > 1 {
            // Players eliminated in the same round are ranked by boxes: without this
            // their death penalties cancel out and trading lives looks free when behind.
            let best = (0..P).filter(died).map(|p| s.scored[p]).max().unwrap_or(0);
            for p in (0..P).filter(died).filter(|&p| s.scored[p] < best) {
                self.credit(DEATH, p, -(discount * cfg.mutual_value));
            }
        }
        if s.alive_count() <= 1 && was_alive.iter().filter(|&&a| a).count() > 1 {
            // The last elimination: the one left standing wins the real game.
            for p in (0..P).filter(|&p| s.players[p].alive) {
                self.credit(WIN, p, discount * cfg.win_value);
            }
        }
    }

    /// Credits the items `State::act` just handed out (`picked`: item kind per player, 0 = none).
    pub fn items(&mut self, cfg: &SearchConfig, s: &State, picked: &[u8; P]) {
        for p in (0..P).filter(|&p| picked[p] != 0) {
            let worth = self.discount * item_worth(cfg, s, p, picked[p]);
            self.credit(ITEMS, p, worth);
            self.picked[p] += worth;
        }
    }

    pub fn end_round(&mut self, cfg: &SearchConfig) {
        self.discount *= cfg.gamma;
    }

    /// Leaf of a game still going on after the last simulated round: the bombs left
    /// on the map and each player's position are worth something too.
    pub fn leaf(&mut self, cfg: &SearchConfig, mut s: State) {
        // Let bombs still ticking go off so their boxes are credited. Players stand
        // still here, so being hit costs no death penalty (they could still dodge in
        // reality); it only costs the potential below. The potential counts boxes too.
        // Box values are taken at the leaf, before these last explosions.
        let alive: [bool; P] = std::array::from_fn(|p| s.players[p].alive);
        let count = s.alive_count();
        let per_box: [f32; P] = std::array::from_fn(|p| box_value(cfg, count, behind_leader(&s.scored, &alive, p)));
        #[cfg(feature = "profile")]
        let t = crate::search::probe::now();
        for _ in 0..8 {
            if s.bombs().is_empty() {
                break;
            }
            let gains = s.explode();
            for p in 0..P {
                self.credit(LEAF_BOXES, p, self.discount * per_box[p] * gains[p] as f32);
            }
            s.act([0; P]);
        }
        #[cfg(feature = "profile")]
        let t = {
            crate::search::probe::add(11, t);
            crate::search::probe::now()
        };
        let rays = BoxRays::new(&s);
        #[cfg(feature = "profile")]
        let t = {
            crate::search::probe::add(12, t);
            crate::search::probe::now()
        };
        // `contest` < 1: spots a rival reaches first are worth less (versions/v4/experiments/contest).
        let potential = potentials(&s, &rays, cfg.contest);
        for p in (0..P).filter(|&p| s.players[p].alive) {
            self.credit(POTENTIAL, p, self.discount * per_box[p] * cfg.potential_weight * potential[p]);
        }
        if cfg.free_weight > 0.0 {
            let reach = free_quadrant::reach(&s, &rays, cfg.door_cost, cfg.contest);
            for p in (0..P).filter(|&p| s.players[p].alive) {
                self.credit(FREE, p, self.discount * per_box[p] * cfg.free_weight * reach[p]);
            }
        }
        #[cfg(feature = "profile")]
        crate::search::probe::add(13, t);
    }

    /// Reward per player of `in_game` (0 for the others): own score minus the mean
    /// score of the other players in the game (zero-sum with two players).
    pub fn rewards(&self, cfg: &SearchConfig, in_game: &[bool; P]) -> [f32; P] {
        let players = in_game.iter().filter(|&&g| g).count().max(2) as f32;
        let total: f32 = (0..P).filter(|&p| in_game[p]).map(|p| self.score[p]).sum();
        std::array::from_fn(|p| {
            if !in_game[p] {
                return 0.0;
            }
            // Without trades, opponents eliminated with p don't count as dead for p.
            let traded: f32 = if cfg.trade || self.died_at[p] == ALIVE {
                0.0
            } else {
                (0..P).filter(|&q| q != p && in_game[q] && self.died_at[q] == self.died_at[p]).map(|q| self.penalty[q]).sum()
            };
            REWARD_SCALE * (self.score[p] - (total + traded - self.score[p]) / (players - 1.0))
        })
    }

    /// `rewards(cfg, in_game)[me]` split by source (`PARTS`): the parts add up to it.
    #[cfg(feature = "breakdown")]
    pub fn reward_parts(&self, cfg: &SearchConfig, in_game: &[bool; P], me: usize) -> [f32; 8] {
        let others = in_game.iter().filter(|&&g| g).count().max(2) as f32 - 1.0;
        let mut out = [0.0; 8];
        for (k, part) in self.parts.iter().enumerate() {
            let rest: f32 = (0..P).filter(|&q| q != me && in_game[q]).map(|q| part[q]).sum();
            out[k] = REWARD_SCALE * (part[me] - rest / others);
        }
        let reward = self.rewards(cfg, in_game)[me];
        out[TRADED] = reward - out[..TRADED].iter().sum::<f32>();
        out
    }
}

/// Box gap at which the `box_lead` term reaches its full weight.
const LEAD_SPAN: i32 = 5;

/// Value of one box, in the units of every other reward term (items, death...), for a
/// player `behind` boxes behind the best other living player (negative when ahead), with
/// `alive` players in the game:
/// - `box_slope` per player beyond 2: boxes decide the ranking among survivors, and with
///   more players a box taken by one is one fewer for each of the others;
/// - `box_lead` times the gap over `LEAD_SPAN` (clamped to +-1): above 0, boxes are worth
///   more when behind the leader and less when leading.
///
/// Never below 0.1. With both weights at 0 a box is worth 1.
pub fn box_value(cfg: &SearchConfig, alive: usize, behind: i32) -> f32 {
    let lead = cfg.box_lead * behind.clamp(-LEAD_SPAN, LEAD_SPAN) as f32 / LEAD_SPAN as f32;
    (1.0 + cfg.box_slope * alive.saturating_sub(2) as f32 + lead).max(0.1)
}

/// Boxes `p` trails the best other player of `alive` by (`scored` counts); 0 when alone.
fn behind_leader(scored: &[i32; P], alive: &[bool; P], p: usize) -> i32 {
    (0..P).filter(|&q| q != p && alive[q]).map(|q| scored[q] - scored[p]).max().unwrap_or(0)
}

/// Every player starts with this range and bomb capacity (`item_balance` counts upgrades from them).
const START_RANGE: i32 = 3;
const START_BOMBS: i32 = 1;
/// Bounds of the `item_balance` factor.
const BALANCE_MIN: f32 = 0.25;
const BALANCE_MAX: f32 = 2.0;
/// Boxes left below which `item_scarcity` starts to cut item values (maps start with 30-65).
const SCARCITY_BOXES: f32 = 20.0;

/// Value of the item of kind `kind` that `p` just picked (its effect already applied).
fn item_worth(cfg: &SearchConfig, s: &State, p: usize, kind: u8) -> f32 {
    let pl = &s.players[p];
    let on_map = s.bombs().iter().filter(|b| b.owner as usize == p).count() as i32;
    let (capacity, range) = (pl.bombs_left as i32 + on_map, pl.range as i32);
    // Capacity and range before this pickup.
    let (cap_before, range_before) = if kind == ITEM_BOMB { (capacity - 1, range) } else { (capacity, range - 1) };
    // `item_balance`: range upgrades minus bomb upgrades so far; a lead in range makes bomb
    // items worth more and range items less (and the other way round).
    let lean = ((range_before - START_RANGE) - (cap_before - START_BOMBS)) as f32;
    let (value, cap, extra, before, sign) = if kind == ITEM_BOMB {
        (cfg.bomb_item, cfg.bomb_cap, cfg.bomb_extra, cap_before, 1.0)
    } else {
        (cfg.range_item, cfg.range_cap, cfg.range_extra, range_before, -1.0)
    };
    let balance = (1.0 + sign * cfg.item_balance * lean).clamp(BALANCE_MIN, BALANCE_MAX);
    let mut value = if cfg.item_balance > 0.0 { value * balance } else { value };
    if cfg.item_curve {
        // Diminishing returns on what we already have: x1/capacity for a bomb item, x3/range for
        // a range item (both x1 for the first pickup from the start values).
        let have = if kind == ITEM_BOMB { cap_before as f32 / START_BOMBS as f32 } else { range_before as f32 / START_RANGE as f32 };
        value /= have.max(1.0);
    }
    if cfg.item_scarcity > 0.0 {
        // Items only help to blow up the boxes still there: x(boxes left / 20)^p below 20 boxes.
        let left = s.boxes.iter().filter(|&&b| b).count() as f32;
        value *= (left / SCARCITY_BOXES).min(1.0).powf(cfg.item_scarcity);
    }
    if cap > 0 && before >= cap as i32 {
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

    #[test]
    fn item_balance_favours_the_lagging_upgrade() {
        let cfg = SearchConfig { bomb_item: 1.0, range_item: 1.0, item_balance: 0.25, ..Default::default() };
        let mut s = State::empty();
        // Range 4 (one range item taken), just picked a bomb item: capacity 1 -> 2, lean +1.
        s.players[0].range = 4;
        s.players[0].bombs_left = 2;
        assert_eq!(item_worth(&cfg, &s, 0, ITEM_BOMB), 1.25);
        // Range 6 -> 7 with capacity 1: lean +3, range worth a quarter at most.
        s.players[0].range = 7;
        s.players[0].bombs_left = 1;
        assert_eq!(item_worth(&cfg, &s, 0, ITEM_RANGE), 0.25);
        // Capacity 4, range 3 -> 4: lean -3, range item worth 1.75.
        s.players[0].range = 4;
        s.players[0].bombs_left = 4;
        assert_eq!(item_worth(&cfg, &s, 0, ITEM_RANGE), 1.75);
        // Past the cap the cap still rules: capacity 4 -> 5 with bomb_cap 4.
        let capped = SearchConfig { bomb_cap: 4, bomb_extra: 0.25, ..cfg };
        s.players[0].range = 6;
        s.players[0].bombs_left = 5;
        assert_eq!(item_worth(&capped, &s, 0, ITEM_BOMB), 0.25, "lean (6 - 3) - (4 - 1) = 0, then the cap");
        let off = SearchConfig { item_balance: 0.0, ..cfg };
        assert_eq!(item_worth(&off, &s, 0, ITEM_BOMB), 1.0, "off by default");
    }

    #[test]
    fn item_curve_and_scarcity() {
        let cfg = SearchConfig { bomb_item: 1.2, range_item: 1.2, item_curve: true, ..Default::default() };
        let mut s = State::empty();
        s.boxes[..30].fill(true);
        // First bomb item (capacity 1 -> 2) and first range item (3 -> 4): full value.
        s.players[0].bombs_left = 2;
        assert_eq!(item_worth(&cfg, &s, 0, ITEM_BOMB), 1.2);
        s.players[0].range = 4;
        s.players[0].bombs_left = 1;
        assert_eq!(item_worth(&cfg, &s, 0, ITEM_RANGE), 1.2);
        // Capacity 3 -> 4: a third; range 6 -> 7: half.
        s.players[0].bombs_left = 4;
        assert!((item_worth(&cfg, &s, 0, ITEM_BOMB) - 0.4).abs() < 1e-6);
        s.players[0].range = 7;
        assert!((item_worth(&cfg, &s, 0, ITEM_RANGE) - 0.6).abs() < 1e-6);
        // Scarcity: 5 boxes left of the 20 reference, p = 1: a quarter.
        let scarce = SearchConfig { item_curve: false, item_scarcity: 1.0, ..cfg };
        s.boxes[5..30].fill(false);
        assert!((item_worth(&scarce, &s, 0, ITEM_RANGE) - 0.3).abs() < 1e-6);
        s.boxes[..30].fill(true);
        assert_eq!(item_worth(&scarce, &s, 0, ITEM_RANGE), 1.2, "20+ boxes left: no cut");
    }

    /// Players 0 and 1 die in the same round of a 3-player game, player 2 survives.
    fn two_die_together(trade: bool) -> [f32; P] {
        let cfg = SearchConfig { death_value: 5.0, trade, win_value: 0.0, mutual_value: 0.0, ..Default::default() };
        let mut s = State::empty();
        s.players[0].alive = false;
        s.players[1].alive = false;
        s.players[2].alive = true;
        let mut tally = Tally::new();
        tally.explosions(&cfg, &s, &[true, true, true, false], &[0; P], 0);
        tally.rewards(&cfg, &[true, true, true, false])
    }

    #[test]
    fn a_box_is_worth_more_with_more_players() {
        let cfg = SearchConfig { box_slope: 0.25, ..Default::default() };
        assert_eq!(box_value(&cfg, 2, 0), 1.0);
        assert_eq!(box_value(&cfg, 4, 0), 1.5);
        assert_eq!(box_value(&cfg, 1, 0), 1.0, "a lone survivor counts as a duel");
        assert_eq!(box_value(&SearchConfig::default(), 4, 3), 1.0, "off by default");
    }

    #[test]
    fn a_box_is_worth_more_behind_the_leader() {
        let cfg = SearchConfig { box_lead: 0.5, ..Default::default() };
        assert_eq!(box_value(&cfg, 2, 5), 1.5, "5 behind: full weight");
        assert_eq!(box_value(&cfg, 2, 20), 1.5, "clamped");
        assert_eq!(box_value(&cfg, 2, -5), 0.5, "leading by 5");
        let scored = [10, 14, 12, 30];
        let alive = [true, true, true, false];
        assert_eq!(behind_leader(&scored, &alive, 0), 4, "the dead player's boxes are ignored");
        assert_eq!(behind_leader(&scored, &alive, 1), -2, "the leader is ahead of the next best");
        assert_eq!(behind_leader(&scored, &[true, false, false, false], 0), 0, "alone");
    }

    #[test]
    fn items_of_a_dead_player_are_void() {
        let score_after_pick_and_death = |item_void: bool| {
            let cfg = SearchConfig { item_void, bomb_item: 1.0, death_value: 2.0, ..Default::default() };
            let mut s = State::empty();
            s.players[0].bombs_left = 2;
            let mut tally = Tally::new();
            tally.items(&cfg, &s, &[ITEM_BOMB, 0, 0, 0]);
            s.players[0].alive = false;
            tally.explosions(&cfg, &s, &[true, true, false, false], &[0; P], 1);
            tally.score[0]
        };
        assert_eq!(score_after_pick_and_death(false), 1.0 - 2.0);
        assert_eq!(score_after_pick_and_death(true), -2.0, "the item no longer counts");
    }

    #[test]
    fn dying_together_only_pays_when_lives_can_be_traded() {
        // Scores -5, -5, 0. With trades the other's death halves our loss.
        assert_eq!(two_die_together(true), [-0.5, -0.5, 1.0, 0.0]);
        // Without, the opponent that died with us counts as alive for us.
        assert_eq!(two_die_together(false), [-1.0, -1.0, 1.0, 0.0]);
    }
}
