//! `replay <log> json`: every round of a game as JSON, for `viewer/replay-viewer.html`.
//!
//! Frame t is the state the bots read on their t-th move (as `replay <log> t` prints it),
//! with the moves they then played; the last frame is the state after the last round.

use crate::game::{xy, State, N, P};
use crate::game_log::GameLog;
use crate::{action_name, action_of};
use std::fmt::Write;

/// Nicknames from the log's `agents:` block (`  0 name (me, agent_id ...)`), by index.
fn names(text: &str, players: usize) -> Vec<String> {
    let mut out: Vec<String> = (0..players).map(|p| format!("player {p}")).collect();
    for line in text.lines().skip_while(|l| !l.starts_with("agents:")).skip(1).take_while(|l| l.starts_with("  ")) {
        let mut parts = line.split_whitespace();
        if let (Some(Ok(p)), Some(name)) = (parts.next().map(str::parse::<usize>), parts.next()) {
            if p < players {
                out[p] = name.to_string();
            }
        }
    }
    out
}

/// JSON string literal (nicknames may hold quotes or backslashes).
fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if (c as u32) < 0x20 => {}
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Cells as a string, one char per cell: `X` wall, `#` box, `r`/`b` box holding a range or
/// bomb item, `1`/`2` range or bomb item on the floor, `.` floor.
fn cells(s: &State) -> String {
    (0..N)
        .map(|c| match (s.walls[c], s.boxes[c], s.items[c]) {
            (true, ..) => 'X',
            (_, true, 1) => 'r',
            (_, true, 2) => 'b',
            (_, true, _) => '#',
            (_, _, 1) => '1',
            (_, _, 2) => '2',
            _ => '.',
        })
        .collect()
}

fn frame(s: &State, players: usize, moves: Option<Vec<String>>) -> String {
    let mut f = format!("{{\"cells\":\"{}\",\"players\":[", cells(s));
    for p in 0..players {
        let pl = &s.players[p];
        let (x, y) = xy(pl.pos);
        let sep = if p > 0 { "," } else { "" };
        let _ = write!(f, "{sep}[{x},{y},{},{},{},{}]", pl.alive as u8, pl.bombs_left, pl.range, s.scored[p]);
    }
    f.push_str("],\"bombs\":[");
    for (i, b) in s.bombs().iter().enumerate() {
        let (x, y) = xy(b.pos);
        let sep = if i > 0 { "," } else { "" };
        let _ = write!(f, "{sep}[{x},{y},{},{},{}]", b.owner, b.timer, b.range);
    }
    f.push(']');
    if let Some(m) = moves {
        let list: Vec<String> = m.iter().map(|a| quote(a)).collect();
        let _ = write!(f, ",\"moves\":[{}]", list.join(","));
    }
    f.push('}');
    f
}

pub fn export(log: &GameLog, text: &str) -> String {
    let names: Vec<String> = names(text, log.players).iter().map(|n| quote(n)).collect();
    let mut frames = Vec::with_capacity(log.rounds.len() + 1);
    let mut s = log.start.clone();
    for round in &log.rounds {
        let acts: [usize; P] = std::array::from_fn(|p| action_of(&s, p, round[p]));
        let moves = (0..log.players).map(|p| if s.players[p].alive { action_name(acts[p]) } else { String::new() }).collect();
        frames.push(frame(&s, log.players, Some(moves)));
        // A round: bombs at timer 1 go off, then everyone acts (as `rebuild` does).
        s.explode();
        s.act(acts);
    }
    frames.push(frame(&s, log.players, None));
    format!("{{\"me\":{},\"names\":[{}],\"frames\":[\n{}\n]}}\n", log.me, names.join(","), frames.join(",\n"))
}
