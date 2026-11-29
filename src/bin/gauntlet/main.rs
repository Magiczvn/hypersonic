//! Gauntlet: a candidate bot executable against a pool of older ones (versions/vN/bot.rs built
//! by scripts/gauntlet.py), refereed by our rules simulator over the CodinGame protocol.
//! Unlike the arena (one binary, configs only), the opponents run their own code.
//!
//! gauntlet --candidate c.exe --pool v1.exe,v2.exe [--players 2] [--games 40] [--seed 1] [--threads 2]
//!
//! Game g: map from (seed, g / players); the candidate sits in seat g % players, the other
//! seats rotate through the pool. Bots think on the wall clock, so `--threads` (games at once)
//! times the player count should stay under the free cores. A reply later than the CodinGame
//! limit (1000 ms first turn, 100 ms after) is counted as late, not eliminated.

#![allow(dead_code)]

#[path = "../../bitboard.rs"]
mod bitboard;
mod bot_process;
#[path = "../../game.rs"]
mod game;
#[path = "../arena/map_gen.rs"]
mod map_gen;
mod referee_io;
mod report;
#[path = "../../turn_input.rs"]
mod turn_input;

use bot_process::{BotProcess, Reply};
use game::P;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const MAX_TURNS: usize = 200;
const TURNS_AFTER_LAST_BOX: usize = 20;
/// Local waits are generous (busy machine); the CodinGame limits only count late replies.
const WAIT_FIRST: Duration = Duration::from_millis(3000);
const WAIT: Duration = Duration::from_millis(600);
const LIMIT_FIRST: Duration = Duration::from_millis(1000);
const LIMIT: Duration = Duration::from_millis(100);

pub struct Args {
    pub candidate: PathBuf,
    pub pool: Vec<PathBuf>,
    pub players: usize,
    pub games: usize,
    pub seed: u64,
    pub threads: usize,
    /// Folder for every bot's stderr, one file per game and seat (--logs).
    pub logs: Option<PathBuf>,
}

/// One game from the candidate's view: its seat, every seat's bot name, every seat's outcome.
pub type GameRecord = (usize, Vec<String>, Vec<Seat>);

#[derive(Default, Clone, Copy)]
pub struct Seat {
    pub rank: usize, // 0 = first, ties shared
    pub died: bool,
    pub late: u32,
    pub lost: bool, // stopped answering
}

pub fn name(p: &std::path::Path) -> String {
    p.file_stem().map_or("?".into(), |s| s.to_string_lossy().into_owned())
}

fn play(map_seed: u64, exes: &[&PathBuf], logs: Option<(&PathBuf, usize)>) -> std::io::Result<Vec<Seat>> {
    let players = exes.len();
    let mut s = map_gen::generate(map_seed, players);
    let mut bots = Vec::new();
    for (p, exe) in exes.iter().enumerate() {
        let err = match logs {
            Some((dir, g)) => Some(std::fs::File::create(dir.join(format!("game{g}-seat{p}-{}.txt", name(exe))))?),
            None => None,
        };
        bots.push(Some(BotProcess::spawn(exe, err)?));
    }
    let mut seats = vec![Seat::default(); players];
    let mut death_turn = [usize::MAX; P];
    let mut no_box_since = None;
    for (p, bot) in bots.iter_mut().enumerate() {
        bot.as_mut().unwrap().send(&referee_io::init_line(p))?;
    }
    for turn in 0..MAX_TURNS {
        let text = referee_io::turn_text(&s, players);
        let sent = Instant::now();
        let mut acts = [0usize; P];
        for (p, bot) in bots.iter_mut().enumerate() {
            if let Some(b) = bot.as_mut().filter(|_| s.players[p].alive) {
                if b.send(&text).is_err() {
                    seats[p].lost = true;
                    *bot = None;
                }
            }
        }
        let (wait, limit) = if turn == 0 { (WAIT_FIRST, LIMIT_FIRST) } else { (WAIT, LIMIT) };
        for (p, bot) in bots.iter_mut().enumerate() {
            let Some(b) = bot.as_ref().filter(|_| s.players[p].alive) else { continue };
            match b.receive(sent, wait) {
                Reply::Line(line, took) => {
                    seats[p].late += (took > limit) as u32;
                    let wanted = referee_io::parse_command(&s, p, &line).unwrap_or(0);
                    acts[p] = referee_io::legalize(&s, p, wanted);
                }
                Reply::Timeout => seats[p].late += 1,
                Reply::Gone => {
                    seats[p].lost = true;
                    *bot = None;
                }
            }
        }
        let was_alive: [bool; P] = std::array::from_fn(|p| s.players[p].alive);
        s.explode();
        for p in 0..players {
            if was_alive[p] && !s.players[p].alive {
                death_turn[p] = turn;
                bots[p] = None;
            }
        }
        if s.alive_count() <= 1 {
            break;
        }
        s.act(acts);
        if !s.boxes.iter().any(|&b| b) {
            let since = *no_box_since.get_or_insert(turn + 1);
            if turn + 1 - since >= TURNS_AFTER_LAST_BOX {
                break;
            }
        }
    }
    let key = |p: usize| (death_turn[p], s.scored[p]);
    for p in 0..players {
        seats[p].rank = (0..players).filter(|&q| key(q) > key(p)).count();
        seats[p].died = death_turn[p] != usize::MAX;
    }
    Ok(seats)
}

