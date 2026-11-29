//! The referee side of the Hypersonic protocol: `State` to the bots' input text, and their
//! `MOVE x y` / `BOMB x y` commands back to action slots. Inverse of `turn_input.rs`.

use crate::game::{idx, neighbor, xy, State, H, W};
use crate::turn_input::grid_rows;
use std::fmt::Write;

/// First line a bot reads: grid size and its player id.
pub fn init_line(id: usize) -> String {
    format!("{W} {H} {id}\n")
}

/// One turn of input: grid rows (box digits = item inside), entity count, entities
/// (`0 owner x y bombs_left range`, `1 owner x y timer range`, `2 0 x y item 0`).
pub fn turn_text(s: &State, players: usize) -> String {
    let mut entities = Vec::new();
    for p in (0..players).filter(|&p| s.players[p].alive) {
        let pl = &s.players[p];
        let (x, y) = xy(pl.pos);
        entities.push(format!("0 {p} {x} {y} {} {}", pl.bombs_left, pl.range));
    }
    for b in s.bombs() {
        let (x, y) = xy(b.pos);
        entities.push(format!("1 {} {x} {y} {} {}", b.owner, b.timer, b.range));
    }
    for y in 0..H {
        for x in 0..W {
            let c = idx(x, y) as usize;
            if !s.boxes[c] && s.items[c] != 0 {
                entities.push(format!("2 0 {x} {y} {} 0", s.items[c]));
            }
        }
    }
    let mut out = String::new();
    for row in grid_rows(s) {
        let _ = writeln!(out, "{row}");
    }
    let _ = writeln!(out, "{}", entities.len());
    for e in entities {
        let _ = writeln!(out, "{e}");
    }
    out
}

/// Action slot of a command line (anything after `x y` is the bot's message). Targets other
/// than the player's cell or a neighbor (our bots never send them) count as staying.
pub fn parse_command(s: &State, p: usize, line: &str) -> Option<usize> {
    let mut words = line.split_whitespace();
    let bomb = match words.next()? {
        "MOVE" => 0,
        "BOMB" => 5,
        _ => return None,
    };
    let x: i32 = words.next()?.parse().ok()?;
    let y: i32 = words.next()?.parse().ok()?;
    if !(0..W).contains(&x) || !(0..H).contains(&y) {
        return None;
    }
    let target = idx(x, y);
    let dir = (1..5).find(|&d| neighbor(s.players[p].pos, d) == Some(target)).unwrap_or(0);
    Some(dir + bomb)
}

/// `wanted`, or what the referee does instead: a bomb that cannot be placed is dropped,
/// a blocked move stays in place.
pub fn legalize(s: &State, p: usize, wanted: usize) -> usize {
    let mask = s.legal_mask(p);
    [wanted, if wanted >= 5 { 5 } else { 0 }, wanted % 5, 0].into_iter().find(|&a| mask & (1 << a) != 0).unwrap_or(0)
}
