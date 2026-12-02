//! Hypersonic bot: Smitsimax search with opponent prediction.
//!
//! Source is split in modules; `scripts/bundle-rust.py` inlines them into the
//! single file CodinGame needs (`submission/hypersonic-bot.rs`).

#[allow(dead_code)] // planner wired into Search in phase 3 (plans/261202-1042-beam-search-prototype)
mod beam;
#[allow(dead_code)]
mod beam_config;
#[allow(dead_code)]
mod beam_eval;
#[allow(dead_code)]
mod beam_opponents;
mod bitboard;
mod escape;
mod game;
mod free_quadrant;
mod heuristic;
mod reward;
mod rng;
mod rollout;
mod rollout_targets;
mod search;
mod search_config;
mod search_profiles;
mod search_tree;
mod sync_check;
mod turn_diff;
mod turn_input;

use game::{neighbor, xy, State};
use search::{Budget, Search};
use search_profiles::Profiles;
use std::io::{self, BufRead, Write};
use std::time::{Duration, Instant};
use sync_check::SyncCheck;

/// The referee allows 1000 ms for the first turn.
const FIRST_TURN_MS: u64 = 900;
/// Kept well under 100 ms: CodinGame machines are noisy (85 ms timed out once, and
/// some Legend games still timed out at 80 ms).
/// 65: the speedup build (41833589) timed out twice in 21 games at 75 ms on a busy
/// evening, with the search itself stopping on time: the margin must cover I/O delays.
const TURN_MS: u64 = 65;

/// Short label of an action for the viewer message, e.g. `R+B` = bomb then go right.
fn label(a: usize) -> String {
    let dir = ["S", "R", "L", "D", "U"][a % 5];
    if a >= 5 { format!("{dir}+B") } else { dir.to_string() }
}

/// Referee command for action slot `a` of player `p`: target the adjacent cell.
fn command(s: &State, p: usize, a: usize) -> String {
    let pos = s.players[p].pos;
    let (x, y) = xy(neighbor(pos, a % 5).unwrap_or(pos));
    let verb = if a >= 5 { "BOMB" } else { "MOVE" };
    format!("{verb} {x} {y}")
}

fn main() {
    let stdin = io::stdin();
    let mut lines = stdin.lock().lines().map_while(Result::ok);
    let Some(init) = lines.next() else { return };
    let my_id = turn_input::read_ints(&init).get(2).copied().unwrap_or(0) as usize;
    let profiles = Profiles::default();
    let mut search = Search::new(0x9E37_79B9_7F4A_7C15, profiles);
    search.set_me(my_id);
    let mut sync = SyncCheck::new(my_id);
    let mut out = io::stdout();
    let mut turn = 0usize;

    while let Some(mut state) = turn_input::read_turn(&mut lines) {
        let start = Instant::now();
        let deadline = start + Duration::from_millis(if turn == 0 { FIRST_TURN_MS } else { TURN_MS });
        if turn == 0 {
            // First turn: dump the map and player spots (used to model maps in the arena).
            let spots: Vec<_> = state.players.iter().filter(|p| p.alive).map(|p| xy(p.pos)).collect();
            eprintln!("MAP {} players={spots:?}", turn_input::grid_rows(&state).join("/"));
        }
        sync.observe(&state);
        state.scored = sync.scored; // not in the input
        let res = search.run(&state, Budget::Until(deadline));
        let mine = res.actions[my_id];
        turn += 1;
        // Predicted move of each living opponent, e.g. `P:1R+B,2S`.
        let predictions: Vec<String> = (0..game::P)
            .filter(|&p| p != my_id && state.players[p].alive)
            .map(|p| format!("{p}{}", label(res.actions[p])))
            .collect();
        eprintln!(
            "iters={} ms={} pred_hits={}/{} desyncs={}",
            res.iterations,
            start.elapsed().as_millis(),
            sync.hits,
            sync.predictions,
            sync.desyncs
        );
        writeln!(out, "{} P:{}", command(&state, my_id, mine), predictions.join(",")).unwrap();
        out.flush().unwrap();
        sync.record(state, mine, res.actions);
    }
}
