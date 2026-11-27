//! Rebuilds a CodinGame game from its text log with the exact simulator and shows
//! what the search thinks at a given turn.
//!
//! cargo run --release --bin replay -- logs/928445002.log 38 [--iters 20000] [--seed 1] [--cfg death=30]
//! cargo run --release --bin replay -- logs/928445002.log timeline
//!
//! Turn t is the state our bot read on its t-th move (0-based; frame 2t+1 in a
//! 2-player log). Needs a test-game log: only those carry our first-turn MAP dump.

#![allow(dead_code)]

#[path = "../../bitboard.rs"]
mod bitboard;
#[path = "../../game.rs"]
mod game;
mod game_log;
#[path = "../../heuristic.rs"]
mod heuristic;
#[path = "../../rollout.rs"]
mod rollout;
#[path = "../../search.rs"]
mod search;
#[path = "../../search_config.rs"]
mod search_config;
#[path = "../../search_tree.rs"]
mod search_tree;
#[path = "../../trap_check.rs"]
mod trap_check;

use bitboard::Bits;
use game::{idx, neighbor, xy, State, H, P, W};
use game_log::{GameLog, Move};
use search::{Budget, Search};
use search_config::Profiles;

const DIR_NAMES: [&str; 5] = ["stay", "right", "left", "down", "up"];

fn action_name(a: usize) -> String {
    format!("{}{}", DIR_NAMES[a % 5], if a >= 5 { "+bomb" } else { "" })
}

