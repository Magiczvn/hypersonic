//! One game state as a JSON frame of `viewer/` (shared by `replay <log> json` and `play`):
//! `{"cells":"..","players":[[x,y,alive,bombs_left,range,boxes],..],"bombs":[[x,y,owner,timer,range],..]}`
//! plus `"moves":[..]` when the moves played from that state are known.

use crate::game::{xy, State, N};
use std::fmt::Write;

const DIR_NAMES: [&str; 5] = ["stay", "right", "left", "down", "up"];

/// Name of action slot `a` (`game::ACTIONS`): "up", "left+bomb", ...
pub fn action_name(a: usize) -> String {
    format!("{}{}", DIR_NAMES[a % 5], if a >= 5 { "+bomb" } else { "" })
}

/// JSON string literal (nicknames may hold quotes or backslashes).
pub fn quote(s: &str) -> String {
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

pub fn frame(s: &State, players: usize, moves: Option<&[String]>) -> String {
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
