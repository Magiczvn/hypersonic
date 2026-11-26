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
    /// `item_value` once only two players are left (a box race, items pay off less).
    pub item_duel_value: f32,
    /// Extra penalty, in boxes, for dying in the same round as a player with more boxes.
    pub mutual_value: f32,
    /// Penalty for being eliminated, in boxes.
    pub death_value: f32,
    /// `death_value` once only two players are left: Legend games show duels reward
    /// risk (the opponent dies first), crowded games punish it.
    pub death_duel_value: f32,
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
}

impl Default for SearchConfig {
    fn default() -> SearchConfig {
        SearchConfig {
            depth: 15, // GA (logs/ga), was 16
            gamma: 0.975, // GA, was 0.95
            ucb_c: 0.618, // GA, was 0.8
            item_value: 1.344, // GA, was 1.5 (only used with 3+ players alive)
            item_duel_value: 1.5,
            mutual_value: 0.0,
            death_value: 5.0, // Legend deaths with the GA's 3.291 (logs/battles): 4p 4% -> 18%
            death_duel_value: 3.291, // GA (logs/ga): duels won 43% -> 68% on Legend
            win_value: 0.0,
            play_on: true,
            waste_value: 0.0,
            waste_last_only: false,
            potential_weight: 0.768, // GA, was 0.5
            bomb_odds: 12, // GA, was 8
            fresh_odds: 0,
            reuse_tree: false,
            reuse_keep: 0.2,
            opponent_trees: true,
            nearest: 0,
            radius: 0,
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
                "item_duel" => c.item_duel_value = num(key, value)?,
                "mutual" => c.mutual_value = num(key, value)?,
                "death" => c.death_value = num(key, value)?,
                "death_duel" => c.death_duel_value = num(key, value)?,
                "play_on" => c.play_on = num(key, value)?,
                "win" => c.win_value = num(key, value)?,
                "waste_last" => c.waste_last_only = num(key, value)?,
                "waste" => c.waste_value = num(key, value)?,
                "potential" => c.potential_weight = num(key, value)?,
                "bomb_odds" => c.bomb_odds = num(key, value)?,
                "fresh_odds" => c.fresh_odds = num(key, value)?,
                "reuse" => c.reuse_tree = num(key, value)?,
                "reuse_keep" => c.reuse_keep = num(key, value)?,
                "opp_trees" => c.opponent_trees = num(key, value)?,
                "nearest" => c.nearest = num(key, value)?,
                "radius" => c.radius = num(key, value)?,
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