/// Seat bots of game `g`: the candidate in seat g % players, the pool rotating in the others.
fn lineup(args: &Args, g: usize) -> (usize, Vec<&PathBuf>) {
    let me = g % args.players;
    let mut k = (g / args.players) * (args.players - 1);
    let exes = (0..args.players)
        .map(|p| {
            if p == me {
                &args.candidate
            } else {
                k += 1;
                &args.pool[(k - 1) % args.pool.len()]
            }
        })
        .collect();
    (me, exes)
}

fn parse_args() -> Result<Args, String> {
    let mut a = Args { candidate: PathBuf::new(), pool: Vec::new(), players: 2, games: 40, seed: 1, threads: 2, logs: None };
    let raw: Vec<String> = std::env::args().skip(1).collect();
    for pair in raw.chunks(2) {
        let [key, value] = pair else { return Err(format!("missing value for {}", pair[0])) };
        let bad = || format!("bad value for {key}: `{value}`");
        match key.as_str() {
            "--candidate" => a.candidate = value.into(),
            "--pool" => a.pool = value.split(',').filter(|s| !s.is_empty()).map(PathBuf::from).collect(),
            "--players" => a.players = value.parse().map_err(|_| bad())?,
            "--games" => a.games = value.parse().map_err(|_| bad())?,
            "--seed" => a.seed = value.parse().map_err(|_| bad())?,
            "--threads" => a.threads = value.parse().map_err(|_| bad())?,
            "--logs" => a.logs = Some(value.into()),
            _ => return Err(format!("unknown option {key}")),
        }
    }
    if !a.candidate.is_file() || a.pool.is_empty() || a.pool.iter().any(|p| !p.is_file()) {
        return Err("--candidate and --pool must name existing executables".into());
    }
    if !(2..=P).contains(&a.players) || a.threads == 0 {
        return Err("--players must be 2..=4 and --threads >= 1".into());
    }
    Ok(a)
}

fn main() {
    let args = parse_args().unwrap_or_else(|e| {
        eprintln!("gauntlet: {e}");
        std::process::exit(2);
    });
    if let Some(dir) = &args.logs {
        std::fs::create_dir_all(dir).unwrap_or_else(|e| panic!("--logs {}: {e}", dir.display()));
    }
    let started = Instant::now();
    let next = AtomicUsize::new(0);
    let results: Mutex<Vec<GameRecord>> = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..args.threads {
            scope.spawn(|| loop {
                let g = next.fetch_add(1, Ordering::Relaxed);
                if g >= args.games {
                    break;
                }
                let (me, exes) = lineup(&args, g);
                let map_seed = args.seed.wrapping_mul(1_000_003).wrapping_add((g / args.players) as u64);
                match play(map_seed, &exes, args.logs.as_ref().map(|d| (d, g))) {
                    Ok(seats) => results.lock().unwrap().push((me, exes.iter().map(|e| name(e)).collect(), seats)),
                    Err(e) => eprintln!("game {g}: {e}"),
                }
            });
        }
    });
    report::print(&args, &results.into_inner().unwrap(), started.elapsed());
}
