//! Positional potential used at search leaves: how good is a player's spot
//! for bombing boxes soon? (The old greedy bot's scoring, as a function.)

use crate::game::{neighbor, State, N};

/// max over reachable cells of `boxes_hit / (distance + 2)` for player `p`.
/// Counts every box, so call it after pending bombs are resolved.
pub fn bombing_potential(s: &State, p: usize) -> f32 {
    let start = s.players[p].pos;
    let range = s.players[p].range;
    let mut dist = [u8::MAX; N];
    let mut queue = [0u8; N];
    let (mut head, mut tail) = (0, 1);
    queue[0] = start;
    dist[start as usize] = 0;
    let mut best = 0.0f32;
    while head < tail {
        let c = queue[head];
        head += 1;
        let d = dist[c as usize];
        let mut boxes = 0;
        s.for_blast(c, range, |h| boxes += s.boxes[h as usize] as i32);
        best = best.max(boxes as f32 / (d as f32 + 2.0));
        for dir in 1..5 {
            if let Some(n) = neighbor(c, dir) {
                if dist[n as usize] == u8::MAX && s.walkable(n) {
                    dist[n as usize] = d + 1;
                    queue[tail] = n;
                    tail += 1;
                }
            }
        }
    }
    best
}

