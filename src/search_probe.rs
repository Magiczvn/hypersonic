//! Cycle counters per section of `Search::iterate`, built only with `--features profile`
//! (the bot and its bundle never include this file). Single-threaded use only (replay).
//! `report` subtracts the probes' own cost (calibrated on empty sections), so short
//! per-round sections read about right; compare iterations with the plain build too.
#![allow(dead_code)] // `report` is printed by the replay binary only

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// 0..=9 are the parts of an iteration, 10 the whole of it, 11..=13 parts of `leaf` (8),
/// 14 the UCB pick inside `tree_select` (5), 15 the calibration slot.
pub const NAMES: [&str; 16] = [
    "clone", "explode", "tally_explosions", "danger_map", "rollout_action", "tree_select", "act", "tally_items", "leaf", "backup",
    "iterate_total", "leaf.pending_bombs", "leaf.rays", "leaf.potential", "tree_select.ucb", "calibration",
];
const CAL: usize = 15;

static CYCLES: [AtomicU64; 16] = [const { AtomicU64::new(0) }; 16];
static CALLS: [AtomicU64; 16] = [const { AtomicU64::new(0) }; 16];

#[inline(always)]
pub fn now() -> u64 {
    // SAFETY: rdtsc has no preconditions on x86_64.
    unsafe { core::arch::x86_64::_rdtsc() }
}

#[inline(always)]
pub fn add(section: usize, start: u64) {
    CYCLES[section].fetch_add(now().wrapping_sub(start), Relaxed);
    CALLS[section].fetch_add(1, Relaxed);
}

/// (cycles counted inside an empty section, full cost of one probe pair to its caller).
fn calibrate() -> (f64, f64) {
    const RUNS: u64 = 200_000;
    let before = CYCLES[CAL].load(Relaxed);
    let t0 = now();
    for _ in 0..RUNS {
        add(CAL, std::hint::black_box(now()));
    }
    let full = now().wrapping_sub(t0) as f64 / RUNS as f64;
    let inside = (CYCLES[CAL].load(Relaxed) - before) as f64 / RUNS as f64;
    (inside, full)
}

/// One line per section: share of the iteration, calls and cycles per call, after
/// subtracting the probes' cost (own probe inside each section, nested probes' full cost).
pub fn report() -> String {
    let (inside, full) = calibrate();
    let calls = |i: usize| CALLS[i].load(Relaxed) as f64;
    let nested = |i: usize| match i {
        10 => (0..10).chain(11..15).map(calls).sum(),
        5 => calls(14),
        8 => (11..14).map(calls).sum(),
        _ => 0.0,
    };
    let net = |i: usize| (CYCLES[i].load(Relaxed) as f64 - calls(i) * inside - nested(i) * full).max(0.0);
    let total = net(10).max(1.0);
    let iters = calls(10).max(1.0);
    let mut out = format!("profile (probe {inside:.0} inside / {full:.0} full cycles; share, calls/iter, cycles/call):\n");
    let parts: f64 = (0..10).map(net).sum();
    for (i, name) in NAMES.iter().enumerate().take(CAL) {
        if i == 11 {
            out += &format!("  {:<18} {:>5.1}%\n", "unattributed", 100.0 * (total - parts) / total);
        }
        out += &format!("  {name:<18} {:>5.1}% {:>6.1} {:>8.0}\n", 100.0 * net(i) / total, calls(i) / iters, net(i) / calls(i).max(1.0));
    }
    out += &format!("  net cycles/iteration {:.0}\n", total / iters);
    out
}