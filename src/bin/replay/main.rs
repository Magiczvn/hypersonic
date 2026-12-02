//! Rebuilds a CodinGame game from its text log with the exact simulator and shows
//! what the search thinks at a given turn.
//!
//! cargo run --release --bin replay -- logs/928445002.log 38 [--iters 20000] [--seed 1] [--cfg death=30]
//! cargo run --release --bin replay -- logs/928445002.log timeline
//! cargo run --release --bin replay -- logs/928445002.log json > replay.json   (viewer/replay-viewer.html)
//!
//! Turn t is the state our bot read on its t-th move (0-based; frame 2t+1 in a
//! 2-player log). Needs a test-game log: only those carry our first-turn MAP dump.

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
#[path = "../../frame_json.rs"]
mod frame_json;
#[path = "../../game.rs"]
mod game;
mod game_log;
#[path = "../../free_quadrant.rs"]
mod free_quadrant;
#[path = "../../heuristic.rs"]
mod heuristic;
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
mod doom;
mod export_json;
mod predict;
mod predict_report;
mod speed;
mod timeline;

use game::{idx, neighbor, xy, State, H, P, W};
use game_log::{GameLog, Move};
use search::{Budget, Search};
use search_profiles::Profiles;

use frame_json::action_name;

/// Action slot that turns the logged move of player `p` into a simulator action.
pub fn action_of(s: &State, p: usize, m: Move) -> usize {
    let dir = m.to.and_then(|to| (1..5).find(|&d| neighbor(s.players[p].pos, d) == Some(to))).unwrap_or(0);
    dir + if m.bomb { 5 } else { 0 }
}

/// Plays the first `turns` rounds of the log. Warns when the simulator disagrees.
fn rebuild(log: &GameLog, turns: usize) -> State {
    let mut s = log.start.clone();
    for (t, round) in log.rounds.iter().take(turns).enumerate() {
        let acts: [usize; P] = std::array::from_fn(|p| action_of(&s, p, round[p]));
        s.explode();
        s.act(acts);
        for (p, m) in round.iter().enumerate() {
            if let Some(to) = m.to.filter(|_| s.players[p].alive) {
                if s.players[p].pos != to {
                    eprintln!("warning: turn {t}: player {p} at {:?}, log says {:?}", xy(s.players[p].pos), xy(to));
                }
            }
        }
    }
    s
}

fn print_state(s: &State, players: usize) {
    println!("   {}", (0..W).map(|x| (x % 10).to_string()).collect::<String>());
    for y in 0..H {
        let row: String = (0..W)
            .map(|x| {
                let c = idx(x, y);
                let ci = c as usize;
                if let Some(p) = (0..players).find(|&p| s.players[p].alive && s.players[p].pos == c) {
                    return char::from(b'A' + p as u8);
                }
                match (s.walls[ci], s.boxes[ci], s.bomb_at(c), s.items[ci]) {
                    (true, ..) => 'X',
                    (_, true, ..) => '#',
                    (_, _, true, _) => 'o',
                    (_, _, _, 1) => 'r',
                    (_, _, _, 2) => 'b',
                    _ => '.',
                }
            })
            .collect();
        println!("{y:2} {row}");
    }
    println!("players (A = id 0, B = id 1, ...; # box, o bomb, r/b range/bomb item):");
    for (p, pl) in s.players.iter().enumerate().take(players) {
        println!("  {p}: pos {:?} alive {} bombs_left {} range {}", xy(pl.pos), pl.alive, pl.bombs_left, pl.range);
    }
    for b in s.bombs() {
        println!("  bomb {:?} owner {} timer {} range {}", xy(b.pos), b.owner, b.timer, b.range);
    }
}

