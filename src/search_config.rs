//! Tunable search parameters. The sets the bot really plays are in
//! `search_profiles.rs`; `Default` here is their common base.

use crate::beam_config::BeamConfig;

/// Upper bound for `depth` (sizes the per-iteration path buffers).
pub const MAX_DEPTH: usize = 24;

#[derive(Clone, Copy, Debug, PartialEq)]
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
    /// Above 0: item values follow the gap between range and bomb upgrades (`reward::item_worth`):
    /// each range upgrade more than bomb upgrades makes a bomb item worth `item_balance` more
    /// (x1 + k * gap) and a range item that much less, within x0.25..x2. 0 = off.
    pub item_balance: f32,
    /// true: diminishing item values, x1/capacity for a bomb item and x3/range for a range item
    /// (values before the pickup; the caps still apply after).
    pub item_curve: bool,
    /// Above 0: items lose value as boxes run out, x(boxes left / 20)^p below 20 boxes. 0 = off.
    pub item_scarcity: f32,
    /// Extra penalty, in boxes, for dying in the same round as a player with more boxes.
    pub mutual_value: f32,
    /// Penalty for being eliminated, in boxes.
    pub death_value: f32,
    /// true: a player eliminated in a simulation loses the value of the items it picked
    /// in it (`reward::Tally`), so items no longer pay for a death.
    pub item_void: bool,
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
    /// Extra value of a box per player alive beyond 2 (`reward::box_value`); 0 = a box is
    /// worth 1 whatever the player count.
    pub box_slope: f32,
    /// Weight of the gap to the best other player in a box's value (`reward::box_value`):
    /// above 0, boxes are worth more when behind; 0 = ignored.
    pub box_lead: f32,
    /// Weight of the leaf "bombing potential" heuristic.
    pub potential_weight: f32,
    /// Factor on a leaf bombing spot that a rival reaches strictly sooner (1 = off): with
    /// boxes scarce mid-game, a spot someone else gets to first is not ours.
    pub contest: f32,
    /// Weight of the leaf "free quadrant" term (`free_quadrant::reach`, 0 = off): boxes in the spawn
    /// quadrant of a player out of the game or dead, over the steps to get there.
    pub free_weight: f32,
    /// With `free_weight`: extra steps a box on the way costs (its bomb and the wait).
    pub door_cost: u8,
    /// Chance that an opponent (not `Search::set_me`'s player) in its tree plays a random legal
    /// move instead of its UCB pick (0 = off). The opponent model predicts real Legend moves only
    /// ~50% of the time and is overconfident (versions/v5/experiments/opponent-model).
    pub opp_noise: f32,
    /// true: a player's root move skips actions that leave it no way out even if the
    /// others stand still (`escape.rs`), when another action keeps one.
    pub seal_veto: bool,
    /// With `seal_veto`: keep a sealing move when the duel opponent is doomed too and we
    /// end with more boxes (`escape::sealed_mask`).
    pub seal_trade: bool,
    /// Above 0: the root move is the best mean among the actions with at least this share
    /// of the top visit count (`Tree::choose_root_action`). 0 = most visited.
    pub pick_share: f32,
    /// Above 0: a root bomb whose blast reaches no box is replaced by the same move without
    /// it when that move's mean is at most this much lower (`Search::spare_empty_bomb`). 0 = off.
    pub spare_margin: f32,
    /// When we are locked last at the root (every living rival leads by more than the boxes
    /// left, `reward::Chase`): our death costs nothing (no death, mutual or win terms), since
    /// we finish last either way (plans/reports/analysis-261202-0351-endgame-when-behind.md).
    pub fearless: bool,
    /// Locked last: leaf penalty per cell of distance to the target rival, over the map's
    /// largest distance. 0 = off.
    pub press: f32,
    /// true: a rollout player in danger with no safe neighbor steps toward the nearest
    /// safe cell (`rollout::escape_moves`) instead of at random.
    pub rollout_escape: bool,
    /// true: a rollout player out of danger walks toward a cell whose blast hits a box no
    /// bomb targets yet, and bombs there 1 time in `box_odds` (`rollout_targets.rs`).
    pub rollout_boxes: bool,
    pub box_odds: u64,
    /// With `rollout_boxes`: a nearer step is taken `box_share` times in 4 (0..=4).
    pub box_share: u64,
    /// With `rollout_boxes`: who seeks boxes. 0 = everyone, 1 = the opponents only,
    /// 2 = our player only (`Search::set_me`).
    pub box_who: u8,
    /// true: the next search starts from the subtree of the moves really played
    /// (`Tree::reroot`), and tree nodes keep the reward earned from their round on.
    pub tree_reuse: bool,
    /// Share of the reused visit counts kept (`Tree::reroot`).
    pub reuse_keep: f32,
    /// Rollouts place a bomb 1 time in `bomb_odds` (when legal).
    pub bomb_odds: u64,
    /// Beam planner settings, `beam_*` keys (`beam.rs`).
    pub beam: BeamConfig,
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
            item_balance: 0.0,
            item_curve: false,
            item_scarcity: 0.0,
            mutual_value: 0.0,
            death_value: 5.0, // Legend deaths with the GA's 3.291 (logs/battles): 4p 4% -> 18%
            item_void: false,
            trade: false,
            win_value: 0.0,
            play_on: true,
            box_slope: 0.0,
            box_lead: 0.0,
            potential_weight: 0.768, // GA, was 0.5
            contest: 1.0,
            free_weight: 0.0,
            door_cost: 3,
            opp_noise: 0.0,
            seal_veto: false,
            seal_trade: false,
            rollout_escape: false,
            rollout_boxes: false,
            box_odds: 2,
            box_share: 3,
            box_who: 0,
            tree_reuse: false,
            reuse_keep: 1.0,
            pick_share: 0.0,
            spare_margin: 0.0,
            fearless: false,
            press: 0.0,
            bomb_odds: 12, // GA, was 8
            beam: BeamConfig::default(),
        }
    }
}

