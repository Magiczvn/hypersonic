//! `replay <dir|log> predict`: how well our search predicts real opponents.
//!
//! On every `--every`-th turn of each game (2+ players alive), runs our search from the logged
//! state and scores each living opponent's tree against the move it really played:
//! log-probability of that move under the root visit shares (floored), and whether it is the
//! predicted move (`SearchResult::actions`). A uniform guess over the legal moves is the reference.

use crate::game::{State, ACTIONS, P};
use crate::action_of;
use crate::game_log::GameLog;
use crate::search::{Budget, Search};
use crate::search_profiles::Profiles;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

/// Probability given to a move the tree never visited.
pub const FLOOR: f64 = 1e-3;
const BUCKETS: [(usize, &str); 4] = [(20, "turns 0-19"), (60, "turns 20-59"), (100, "turns 60-99"), (usize::MAX, "turns 100+")];

pub struct Options {
    pub every: usize,
    pub iters: u32,
    pub seed: u64,
    pub threads: usize,
    pub profiles: Profiles,
}

/// One searched position: the state and every player's real action there.
struct Sample {
    game: u64,
    turn: usize,
    state: State,
    real: [usize; P],
    me: usize,
}

/// One opponent prediction.
#[derive(Clone, Copy)]
struct Score {
    alive: usize,
    turn: usize,
    real: usize,
    logp: f64,
    hit: bool,
    uniform: f64,
}

/// (log-probability of `real` under the root visit shares, floored at `FLOOR`; `real == predicted`).
pub fn score(visits: &[(u32, f32); ACTIONS], real: usize, predicted: usize) -> (f64, bool) {
    let total: u64 = visits.iter().map(|&(v, _)| v as u64).sum();
    let p = if total == 0 { 0.0 } else { visits[real].0 as f64 / total as f64 };
    (p.max(FLOOR).ln(), real == predicted)
}

/// Samples of one game, walking its rounds once (as `rebuild` does).
fn collect(log: &GameLog, game: u64, every: usize, out: &mut Vec<Sample>) {
    let mut s = log.start.clone();
    for (turn, round) in log.rounds.iter().enumerate() {
        let real: [usize; P] = std::array::from_fn(|p| action_of(&s, p, round[p]));
        if turn % every == 0 && s.alive_count() >= 2 && s.players[log.me].alive {
            out.push(Sample { game, turn, state: s.clone(), real, me: log.me });
        }
        s.explode();
        s.act(real);
    }
}

fn evaluate(sample: &Sample, opt: &Options) -> Vec<Score> {
    let seed = opt.seed ^ sample.game.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (sample.turn as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    let mut search = Search::new(seed, opt.profiles);
    search.set_me(sample.me);
    let result = search.run(&sample.state, Budget::Iterations(opt.iters));
    let alive = sample.state.alive_count();
    (0..P)
        .filter(|&p| p != sample.me && sample.state.players[p].alive)
        .map(|p| {
            let (logp, hit) = score(&search.root_stats(p), sample.real[p], result.actions[p]);
            let legal = sample.state.legal_mask(p).count_ones().max(1) as f64;
            Score { alive, turn: sample.turn, real: sample.real[p], logp, hit, uniform: -legal.ln() }
        })
        .collect()
}

#[derive(Default)]
struct Row {
    n: usize,
    logp: f64,
    hits: usize,
    uniform: f64,
}

impl Row {
    fn add(&mut self, s: &Score) {
        self.n += 1;
        self.logp += s.logp;
        self.hits += s.hit as usize;
        self.uniform += s.uniform;
    }

    fn print(&self, label: &str) {
        if self.n == 0 {
            return;
        }
        let n = self.n as f64;
        println!(
            "  {label:<16} {:>6}  log-p {:>7.3}  top-1 {:>5.1}%  uniform log-p {:>7.3}  gain {:>+6.3}",
            self.n,
            self.logp / n,
            100.0 * self.hits as f64 / n,
            self.uniform / n,
            (self.logp - self.uniform) / n
        );
    }
}

fn kind(a: usize) -> &'static str {
    match a {
        0 => "real: stay",
        1..=4 => "real: move",
        _ => "real: bomb",
    }
}

fn report(scores: &[Score]) {
    let mut by_alive: BTreeMap<usize, Vec<&Score>> = BTreeMap::new();
    for s in scores {
        by_alive.entry(s.alive).or_default().push(s);
    }
    let mut all = Row::default();
    scores.iter().for_each(|s| all.add(s));
    all.print("all");
    for (alive, list) in by_alive {
        println!("{alive} players alive at the root");
        let mut rows: BTreeMap<&str, Row> = BTreeMap::new();
        let mut total = Row::default();
        for s in list {
            total.add(s);
            let bucket = BUCKETS.iter().find(|(end, _)| s.turn < *end).map_or("?", |b| b.1);
            rows.entry(bucket).or_default().add(s);
            rows.entry(kind(s.real)).or_default().add(s);
        }
        total.print("all");
        for (_, label) in BUCKETS {
            if let Some(r) = rows.get(label) {
                r.print(label);
            }
        }
        for label in ["real: move", "real: bomb", "real: stay"] {
            if let Some(r) = rows.get(label) {
                r.print(label);
            }
        }
    }
}

/// Scores the games `logs` (game id, parsed log) and prints the report.
pub fn predict(logs: &[(u64, GameLog)], opt: &Options) {
    let mut samples = Vec::new();
    for (game, log) in logs {
        collect(log, *game, opt.every.max(1), &mut samples);
    }
    let results: Vec<Mutex<Vec<Score>>> = samples.iter().map(|_| Mutex::new(Vec::new())).collect();
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..opt.threads.max(1) {
            scope.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(sample) = samples.get(i) else { break };
                *results[i].lock().unwrap() = evaluate(sample, opt);
            });
        }
    });
    let scores: Vec<Score> = results.into_iter().flat_map(|m| m.into_inner().unwrap()).collect();
    println!(
        "{} games, {} positions, {} opponent moves; {} iterations, every {} turns, seed {}",
        logs.len(),
        samples.len(),
        scores.len(),
        opt.iters,
        opt.every,
        opt.seed
    );
    println!("log-p: mean ln P(real move) under the opponent's root visit shares (floor {FLOOR}); gain = log-p - uniform");
    report(&scores);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scores_the_visit_share_of_the_real_move() {
        let mut visits = [(0u32, 0f32); ACTIONS];
        visits[1].0 = 75;
        visits[3].0 = 25;
        let (logp, hit) = score(&visits, 3, 1);
        assert!((logp - 0.25f64.ln()).abs() < 1e-12);
        assert!(!hit);
        assert_eq!(score(&visits, 1, 1).1, true);
        assert_eq!(score(&visits, 7, 1).0, FLOOR.ln(), "never visited: floored");
        assert_eq!(score(&[(0, 0.0); ACTIONS], 0, 0).0, FLOOR.ln(), "empty tree: floored");
    }
}