/// `replay <dir|log> predict [--every N] [--iters N] [--seed S] [--threads T] [--cfg spec]`.
fn run_predict(path: &str, args: &[String]) {
    let opt = |name: &str, default: u64| {
        args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok()).unwrap_or(default)
    };
    let spec = args.iter().position(|a| a == "--cfg").and_then(|i| args.get(i + 1)).map_or("", String::as_str);
    let profiles = Profiles::parse(spec).unwrap_or_else(|e| panic!("--cfg: {e}"));
    let dir = std::path::Path::new(path);
    let mut files: Vec<std::path::PathBuf> = if dir.is_dir() {
        std::fs::read_dir(dir).unwrap_or_else(|e| panic!("cannot read {path}: {e}")).filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|x| x == "log")).collect()
    } else {
        vec![dir.to_path_buf()]
    };
    files.sort();
    let mut logs = Vec::new();
    for file in &files {
        let parsed = std::fs::read_to_string(file).map_err(|e| e.to_string()).and_then(|text| {
            let game = text.strip_prefix("game ").and_then(|r| r.split_whitespace().next()).and_then(|g| g.parse().ok()).unwrap_or(0);
            game_log::parse(&text).map(|log| (game, log))
        });
        match parsed {
            Ok(entry) => logs.push(entry),
            Err(e) => eprintln!("skipped {}: {e}", file.display()),
        }
    }
    let options = predict::Options { every: opt("--every", 3) as usize, iters: opt("--iters", 8_000) as u32, seed: opt("--seed", 1), threads: opt("--threads", 4) as usize, profiles };
    predict::predict(&logs, &options);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let (Some(path), Some("predict")) = (args.first(), args.get(1).map(String::as_str)) {
        return run_predict(path, &args[2..]);
    }
    if let (Some(path), Some(mode @ ("timeline" | "doom" | "json"))) = (args.first(), args.get(1).map(String::as_str)) {
        let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("cannot read {path}: {e}"));
        let log = game_log::parse(&text).unwrap_or_else(|e| panic!("{path}: {e}"));
        match mode {
            "timeline" => timeline::timeline(&log),
            "doom" => doom::doom(&log),
            _ => print!("{}", export_json::export(&log, &text)),
        }
        return;
    }
    let (Some(path), Some(turn)) = (args.first(), args.get(1).and_then(|t| t.parse::<usize>().ok())) else {
        eprintln!("usage: replay <log> <turn> [--iters N] [--seed S] [--cfg key=value,...] | replay <log> timeline|doom|json | replay <dir|log> predict [--every N] [--iters N] [--seed S] [--threads T] [--cfg ...]");
        std::process::exit(2);
    };
    let opt = |name: &str, default: u64| {
        args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok()).unwrap_or(default)
    };
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("cannot read {path}: {e}"));
    let log = game_log::parse(&text).unwrap_or_else(|e| panic!("{path}: {e}"));
    println!("{} players, me = {}, {} rounds in the log", log.players, log.me, log.rounds.len());
    let s = rebuild(&log, turn);
    if args.iter().any(|a| a == "--speed") {
        let spec = args.iter().position(|a| a == "--cfg").and_then(|i| args.get(i + 1)).map_or("", String::as_str);
        let profiles = Profiles::parse(spec).unwrap_or_else(|e| panic!("--cfg: {e}"));
        let boxes = s.boxes.iter().filter(|&&b| b).count();
        println!("turn {turn}: {} alive, {boxes} boxes", s.alive_count());
        return speed::speed(&s, log.me, profiles, opt("--ms", 500), opt("--width", 500) as usize);
    }
    println!("== turn {turn} (state before round {turn})");
    print_state(&s, log.players);
    if let Some(r) = log.rounds.get(turn) {
        let acts: Vec<String> = (0..log.players).map(|p| format!("{p}:{}", action_name(action_of(&s, p, r[p])))).collect();
        println!("actually played: {}", acts.join(" "));
    }
    let spec = args.iter().position(|a| a == "--cfg").and_then(|i| args.get(i + 1)).map_or("", String::as_str);
    let cfg = Profiles::parse(spec).unwrap_or_else(|e| panic!("--cfg: {e}"));
    let mut search = Search::new(opt("--seed", 1), cfg);
    search.set_me(log.me);
    // `--force up+bomb` (feature `breakdown`): our root plays only that action, if legal.
    #[cfg(feature = "breakdown")]
    if let Some(name) = args.iter().position(|a| a == "--force").and_then(|i| args.get(i + 1)) {
        let a = (0..game::ACTIONS).find(|&a| action_name(a) == *name).unwrap_or_else(|| panic!("--force: unknown action {name}"));
        search.force_root(Some(a));
    }
    // `--ms N`: wall-clock budget instead of a fixed iteration count (speed measurements).
    let budget = match opt("--ms", 0) {
        0 => Budget::Iterations(opt("--iters", 20_000) as u32),
        ms => Budget::Until(std::time::Instant::now() + std::time::Duration::from_millis(ms)),
    };
    let result = search.run(&s, budget);
    let mut stats: Vec<(usize, (u32, f32))> = search.root_stats(log.me).into_iter().enumerate().filter(|(_, (v, _))| *v > 0).collect();
    stats.sort_by_key(|&(_, (v, _))| std::cmp::Reverse(v));
    println!("search for me ({} iterations), visits and mean reward per action:", result.iterations);
    #[cfg(feature = "profile")]
    print!("{}", search::probe::report());
    for (a, (v, mean)) in stats {
        println!("  {:<11} {v:>7} {mean:>8.3}", action_name(a));
    }
    #[cfg(feature = "breakdown")]
    {
        println!("mean reward by source (all iterations of our first action):");
        println!("  {:<11} {}", "", reward::PARTS.map(|n| format!("{n:>9}")).join(""));
        for (a, parts) in search.reward_parts().iter().enumerate() {
            if let Some(parts) = parts {
                println!("  {:<11} {}", action_name(a), parts.map(|v| format!("{v:>9.4}")).join(""));
            }
        }
    }
    let preds: Vec<String> = (0..log.players).filter(|&p| p != log.me).map(|p| format!("{p}:{}", action_name(result.actions[p]))).collect();
    println!("predicted opponents: {}", preds.join(" "));
    println!("our move: {}", action_name(result.actions[log.me]));
}