#[allow(dead_code)] // used by the arena and replay binaries
pub fn num<T: std::str::FromStr>(key: &str, value: &str) -> Result<T, String> {
    value.parse().map_err(|_| format!("bad value for {key}: `{value}`"))
}

#[allow(dead_code)] // used by the arena and replay binaries
impl SearchConfig {
    /// Sets one field by its spec name (`depth`, `death`, `opp_trees`, ...).
    pub fn set(&mut self, key: &str, value: &str) -> Result<(), String> {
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
            "item_balance" => c.item_balance = num(key, value)?,
            "item_curve" => c.item_curve = num(key, value)?,
            "item_scarcity" => c.item_scarcity = num(key, value)?,
            "mutual" => c.mutual_value = num(key, value)?,
            "death" => c.death_value = num(key, value)?,
            "item_void" => c.item_void = num(key, value)?,
            "trade" => c.trade = num(key, value)?,
            "play_on" => c.play_on = num(key, value)?,
            "win" => c.win_value = num(key, value)?,
            "potential" => c.potential_weight = num(key, value)?,
            "contest" => c.contest = num(key, value)?,
            "free" => c.free_weight = num(key, value)?,
            "door" => c.door_cost = num(key, value)?,
            "opp_noise" => c.opp_noise = num(key, value)?,
            "box_slope" => c.box_slope = num(key, value)?,
            "box_lead" => c.box_lead = num(key, value)?,
            "seal_veto" => c.seal_veto = num(key, value)?,
            "seal_trade" => c.seal_trade = num(key, value)?,
            "rollout_escape" => c.rollout_escape = num(key, value)?,
            "rollout_boxes" => c.rollout_boxes = num(key, value)?,
            "box_odds" => c.box_odds = num(key, value)?,
            "box_share" => c.box_share = num(key, value)?,
            "box_who" => c.box_who = num(key, value)?,
            "tree_reuse" => c.tree_reuse = num(key, value)?,
            "reuse_keep" => c.reuse_keep = num(key, value)?,
            "pick_share" => c.pick_share = num(key, value)?,
            "spare" => c.spare_margin = num(key, value)?,
            "fearless" => c.fearless = num(key, value)?,
            "press" => c.press = num(key, value)?,
            "bomb_odds" => c.bomb_odds = num(key, value)?,
            "beam" => c.beam.enabled = num(key, value)?,
            k if k.starts_with("beam_") => c.beam.set(k, value)?,
            _ => return Err(format!("unknown key `{key}`")),
        }
        Ok(())
    }

    /// Limits the search relies on (buffer sizes, divisions).
    pub fn check(&self) -> Result<(), String> {
        if self.depth == 0 || self.depth > MAX_DEPTH {
            return Err(format!("depth must be 1..={MAX_DEPTH}"));
        }
        if self.bomb_odds == 0 || self.box_odds == 0 {
            return Err("bomb_odds and box_odds must be >= 1".into());
        }
        if !(0.0..=1.0).contains(&self.contest) || !(0.0..=1.0).contains(&self.opp_noise) {
            return Err("contest and opp_noise must be 0..=1".into());
        }
        if !(0.0..=2.0).contains(&self.item_balance) {
            return Err("item_balance must be 0..=2".into());
        }
        if !(0.0..=4.0).contains(&self.item_scarcity) {
            return Err("item_scarcity must be 0..=4".into());
        }
        if self.spare_margin < 0.0 || self.press < 0.0 {
            return Err("spare and press must be >= 0".into());
        }
        if self.free_weight < 0.0 || self.door_cost > 20 {
            return Err("free must be >= 0 and door 0..=20".into());
        }
        if self.box_share > 4 || self.box_who > 2 {
            return Err("box_share must be 0..=4 and box_who 0..=2".into());
        }
        self.beam.check()
    }
}
