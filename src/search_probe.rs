//! Cycle counters per section of `Search::iterate`, built only with `--features profile`
//! (the bot and its bundle never include this file). Single-threaded use only (replay).
//! Each probe costs ~25-40 cycles: trust the shares of long sections (`leaf`), not of the
//! short per-round ones, and compare iterations with the plain build.
#![allow(dead_code)] // `report` is printed by the replay binary only

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// 0..=9 are the parts of an iteration, 10 the whole of it, 11.. parts of `leaf` (8).
pub const NAMES: [&str; 14] = [
    "clone", "explode", "tally_explosions", "danger_map", "rollout_action", "tree_select", "act", "tally_items", "leaf", "backup",
    "iterate_total", "leaf.pending_bombs", "leaf.rays", "leaf.potential",
];

static CYCLES: [AtomicU64; 14] = [const { AtomicU64::new(0) }; 14];
static CALLS: [AtomicU64; 14] = [const { AtomicU64::new(0) }; 14];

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

/// One line per section: share of `iterate_total` cycles, calls and cycles per call.
pub fn report() -> String {
    let total = CYCLES[10].load(Relaxed).max(1) as f64;
    let mut out = String::from("profile (share of iterate cycles, calls, cycles/call):\n");
    let mut parts = 0u64;
    for (i, name) in NAMES.iter().enumerate() {
        let (c, n) = (CYCLES[i].load(Relaxed), CALLS[i].load(Relaxed));
        if i < 10 {
            parts += c;
        }
        if i == 11 {
            out += &format!("  {:<17} {:>5.1}%\n", "unattributed", 100.0 * (total - parts as f64) / total);
        }
        out += &format!("  {name:<17} {:>5.1}% {n:>10} {:>8.0}\n", 100.0 * c as f64 / total, c as f64 / n.max(1) as f64);
    }
    out
}
