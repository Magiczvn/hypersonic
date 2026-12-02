//! Beam planner settings (`beam.rs`, `beam_eval.rs`). Evaluation weights default to the
//! values of arXiv 2203.09608 (Kowalczyk, Kowalski et al., ICAART 2022), section 5.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BeamConfig {
    /// Key `beam`: the bot plays the beam planner instead of Smitsimax (`beam_turn.rs`).
    pub enabled: bool,
    /// Key `beam_leaf`: Smitsimax keeps searching but scores its iterations with this
    /// evaluation (`Eval::leaf_rewards`) instead of `reward::Tally`. Ignored with `enabled`.
    pub leaf: bool,
    /// States kept per level, and at most `local` of them per cell of our player.
    pub width: usize,
    pub local: usize,
    /// A box our ticking bomb will destroy in t rounds is worth `decay^t`.
    pub decay: f32,
    /// Extra range r (items picked): `range_a * min(5, r) + range_b * r`.
    pub range_a: f32,
    pub range_b: f32,
    /// Extra bombs b: `bomb_a * min(2, b) + bomb_b * min(4, b) + bomb_c * b`.
    pub bomb_a: f32,
    pub bomb_b: f32,
    pub bomb_c: f32,
    /// Per cell of Manhattan distance to each living opponent.
    pub spread: f32,
    /// More than `CROWDED_BOXES` boxes left: cost per cell to the map centre; else cost
    /// per cell of mean distance to the boxes left.
    pub centre: f32,
    pub box_dist: f32,
    /// Cost of a state from which we cannot escape the bombs on the map (paper: SC).
    pub unsafe_cost: f32,
    /// Opponent prediction (paper: OP): a beam per living opponent, the others standing
    /// still, for `opp_ms` with `opp_width` states per level. 0 ms = opponents stand still.
    pub opp_ms: u64,
    pub opp_width: usize,
    /// Root trap check (paper: can_kill): most `can_escape` calls per turn (~3 us each);
    /// past it the remaining actions count as safe. 0 = off.
    pub kill_cap: u32,
}

impl Default for BeamConfig {
    fn default() -> BeamConfig {
        BeamConfig {
            enabled: false,
            leaf: false,
            width: 500,
            local: 12,
            decay: 0.95,
            range_a: 0.9,
            range_b: 0.4,
            bomb_a: 3.4,
            bomb_b: 1.7,
            bomb_c: 0.7,
            spread: 0.05,
            centre: 0.04,
            box_dist: 0.1,
            unsafe_cost: 500.0,
            opp_ms: 5,
            opp_width: 100,
            kill_cap: 3000,
        }
    }
}

#[allow(dead_code)] // used by the arena and replay binaries
impl BeamConfig {
    /// Sets one field from a `beam_*` spec key (`beam_width=300`).
    pub fn set(&mut self, key: &str, value: &str) -> Result<(), String> {
        use crate::search_config::num;
        let c = self;
        match key {
            "beam_leaf" => c.leaf = num(key, value)?,
            "beam_width" => c.width = num(key, value)?,
            "beam_local" => c.local = num(key, value)?,
            "beam_decay" => c.decay = num(key, value)?,
            "beam_range_a" => c.range_a = num(key, value)?,
            "beam_range_b" => c.range_b = num(key, value)?,
            "beam_bomb_a" => c.bomb_a = num(key, value)?,
            "beam_bomb_b" => c.bomb_b = num(key, value)?,
            "beam_bomb_c" => c.bomb_c = num(key, value)?,
            "beam_spread" => c.spread = num(key, value)?,
            "beam_centre" => c.centre = num(key, value)?,
            "beam_box_dist" => c.box_dist = num(key, value)?,
            "beam_unsafe" => c.unsafe_cost = num(key, value)?,
            "beam_opp_ms" => c.opp_ms = num(key, value)?,
            "beam_opp_width" => c.opp_width = num(key, value)?,
            "beam_kill_cap" => c.kill_cap = num(key, value)?,
            _ => return Err(format!("unknown key `{key}`")),
        }
        Ok(())
    }

    pub fn check(&self) -> Result<(), String> {
        if self.width == 0 || self.local == 0 || self.opp_width == 0 {
            return Err("beam_width, beam_local and beam_opp_width must be >= 1".into());
        }
        if !(0.0..=1.0).contains(&self.decay) {
            return Err("beam_decay must be 0..=1".into());
        }
        Ok(())
    }
}
