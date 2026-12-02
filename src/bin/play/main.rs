//! Interactive game against the bot, for `viewer/play.html` (run by scripts/play_session.py).
//! One command per stdin line, one JSON answer per stdout line:
//!
//!   new <seed> <players 2..=4> <ms per bot move>
//!     -> {"names":[..],"me":0,"frame":{..},"over":false}
//!   step <action 0..=9>   (game::ACTIONS: 0 stay, 1 right, 2 left, 3 down, 4 up, +5 bomb first)
//!     -> {"moves":[..],"frame":{..},"turn":t,"over":bool,"places":[..]}
//!   undo                  takes back the last turn
//!     -> {"frame":{..},"turn":t,"over":false,"places":[..]}
//!   error -> {"error":"..."}
//!
//! Seat 0 is the human. A move into a wall drops the move (the bomb, if any, is kept); a bomb
//! that cannot be placed is dropped. Rounds and the end of the game follow the arena
//! (`bin/arena/match_runner.rs`): ranking by elimination turn, then boxes.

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
#[path = "../../free_quadrant.rs"]
mod free_quadrant;
#[path = "../../heuristic.rs"]
mod heuristic;
#[path = "../arena/map_gen.rs"]
mod map_gen;
#[path = "../../reward.rs"]
mod reward;
#[path = "../../rng.rs"]
mod rng;
#[path = "../../rollout.rs"]
mod rollout;
#[path = "../../rollout_targets.rs"]
mod rollout_targets;
#[path = "../../search.rs"]
mod search;
#[path = "../../search_config.rs"]
mod search_config;
#[path = "../../search_profiles.rs"]
mod search_profiles;
#[path = "../../search_tree.rs"]
mod search_tree;
#[path = "../../turn_diff.rs"]
mod turn_diff;

use frame_json::{action_name, frame, quote};
use game::{State, ACTIONS, P};
use search::{Budget, Search};
use search_profiles::Profiles;
use std::io::{BufRead, Write};
use std::time::{Duration, Instant};

const HUMAN: usize = 0;
const MAX_TURNS: usize = 200;
const TURNS_AFTER_LAST_BOX: usize = 20;
const MAX_MS: u64 = 2_000;

/// What a turn changes, saved before it for `undo`.
#[derive(Clone)]
struct Snapshot {
    s: State,
    turn: usize,
    death_turn: [usize; P],
    no_box_since: Option<usize>,
}

struct Session {
    s: State,
    history: Vec<Snapshot>,
    players: usize,
    ms: u64,
    bots: Vec<Search>,
    turn: usize,
    /// Turn of elimination; survivors keep usize::MAX.
    death_turn: [usize; P],
    no_box_since: Option<usize>,
    over: bool,
}

impl Session {
    fn new(seed: u64, players: usize, ms: u64) -> Session {
        let bots = (0..players)
            .map(|p| {
                let mut search = Search::new(seed ^ (p as u64 + 1).wrapping_mul(0xA24B_AED4_963E_E407), Profiles::default());
                search.set_me(p);
                search
            })
            .collect();
        let s = map_gen::generate(seed, players);
        Session { s, history: Vec::new(), players, ms, bots, turn: 0, death_turn: [usize::MAX; P], no_box_since: None, over: false }
    }

    fn names(&self) -> Vec<String> {
        (0..self.players).map(|p| if p == HUMAN { "You".to_string() } else { format!("bot {p}") }).collect()
    }

    /// `wanted`, or the closest legal action: keep the bomb without the move, keep the move
    /// without the bomb, else stay.
    fn legal_human_action(&self, wanted: usize) -> usize {
        let mask = self.s.legal_mask(HUMAN);
        let legal = |a: usize| mask & (1 << a) != 0;
        [wanted, if wanted >= 5 { 5 } else { 0 }, wanted % 5, 0].into_iter().find(|&a| legal(a)).unwrap_or(0)
    }

