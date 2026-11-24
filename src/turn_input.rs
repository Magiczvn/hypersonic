//! Parses the referee's stdin into a `State`.

use crate::game::{idx, Bomb, State, H, P, W};

pub fn read_ints(line: &str) -> Vec<i32> {
    line.split_whitespace().filter_map(|t| t.parse().ok()).collect()
}

/// Reads one turn (grid rows, entity count, entities). `None` at end of input.
pub fn read_turn(lines: &mut impl Iterator<Item = String>) -> Option<State> {
    let mut s = State::empty();
    // Only players listed this turn are in the game.
    for p in &mut s.players {
        p.alive = false;
    }
    for y in 0..H {
        let row = lines.next()?;
        // '.' floor, 'X' wall, digit = box holding that item (0 = empty box).
        for (x, ch) in row.trim().bytes().enumerate() {
            let c = idx(x as i32, y) as usize;
            s.walls[c] = ch == b'X';
            if ch.is_ascii_digit() {
                s.boxes[c] = true;
                s.items[c] = ch - b'0';
            }
        }
    }
    let count: usize = lines.next()?.trim().parse().ok()?;
    for _ in 0..count {
        let e = read_ints(&lines.next()?);
        if e.len() < 6 {
            continue;
        }
        let (etype, owner, pos) = (e[0], e[1] as usize, idx(e[2], e[3]));
        match etype {
            0 if owner < P => {
                let p = &mut s.players[owner];
                p.alive = true;
                p.pos = pos;
                p.bombs_left = e[4] as u8;
                p.range = e[5] as u8;
            }
            1 => s.bombs.push(Bomb { pos, owner: owner as u8, timer: e[4] as u8, range: e[5] as u8 }),
            2 => s.items[pos as usize] = e[4] as u8,
            _ => {}
        }
    }
    Some(s)
}

/// The grid back as input-style rows (`.`, `X`, box digits) for debug dumps.
pub fn grid_rows(s: &State) -> Vec<String> {
    (0..H)
        .map(|y| {
            (0..W)
                .map(|x| {
                    let c = idx(x, y) as usize;
                    match (s.walls[c], s.boxes[c]) {
                        (true, _) => 'X',
                        (_, true) => (b'0' + s.items[c]) as char,
                        _ => '.',
                    }
                })
                .collect()
        })
        .collect()
}
