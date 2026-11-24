//! Tunable search parameters. `Default` is what the submitted bot plays;
//! the local arena overrides fields from `key=value` lists to compare variants.

/// Upper bound for `depth` (sizes the per-iteration path buffers).
pub const MAX_DEPTH: usize = 24;

#[derive(Clone, Copy, Debug)]
pub struct SearchConfig {
    /// Turns simulated per iteration.
    pub depth: usize,
    /// Per-turn discount: earlier gains are worth more.
    pub gamma: f32,
    /// UCB1 exploration constant.
    pub ucb_c: f32,
    /// Value of one picked item, in boxes.
    pub item_value: f32,
    /// Penalty for being eliminated, in boxes.
    pub death_value: f32,
    /// Weight of the leaf "bombing potential" heuristic.
    pub potential_weight: f32,
    /// Rollouts place a bomb 1 time in `bomb_odds` (when legal).
    pub bomb_odds: u64,
    /// true: every player gets a UCB tree (Smitsimax, predicts opponents).
    /// false: only we get a tree, opponents play the rollout policy.
    pub opponent_trees: bool,
    /// k > 0: only we and the k nearest opponents are simulated; the other
    /// opponents stand still (their bombs already on the map still go off) and are
    /// left out of the reward. 0 = simulate everyone.
    pub nearest: usize,
    /// Opponents left out by `nearest` play the rollout policy instead of standing still.
    pub far_rollout: bool,
}

impl Default for SearchConfig {
    fn default() -> SearchConfig {
        SearchConfig {
            depth: 16,
            gamma: 0.95,
            ucb_c: 0.8,
            item_value: 1.5, // arena round 3 (was 0.6)
            death_value: 5.0, // arena rounds 1-3 (was 30: far too cautious)
            potential_weight: 0.5,
            bomb_odds: 8,
            opponent_trees: true,
            nearest: 0,
            far_rollout: false,
        }
    }
}

#[allow(dead_code)] // used by the arena binary
fn num<T: std::str::FromStr>(key: &str, value: &str) -> Result<T, String> {
    value.parse().map_err(|_| format!("bad value for {key}: `{value}`"))
}

impl SearchConfig {
    /// Default config with overrides like `death=15,opp_trees=false`.
    #[allow(dead_code)] // used by the arena binary
    pub fn parse(spec: &str) -> Result<SearchConfig, String> {
        let mut c = SearchConfig::default();
        for pair in spec.split(',').map(str::trim).filter(|p| !p.is_empty()) {
            let (key, value) = pair.split_once('=').ok_or(format!("expected key=value, got `{pair}`"))?;
            match key {
                "depth" => c.depth = num(key, value)?,
                "gamma" => c.gamma = num(key, value)?,
                "ucb" => c.ucb_c = num(key, value)?,
                "item" => c.item_value = num(key, value)?,
                "death" => c.death_value = num(key, value)?,
                "potential" => c.potential_weight = num(key, value)?,
                "bomb_odds" => c.bomb_odds = num(key, value)?,
                "opp_trees" => c.opponent_trees = num(key, value)?,
                "nearest" => c.nearest = num(key, value)?,
                "far_rollout" => c.far_rollout = num(key, value)?,
                _ => return Err(format!("unknown key `{key}`")),
            }
        }
        if c.depth == 0 || c.depth > MAX_DEPTH {
            return Err(format!("depth must be 1..={MAX_DEPTH}"));
        }
        if c.bomb_odds == 0 {
            return Err("bomb_odds must be >= 1".into());
        }
        Ok(c)
    }
}
