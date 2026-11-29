//! `replay <dir|log> predict`: how well our search predicts real opponents.
//!
//! On every `--every`-th turn of each game (2+ players alive), runs our search from the logged
//! state and scores each living opponent's tree against the move it really played:
//! log-probability of that move under the root visit shares (floored), and whether it is the
//! predicted move (`SearchResult::actions`). A uniform guess over the legal moves is the reference.

use crate::action_of;
use crate::game::{State, ACTIONS, P};
use crate::game_log::GameLog;
use crate::predict_report::{report, Score};
use crate::search::{Budget, Search};
use crate::search_profiles::Profiles;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

/// Probability given to a move the tree never visited.
pub const FLOOR: f64 = 1e-3;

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

/// Visit share of `real` (0 for an empty tree).
fn share(visits: &[(u32, f32); ACTIONS], real: usize) -> f64 {
    let total: u64 = visits.iter().map(|&(v, _)| v as u64).sum();
    if total == 0 {
        0.0
    } else {
        visits[real].0 as f64 / total as f64
    }
}

/// (log-probability of `real` under the root visit shares, floored at `FLOOR`; `real == predicted`).
pub fn score(visits: &[(u32, f32); ACTIONS], real: usize, predicted: usize) -> (f64, bool) {
    (share(visits, real).max(FLOOR).ln(), real == predicted)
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
            let visits = search.root_stats(p);
            let (logp, hit) = score(&visits, sample.real[p], result.actions[p]);
            let legal = sample.state.legal_mask(p).count_ones().max(1) as f64;
            let share = share(&visits, sample.real[p]);
            Score { alive, turn: sample.turn, real: sample.real[p], logp, hit, uniform: -legal.ln(), share, legal }
        })
        .collect()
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
    println!("log-p: mean ln P(real move) under the opponent's root visit shares (floor {FLOOR}); gain = log-p - uniform;");
    println!("cal log-p: the same after mixing in the best uniform share per row (mix), independent of sharpness");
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
        assert!((crate::predict_report::mixed_logp(0.0, 4.0, 0.2) - 0.05f64.ln()).abs() < 1e-12, "unvisited move: mix / legal");
        assert!((crate::predict_report::mixed_logp(1.0, 4.0, 0.2) - 0.85f64.ln()).abs() < 1e-12);
    }
}
