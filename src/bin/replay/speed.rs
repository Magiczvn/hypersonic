//! `replay <log> speed <turn> [--ms 500] [--width 500]`: simulator throughput from a real
//! position, in the unit of the beam search paper (arXiv 2203.09608): "actions" = one
//! clone + simulated round of a child state, in a beam where only we branch and the
//! opponents stand still. Also the same with our `Tally::leaf` per child, and the
//! Smitsimax search's own rounds in the same wall time, and the beam planner's line.

use std::time::{Duration, Instant};

use crate::{beam, beam_opponents};
use crate::frame_json::action_name;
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
    println!("smitsimax picks  : {}", action_name(result.actions[me]));
    let eval = crate::beam_eval::Eval::new(&cfg.beam, root);
    let t = Instant::now();
    let total: f32 = (0..100_000).map(|_| eval.evaluate(&cfg.beam, std::hint::black_box(root), me)).sum();
    println!("beam eval        : {:.0} ns per call ({total:.0})", t.elapsed().as_nanos() as f64 / 1e5);
    // The beam as the bot would run it: predicted opponents, filtered root actions.
    let names = |line: &[usize]| line.iter().take(12).map(|&a| action_name(a)).collect::<Vec<_>>().join(" ");
    let t = Instant::now();
    let lines = beam_opponents::predict(root, me, &cfg.beam, || Budget::Until(Instant::now() + Duration::from_millis(cfg.beam.opp_ms)));
    let predict_ms = t.elapsed().as_secs_f64() * 1e3;
    let t = Instant::now();
    let mask = beam_opponents::root_mask(root, me, &cfg.beam);
    let mask_ms = t.elapsed().as_secs_f64() * 1e3;
    println!("beam opponents   : predicted in {predict_ms:.1} ms, root mask {mask:#012b} of {:#012b} in {mask_ms:.2} ms", root.legal_mask(me));
    for (q, line) in lines.iter().enumerate().filter(|(_, l)| !l.is_empty()) {
        println!("  {q} predicted    : {}", names(line));
    }
    for ms in [50, ms] {
        let plan = beam::plan(root, me, mask, &lines, &cfg.beam, Budget::Until(Instant::now() + Duration::from_millis(ms)));
        println!("beam {ms:>4} ms     : {:>9} nodes, {} levels, score {:.2}, line {}", plan.nodes, plan.levels, plan.score, names(&plan.line));
    }
}
