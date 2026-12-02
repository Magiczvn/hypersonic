//! One turn of the beam planner (key `beam`): predict the opponents, filter our root
//! actions, then plan our line in the time left.

use std::time::{Duration, Instant};

use crate::beam::plan;
use crate::beam_config::BeamConfig;
use crate::beam_opponents::{predict, root_mask};
use crate::game::{State, P};
use crate::search::Budget;

/// Fixed iteration budgets (local arena) in beam nodes: a Smitsimax iteration costs about
/// as much as 3 beam nodes (bench: ~15 k iterations vs ~50 k nodes in 65 ms, 4p).
const NODES_PER_ITERATION: u32 = 3;
/// The beam stops expanding this long before the deadline: the last level's sort, clones
/// and survivability checks run after it (CodinGame test 932627992: 67-73 ms on a 65 ms budget).
/// 12 since 41874877 timed out in 2 of 113 Legend games with 6, both 4p (3 predictions + root mask).
const FINISH_MARGIN: Duration = Duration::from_millis(12);

/// Our action and each opponent's predicted first action, plus the beam nodes evaluated.
pub fn decide(root: &State, me: usize, cfg: &BeamConfig, budget: Budget) -> ([usize; P], u32) {
    let lines = match budget {
        Budget::Until(_) => predict(root, me, cfg, || Budget::Until(Instant::now() + Duration::from_millis(cfg.opp_ms))),
        // Same share of the work as `opp_ms` out of the bot's 65 ms turn.
        Budget::Iterations(n) => {
            let nodes = n.saturating_mul(NODES_PER_ITERATION) as u64 * cfg.opp_ms / 65;
            predict(root, me, cfg, || Budget::Iterations(nodes.max(1) as u32))
        }
    };
    let mask = root_mask(root, me, cfg);
    let ours = match budget {
        Budget::Iterations(n) => Budget::Iterations(n.saturating_mul(NODES_PER_ITERATION)),
        Budget::Until(deadline) => Budget::Until(deadline - FINISH_MARGIN),
    };
    let best = plan(root, me, mask, &lines, cfg, ours);
    let mut actions: [usize; P] = std::array::from_fn(|q| lines[q].first().copied().unwrap_or(0));
    actions[me] = best.first;
    (actions, best.nodes.min(u32::MAX as u64) as u32)
}
