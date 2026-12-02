//! `replay <log> speed <turn> [--ms 500] [--width 500]`: simulator throughput from a real
//! position, in the unit of the beam search paper (arXiv 2203.09608): "actions" = one
//! clone + simulated round of a child state, in a beam where only we branch and the
//! opponents stand still. Also the same with our `Tally::leaf` per child, and the
//! Smitsimax search's own rounds in the same wall time.

use std::time::{Duration, Instant};

use crate::game::{State, ACTIONS, P};
use crate::reward::Tally;
use crate::search::{Budget, Search};
use crate::search_profiles::Profiles;

/// Deepest beam level before it restarts from the root.
const MAX_LEVEL: usize = 20;

/// Expands a beam level by level for `budget`: every child of every kept state is one
/// action; the first `width` living children form the next level (no scoring, so the
/// count is the engine alone). Returns (actions, deepest level reached).
fn beam_actions(root: &State, me: usize, width: usize, budget: Duration, leaf: Option<&Profiles>) -> (u64, usize) {
    let cfg = leaf.map(|pr| pr.for_root(root));
    let end = Instant::now() + budget;
    let (mut actions, mut deepest) = (0u64, 0usize);
    let mut level = vec![root.clone()];
    let mut next: Vec<State> = Vec::with_capacity(width);
    let mut depth = 0;
    while Instant::now() < end {
        if level.is_empty() || depth == MAX_LEVEL {
            level = vec![root.clone()];
            depth = 0;
        }
        next.clear();
        for s in &level {
            let mask = s.legal_mask(me);
            for a in (0..ACTIONS).filter(|&a| mask & (1 << a) != 0) {
                let mut child = s.clone();
                let mut acts = [0; P];
                acts[me] = a;
                child.step(acts);
                actions += 1;
                if let Some(cfg) = &cfg {
                    Tally::new().leaf(cfg, child.clone());
                }
                if child.players[me].alive && next.len() < width {
                    next.push(child);
                }
            }
        }
        std::mem::swap(&mut level, &mut next);
        depth += 1;
        deepest = deepest.max(depth);
    }
    (actions, deepest)
}

pub fn speed(root: &State, me: usize, profiles: Profiles, ms: u64, width: usize) {
    let budget = Duration::from_millis(ms);
    let (raw, deep) = beam_actions(root, me, width, budget, None);
    println!("beam engine only : {raw:>9} actions / {ms} ms (deepest level {deep})");
    let (with_leaf, deep) = beam_actions(root, me, width, budget, Some(&profiles));
    println!("beam + Tally::leaf: {with_leaf:>9} actions / {ms} ms (deepest level {deep})");
    let cfg = profiles.for_root(root);
    let mut search = Search::new(1, profiles);
    search.set_me(me);
    let result = search.run(root, Budget::Until(Instant::now() + budget));
    let rounds = result.iterations as u64 * cfg.depth as u64;
    println!("smitsimax        : {:>9} iterations x depth {} = {rounds} rounds (all players move)", result.iterations, cfg.depth);
}