/// Action slot that turns the logged move of player `p` into a simulator action.
fn action_of(s: &State, p: usize, m: Move) -> usize {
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

/// `replay <log> timeline`: cumulative boxes, range, bomb capacity (free + on the map) and bombs placed per player
/// every 10 rounds, plus the round each player died, to see when we fell behind.
fn timeline(log: &GameLog) {
    let mut s = log.start.clone();
    let mut boxes = [0i32; P];
    let mut bombs_placed = [0u32; P];
    let mut died: [Option<usize>; P] = [None; P];
    let (mut fresh_boxes, mut zero_bombs) = ([0u32; P], [0u32; P]);
    // Most own bombs on the map at once, and rounds alive with every bomb out (capacity-bound).
    let (mut max_out, mut all_out, mut alive_rounds) = ([0usize; P], [0u32; P], [0u32; P]);
    // Bombs dropped next to a bomb (any owner / own), and inside a bomb's blast (they chain).
    let (mut next_to, mut next_to_own, mut chained) = ([0u32; P], [0u32; P], [0u32; P]);
    let row = |t: usize, s: &State, boxes: &[i32; P], placed: &[u32; P]| {
        let cols: Vec<String> = (0..log.players)
            .map(|p| {
                let pl = &s.players[p];
                let mark = if p == log.me { "*" } else { " " };
                let cap = pl.bombs_left as usize + s.bombs().iter().filter(|b| b.owner as usize == p).count();
                format!("{mark}{p}: {:>2} boxes r{} cap{} placed {:>2}", boxes[p], pl.range, cap, placed[p])
            })
            .collect();
        println!("{t:>3} | {}", cols.join(" | "));
    };
    for (t, round) in log.rounds.iter().enumerate() {
        if t % 10 == 0 {
            row(t, &s, &boxes, &bombs_placed);
        }
        // Bomb quality at placement: boxes in its blast that no bomb on the map already targets.
        let targeted = s.bombs().iter().fold(Bits::EMPTY, |a, b| a | s.blast(b.pos, b.range));
        for p in (0..log.players).filter(|&p| round[p].bomb) {
            let pl = &s.players[p];
            let fresh = s.blast(pl.pos, pl.range).iter().filter(|&c| s.boxes[c as usize] && !targeted.has(c)).count() as u32;
            fresh_boxes[p] += fresh;
            zero_bombs[p] += (fresh == 0) as u32;
            let near: Vec<_> = s.bombs().iter().filter(|b| (1..5).any(|d| neighbor(pl.pos, d) == Some(b.pos))).collect();
            next_to[p] += !near.is_empty() as u32;
            next_to_own[p] += near.iter().any(|b| b.owner as usize == p) as u32;
            chained[p] += targeted.has(pl.pos) as u32;
        }
        for p in (0..log.players).filter(|&p| s.players[p].alive) {
            let out = s.bombs().iter().filter(|b| b.owner as usize == p).count();
            max_out[p] = max_out[p].max(out);
            all_out[p] += (s.players[p].bombs_left == 0) as u32;
            alive_rounds[p] += 1;
        }
        let acts: [usize; P] = std::array::from_fn(|p| action_of(&s, p, round[p]));
        let gains = s.step(acts);
        for p in 0..log.players {
            boxes[p] += gains[p];
            bombs_placed[p] += round[p].bomb as u32;
            if !s.players[p].alive && died[p].is_none() && log.start.players[p].alive {
                died[p] = Some(t);
            }
        }
    }
    row(log.rounds.len(), &s, &boxes, &bombs_placed);
    for p in 0..log.players {
        let n = bombs_placed[p].max(1) as f32;
        println!(
"bombs {p}: placed {} | fresh boxes per bomb {:.2} | bombs with no fresh box {:.0}% | max on map {} | all bombs out {:.0}% of rounds | next to a bomb {:.0}% (own {:.0}%) | in a blast {:.0}%",
            bombs_placed[p],
            fresh_boxes[p] as f32 / n,
            100.0 * zero_bombs[p] as f32 / n,
            max_out[p],
            100.0 * all_out[p] as f32 / alive_rounds[p].max(1) as f32,
            100.0 * next_to[p] as f32 / n,
            100.0 * next_to_own[p] as f32 / n,
            100.0 * chained[p] as f32 / n
        );
    }
    let deaths: Vec<String> = (0..log.players).filter_map(|p| died[p].map(|t| format!("{p} at round {t}"))).collect();
    println!("deaths: {}", if deaths.is_empty() { "none".to_string() } else { deaths.join(", ") });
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

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let (Some(path), Some("timeline")) = (args.first(), args.get(1).map(String::as_str)) {
        let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("cannot read {path}: {e}"));
        timeline(&game_log::parse(&text).unwrap_or_else(|e| panic!("{path}: {e}")));
        return;
    }
    let (Some(path), Some(turn)) = (args.first(), args.get(1).and_then(|t| t.parse::<usize>().ok())) else {
        eprintln!("usage: replay <log> <turn> [--iters N] [--seed S] [--cfg key=value,...] | replay <log> timeline");
        std::process::exit(2);
    };
    let opt = |name: &str, default: u64| {
        args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok()).unwrap_or(default)
    };
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("cannot read {path}: {e}"));
    let log = game_log::parse(&text).unwrap_or_else(|e| panic!("{path}: {e}"));
    println!("{} players, me = {}, {} rounds in the log", log.players, log.me, log.rounds.len());
    let s = rebuild(&log, turn);
    println!("== turn {turn} (state before round {turn})");
    print_state(&s, log.players);
    if let Some(r) = log.rounds.get(turn) {
        let acts: Vec<String> = (0..log.players).map(|p| format!("{p}:{}", action_name(action_of(&s, p, r[p])))).collect();
        println!("actually played: {}", acts.join(" "));
    }
    let spec = args.iter().position(|a| a == "--cfg").and_then(|i| args.get(i + 1)).map_or("", String::as_str);
    let cfg = Profiles::parse(spec).unwrap_or_else(|e| panic!("--cfg: {e}"));
    let mut search = Search::new(opt("--seed", 1), cfg);
    let result = search.run(&s, log.me, Budget::Iterations(opt("--iters", 20_000) as u32));
    let mut stats: Vec<(usize, (u32, f32))> = search.root_stats(log.me).into_iter().enumerate().filter(|(_, (v, _))| *v > 0).collect();
    stats.sort_by_key(|&(_, (v, _))| std::cmp::Reverse(v));
    println!("search for me ({} iterations), visits and mean reward per action:", result.iterations);
    for (a, (v, mean)) in stats {
        println!("  {:<11} {v:>7} {mean:>8.3}", action_name(a));
    }
    let preds: Vec<String> = (0..log.players).filter(|&p| p != log.me).map(|p| format!("{p}:{}", action_name(result.actions[p]))).collect();
    println!("predicted opponents: {}", preds.join(" "));
    println!("our move: {}", action_name(result.actions[log.me]));
    let near = cfg.for_root(&s).trap_near;
    if near > 0 {
        let t0 = std::time::Instant::now();
        let mask = trap_check::trap_mask(&s, log.me, near);
        let names: Vec<String> = (0..game::ACTIONS).filter(|&a| mask & (1 << a) != 0).map(action_name).collect();
        println!("trap actions: {} ({} us)", names.join(" "), t0.elapsed().as_micros());
    }
}
