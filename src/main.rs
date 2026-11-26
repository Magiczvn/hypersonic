//! Hypersonic bot: Smitsimax search with opponent prediction.
//!
//! Source is split in modules; `scripts/bundle-rust.py` inlines them into the
//! single file CodinGame needs (`submission/hypersonic-bot.rs`).

mod bitboard;
mod game;
mod heuristic;
mod rollout;
mod search;
mod search_config;
mod search_tree;
mod sync_check;
mod turn_input;

use game::{neighbor, xy, State};
use search::{Budget, Search};
use search_config::SearchConfig;
use std::io::{self, BufRead, Write};
use std::time::{Duration, Instant};
use sync_check::SyncCheck;

const FIRST_TURN_MS: u64 = 900;
/// Kept well under 100 ms: CodinGame machines are noisy (85 ms timed out once).
const TURN_MS: u64 = 70;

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
    let mut search = Search::new(0x9E37_79B9_7F4A_7C15, SearchConfig::default());
    let mut sync = SyncCheck::new(my_id);
    let mut out = io::stdout();
    let mut budget = Duration::from_millis(FIRST_TURN_MS);

    while let Some(mut state) = turn_input::read_turn(&mut lines) {
        let start = Instant::now();
        if budget.as_millis() == FIRST_TURN_MS as u128 {
            // First turn: dump the map and player spots (used to model maps in the arena).
            let spots: Vec<_> = state.players.iter().filter(|p| p.alive).map(|p| xy(p.pos)).collect();
            eprintln!("MAP {} players={spots:?}", turn_input::grid_rows(&state).join("/"));
        }
        sync.observe(&state);
        state.scored = sync.scored; // not in the input
        if let Some(acts) = sync.last_actions {
            search.advance(acts);
        }
        let res = search.run(&state, my_id, Budget::Until(start + budget));
        budget = Duration::from_millis(TURN_MS);
        let mine = res.actions[my_id];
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