    fn step(&mut self, wanted: usize) -> Result<String, String> {
        if self.over {
            return Err("the game is over".into());
        }
        self.history.push(Snapshot { s: self.s.clone(), turn: self.turn, death_turn: self.death_turn, no_box_since: self.no_box_since });
        let mut acts = [0usize; P];
        acts[HUMAN] = self.legal_human_action(wanted);
        for p in (0..self.players).filter(|&p| p != HUMAN && self.s.players[p].alive) {
            let deadline = Instant::now() + Duration::from_millis(self.ms);
            acts[p] = self.bots[p].run(&self.s, Budget::Until(deadline)).actions[p];
        }
        let moves: Vec<String> =
            (0..self.players).map(|p| if self.s.players[p].alive { action_name(acts[p]) } else { String::new() }).collect();
        let was_alive: [bool; P] = std::array::from_fn(|p| self.s.players[p].alive);
        self.s.explode();
        for p in 0..self.players {
            if was_alive[p] && !self.s.players[p].alive {
                self.death_turn[p] = self.turn;
            }
        }
        self.turn += 1;
        if self.s.alive_count() <= 1 {
            self.over = true;
        } else {
            self.s.act(acts);
            if !self.s.boxes.iter().any(|&b| b) {
                let since = *self.no_box_since.get_or_insert(self.turn);
                self.over = self.turn - since >= TURNS_AFTER_LAST_BOX;
            }
            self.over |= self.turn >= MAX_TURNS;
        }
        let names: Vec<String> = moves.iter().map(|m| quote(m)).collect();
        Ok(format!(
            "{{\"moves\":[{}],\"frame\":{},\"turn\":{},\"over\":{},\"places\":{}}}",
            names.join(","),
            frame(&self.s, self.players, None),
            self.turn,
            self.over,
            self.places()
        ))
    }

    /// Back to the state before the last `step` (the bots' searches keep their random state).
    fn undo(&mut self) -> Result<String, String> {
        let snap = self.history.pop().ok_or("nothing to undo")?;
        self.s = snap.s;
        self.turn = snap.turn;
        self.death_turn = snap.death_turn;
        self.no_box_since = snap.no_box_since;
        self.over = false;
        Ok(format!("{{\"frame\":{},\"turn\":{},\"over\":false,\"places\":{}}}", frame(&self.s, self.players, None), self.turn, self.places()))
    }

    /// Place per seat (1 = best; ties share it), from elimination turn then boxes.
    fn places(&self) -> String {
        let key = |p: usize| (self.death_turn[p], self.s.scored[p]);
        let places: Vec<String> = (0..self.players).map(|p| (1 + (0..self.players).filter(|&q| key(q) > key(p)).count()).to_string()).collect();
        format!("[{}]", places.join(","))
    }
}

fn parse<T: std::str::FromStr>(word: Option<&str>, what: &str) -> Result<T, String> {
    word.and_then(|w| w.parse().ok()).ok_or(format!("bad or missing {what}"))
}

fn handle(line: &str, session: &mut Option<Session>) -> Result<String, String> {
    let mut words = line.split_whitespace();
    match words.next() {
        Some("new") => {
            let seed: u64 = parse(words.next(), "seed")?;
            let players: usize = parse(words.next(), "players")?;
            let ms: u64 = parse(words.next(), "ms")?;
            if !(2..=P).contains(&players) || !(1..=MAX_MS).contains(&ms) {
                return Err(format!("players must be 2..={P} and ms 1..={MAX_MS}"));
            }
            let game = Session::new(seed, players, ms);
            let names: Vec<String> = game.names().iter().map(|n| quote(n)).collect();
            let answer = format!("{{\"names\":[{}],\"me\":{HUMAN},\"frame\":{},\"over\":false}}", names.join(","), frame(&game.s, players, None));
            *session = Some(game);
            Ok(answer)
        }
        Some("step") => {
            let a: usize = parse(words.next(), "action")?;
            if a >= ACTIONS {
                return Err(format!("action must be 0..{ACTIONS}"));
            }
            session.as_mut().ok_or("no game: send `new` first")?.step(a)
        }
        Some("undo") => session.as_mut().ok_or("no game: send `new` first")?.undo(),
        _ => Err("commands: `new <seed> <players> <ms>`, `step <action>`, `undo`".into()),
    }
}

fn main() {
    let mut session = None;
    let stdout = std::io::stdout();
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        // Some shells start piped input with a byte order mark.
        let line = line.trim_start_matches('\u{feff}').trim();
        if line.is_empty() {
            continue;
        }
        let answer = handle(line, &mut session).unwrap_or_else(|e| format!("{{\"error\":{}}}", quote(&e)));
        let mut out = stdout.lock();
        if writeln!(out, "{answer}").and_then(|_| out.flush()).is_err() {
            break;
        }
    }
}
