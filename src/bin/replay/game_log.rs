//! Reads a CodinGame text game log (as saved by `scripts/codingame-cli.py`):
//! the first-turn `MAP` dump of our bot and the per-round referee summaries.

use crate::game::{idx, State, H, P, W};

/// What one player did in a round, read from the referee summary.
#[derive(Clone, Copy, Default, Debug)]
pub struct Move {
    pub bomb: bool,
    /// Cell after the round's move (`None` = did not move).
    pub to: Option<u8>,
}

pub struct GameLog {
    pub players: usize,
    /// Our player id (the agent marked `me`).
    pub me: usize,
    pub start: State,
    pub rounds: Vec<[Move; P]>,
}

fn parse_xy(text: &str) -> Option<(i32, i32)> {
    let (x, y) = text.trim().split_once(',')?;
    Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
}

/// Start state from `MAP row/row/... players=[(x, y), ...]`.
fn parse_map(line: &str) -> Result<State, String> {
    let rest = line.split_once("MAP ").ok_or("no MAP dump")?.1;
    let (rows, players) = rest.split_once(" players=").ok_or("MAP dump without players")?;
    let mut s = State::empty();
    for (y, row) in rows.split('/').enumerate().take(H as usize) {
        for (x, ch) in row.bytes().enumerate().take(W as usize) {
            let c = idx(x as i32, y as i32) as usize;
            s.walls[c] = ch == b'X';
            if ch.is_ascii_digit() {
                s.boxes[c] = true;
                s.items[c] = ch - b'0';
            }
        }
    }
    let spots: Vec<(i32, i32)> =
        players.trim_matches(|c| c == '[' || c == ']').split("), (").filter_map(|t| parse_xy(t.trim_matches(|c| c == '(' || c == ')'))).collect();
    for (p, pl) in s.players.iter_mut().enumerate() {
        pl.alive = p < spots.len();
        if let Some(&(x, y)) = spots.get(p) {
            pl.pos = idx(x, y);
        }
    }
    Ok(s)
}

/// Applies one summary event like `$1 places a bomb` or `$0 moves to 3,4`.
fn parse_event(text: &str, round: &mut [Move; P]) {
    let Some(rest) = text.trim().strip_prefix('$') else { return };
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    let Ok(p) = digits.parse::<usize>() else { return };
    if p >= P {
        return;
    }
    let what = rest[digits.len()..].trim();
    if what.starts_with("places a bomb") {
        round[p].bomb = true;
    } else if let Some((x, y)) = what.strip_prefix("moves to").and_then(parse_xy) {
        round[p].to = Some(idx(x, y));
    }
}

pub fn parse(text: &str) -> Result<GameLog, String> {
    let mut players = 0;
    let mut me = None;
    let mut start = None;
    let mut rounds: Vec<[Move; P]> = Vec::new();
    let mut last_agent: Option<usize> = None;
    let mut in_summary = false;
    for line in text.lines() {
        let t = line.trim();
        if let Some(agent) = t.strip_prefix("frame ").and_then(|r| r.split_once(" agent ")).and_then(|(_, a)| a.trim().parse::<usize>().ok()) {
            // A new round starts when the agent index does not increase.
            if last_agent.is_none_or(|l| agent <= l) {
                rounds.push([Move::default(); P]);
            }
            last_agent = Some(agent);
            in_summary = false;
            continue;
        }
        if line.starts_with("  ") && t.chars().next().is_some_and(|c| c.is_ascii_digit()) && t.contains(" (") && start.is_none() {
            players += 1; // agent list: "  0 name (me, agent_id -1)"
            if t.contains("(me") {
                me = t.split_whitespace().next().and_then(|d| d.parse().ok());
            }
            continue;
        }
        if t.starts_with("stderr: MAP ") && start.is_none() {
            start = Some(parse_map(t)?);
        }
        if let Some(ev) = t.strip_prefix("summary:") {
            in_summary = true;
            if let Some(r) = rounds.last_mut() {
                parse_event(ev, r);
            }
        } else if in_summary && t.starts_with('$') {
            if let Some(r) = rounds.last_mut() {
                parse_event(t, r);
            }
        } else {
            in_summary = false;
        }
    }
    let start = start.ok_or("no MAP dump in the log (only test games have our stderr)")?;
    Ok(GameLog { players, me: me.ok_or("no agent marked (me")?, start, rounds })
}
