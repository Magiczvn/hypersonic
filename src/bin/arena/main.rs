//! Local arena: plays bot variants against each other with the exact rules
//! simulator (validated with 0 desyncs against CodinGame), in parallel threads.
//!
//! cargo run --release --bin arena -- --games 100 --players 2 --iters 6000 --a "" --b "death=15"
//!
//! `--iters-b` gives variant B its own iteration budget (default: `--iters`), e.g. to
//! credit a variant that searches faster with the iterations it would get in 70 ms.
//!
//! `--ms N` replaces the iteration budgets with N ms of wall clock per move (use
//! fewer `--threads` than cores so timing stays fair). `--first-ms N` gives the first
//! move N ms (the real bot: 900 vs 65); `--first-ms-b` gives variant B its own.
//!
//! Each map is played twice with the seats swapped, so neither variant gets the
//! better corners. With 4 players the seats alternate A, B, A, B.
//!
//! `--b same` plays A against itself: the noise floor (and any seat bias) that a
//! variant's gain must clear on those seeds. `--threads` defaults to 4 so the machine
//! stays usable; raise it for unattended runs.

// The bot modules are shared with the real bot; the arena uses only part of them.
#![allow(dead_code)]

#[path = "../../beam.rs"]
mod beam;
#[path = "../../beam_config.rs"]
mod beam_config;
#[path = "../../beam_eval.rs"]
mod beam_eval;
#[path = "../../beam_opponents.rs"]
mod beam_opponents;
#[path = "../../beam_turn.rs"]
mod beam_turn;
#[path = "../../bitboard.rs"]
mod bitboard;
#[path = "../../escape.rs"]
mod escape;
#[path = "../../game.rs"]
mod game;
#[path = "../../free_quadrant.rs"]
mod free_quadrant;
#[path = "../../heuristic.rs"]
mod heuristic;
mod map_gen;
mod match_runner;
#[path = "../../reward.rs"]
mod reward;
#[path = "../../rng.rs"]
mod rng;
#[path = "../../rollout.rs"]
mod rollout;
#[path = "../../rollout_targets.rs"]
mod rollout_targets;
#[path = "../../turn_diff.rs"]
mod turn_diff;
#[path = "../../search.rs"]
mod search;
#[path = "../../search_config.rs"]
mod search_config;
#[path = "../../search_profiles.rs"]
mod search_profiles;
#[path = "../../search_tree.rs"]
mod search_tree;

use match_runner::{play, GameResult};
use search_profiles::Profiles;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;

struct Args {
    games: usize,
    players: usize,
    iters: u32,
    iters_b: Option<u32>,
    ms: u64,
    first_ms: u64,
    first_ms_b: Option<u64>,
    seed: u64,
    threads: usize,
    a: Profiles,
    b: Profiles,
}

fn parse_args() -> Result<Args, String> {
    let mut b_same = false;
    let mut args = Args {
        games: 40,
        players: 2,
        iters: 6000,
        iters_b: None,
        ms: 0,
        first_ms: 0,
        first_ms_b: None,
        seed: 1,
        threads: 4,
        a: Profiles::default(),
        b: Profiles::default(),
    };
    let raw: Vec<String> = std::env::args().skip(1).collect();
    for pair in raw.chunks(2) {
        let [key, value] = pair else { return Err(format!("missing value for {}", pair[0])) };
        let bad = || format!("bad value for {key}: `{value}`");
        match key.as_str() {
            "--games" => args.games = value.parse().map_err(|_| bad())?,
            "--players" => args.players = value.parse().map_err(|_| bad())?,
            "--iters" => args.iters = value.parse().map_err(|_| bad())?,
            "--iters-b" => args.iters_b = Some(value.parse().map_err(|_| bad())?),
            "--ms" => args.ms = value.parse().map_err(|_| bad())?,
            "--first-ms" => args.first_ms = value.parse().map_err(|_| bad())?,
            "--first-ms-b" => args.first_ms_b = Some(value.parse().map_err(|_| bad())?),
            "--seed" => args.seed = value.parse().map_err(|_| bad())?,
            "--threads" => args.threads = value.parse().map_err(|_| bad())?,
            "--a" => args.a = Profiles::parse(value)?,
            "--b" if value == "same" => b_same = true,
            "--b" => args.b = Profiles::parse(value)?,
            _ => return Err(format!("unknown option {key}")),
        }
    }
    if !(2..=4).contains(&args.players) {
        return Err("--players must be 2, 3 or 4".into());
    }
    if args.threads == 0 {
        return Err("--threads must be at least 1".into());
    }
    if b_same {
        args.b = args.a;
    }
    Ok(args)
}

/// Seat `p` plays variant B when `(p + swap) % 2 == 1`.
fn is_b(p: usize, swap: usize) -> bool {
    (p + swap) % 2 == 1
}

fn main() {
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("arena: {e}");
            std::process::exit(2);
        }
    };
    let started = Instant::now();
    let next = AtomicUsize::new(0);
    let results: Mutex<Vec<(usize, GameResult)>> = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..args.threads {
            scope.spawn(|| loop {
                let g = next.fetch_add(1, Ordering::Relaxed);
                if g >= args.games {
                    break;
                }
                let swap = g % 2; // games 2k and 2k+1 share a map, seats swapped
                let configs = std::array::from_fn(|p| if is_b(p, swap) { args.b } else { args.a });
                let map_seed = args.seed.wrapping_mul(1_000_003).wrapping_add((g / 2) as u64);
                let iters = std::array::from_fn(|p| if is_b(p, swap) { args.iters_b.unwrap_or(args.iters) } else { args.iters });
                let first = std::array::from_fn(|p| if is_b(p, swap) { args.first_ms_b.unwrap_or(args.first_ms) } else { args.first_ms });
                let result = play(map_seed, args.players, &configs, &iters, args.ms, &first);
                results.lock().unwrap().push((swap, result));
            });
        }
    });
    report(&args, &results.into_inner().unwrap(), started.elapsed().as_secs_f32());
}

fn report(args: &Args, results: &[(usize, GameResult)], secs: f32) {
    // Per variant: [games won outright, sum of ranks, seats, boxes, deaths].
    let mut stats = [[0f32; 5]; 2];
    let mut turns = 0usize;
    for (swap, r) in results {
        turns += r.turns;
        for p in 0..args.players {
            let st = &mut stats[is_b(p, *swap) as usize];
            st[0] += (r.rank[p] == 1 && r.rank.iter().take(args.players).filter(|&&k| k == 1).count() == 1) as u8 as f32;
            st[1] += r.rank[p] as f32;
            st[2] += 1.0;
            st[3] += r.boxes[p] as f32;
            st[4] += r.died[p] as u8 as f32;
        }
    }
    let games = results.len().max(1) as f32;
    println!(
        "{} games, {} players, {}/{} iters/move (A/B), {} ms/move (0 = iters), {:.0}s, avg {:.0} turns",
        results.len(),
        args.players,
        args.iters,
        args.iters_b.unwrap_or(args.iters),
        args.ms,
        secs,
        turns as f32 / games
    );
    for (name, st) in ["A", "B"].iter().zip(stats) {
        let seats = st[2].max(1.0);
        println!(
            "{name}: outright wins {:.0} ({:.1}%/game) | avg rank {:.2} | boxes/seat {:.1} | deaths/seat {:.2}",
            st[0],
            100.0 * st[0] / games,
            st[1] / seats,
            st[3] / seats,
            st[4] / seats
        );
    }
}
