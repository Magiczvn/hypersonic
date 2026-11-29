//! `replay <log> json`: every round of a game as JSON, for `viewer/replay-viewer.html`.
//!
//! Frame t is the state the bots read on their t-th move (as `replay <log> t` prints it),
//! with the moves they then played; the last frame is the state after the last round.
//! A frame where bombs were placed also lists them, `"placed":[[owner,x,y,boxes,stolen]]`:
//! `timeline::bomb_worth`, the boxes the bomb adds for its owner once every bomb has gone off
//! (0 = worthless) and the boxes it takes from the others.

use crate::frame_json::{frame, quote};
use crate::game::{xy, P};
use crate::game_log::GameLog;
use crate::timeline::bomb_worth;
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

pub fn export(log: &GameLog, text: &str) -> String {
    let names: Vec<String> = names(text, log.players).iter().map(|n| quote(n)).collect();
    let mut frames = Vec::with_capacity(log.rounds.len() + 1);
    let mut s = log.start.clone();
    for round in &log.rounds {
        let acts: [usize; P] = std::array::from_fn(|p| action_of(&s, p, round[p]));
        let moves: Vec<String> = (0..log.players).map(|p| if s.players[p].alive { action_name(acts[p]) } else { String::new() }).collect();
        let mut f = frame(&s, log.players, Some(&moves));
        let before = s.clone();
        // A round: bombs at timer 1 go off, then everyone acts (as `rebuild` does).
        s.explode();
        let pre_act = s.clone();
        s.act(acts);
        // Bombs placed this round: on the cell the player stood on, which had no bomb yet.
        let placed: Vec<String> = (0..log.players)
            .filter(|&p| acts[p] >= 5 && pre_act.players[p].alive && !pre_act.bomb_at(pre_act.players[p].pos) && s.bomb_at(pre_act.players[p].pos))
            .map(|p| {
                let (x, y) = xy(pre_act.players[p].pos);
                let (boxes, stolen) = bomb_worth(&before, &s, acts, p);
                format!("[{p},{x},{y},{boxes},{stolen}]")
            })
            .collect();
        if !placed.is_empty() {
            f.pop(); // the closing brace
            let _ = write!(f, ",\"placed\":[{}]}}", placed.join(","));
        }
        frames.push(f);
    }
    frames.push(frame(&s, log.players, None));
    format!("{{\"me\":{},\"names\":[{}],\"frames\":[\n{}\n]}}\n", log.me, names.join(","), frames.join(",\n"))
}
