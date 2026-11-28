//! Positional potential used at search leaves: how good is a player's spot
//! for bombing boxes soon? (The old greedy bot's scoring, as a function.)

use crate::game::{neighbor, State, N, P};

/// Distance of unreachable cells.
pub const FAR: u8 = u8::MAX;

/// Walking distance from player `p` to every cell (`FAR` when unreachable).
pub fn distances(s: &State, p: usize) -> [u8; N] {
    let start = s.players[p].pos;
    let mut dist = [FAR; N];
    let mut queue = [0u8; N];
    let (mut head, mut tail) = (0, 1);
    queue[0] = start;
    dist[start as usize] = 0;
    while head < tail {
        let c = queue[head];
        head += 1;
        for dir in 1..5 {
            if let Some(n) = neighbor(c, dir) {
                if dist[n as usize] == FAR && s.walkable(n) {
                    dist[n as usize] = dist[c as usize] + 1;
                    queue[tail] = n;
                    tail += 1;
                }
            }
        }
    }
    dist
}

/// Per cell, the distance of the nearest living player other than `p`, from every
/// player's `dist` map.
pub fn rival_distances(s: &State, dist: &[[u8; N]; P], p: usize) -> [u8; N] {
    let mut rival = [FAR; N];
    for q in (0..P).filter(|&q| q != p && s.players[q].alive) {
        for c in 0..N {
            rival[c] = rival[c].min(dist[q][c]);
        }
    }
    rival
}

/// max over cells `p` reaches (`dist`) of `boxes_hit / (distance + 2)`, times `contest`
/// for a cell a rival reaches strictly sooner (`rival`, `None` = no discount).
/// Counts every box, so call it after pending bombs are resolved.
pub fn bombing_potential(s: &State, p: usize, dist: &[u8; N], rival: Option<(&[u8; N], f32)>) -> f32 {
    let range = s.players[p].range;
    let mut best = 0.0f32;
    for c in (0..N).filter(|&c| dist[c] != FAR) {
        let mut boxes = 0;
        s.for_blast(c as u8, range, |h| boxes += s.boxes[h as usize] as i32);
        if boxes == 0 {
            continue;
        }
        let mut value = boxes as f32 / (dist[c] as f32 + 2.0);
        if let Some((rival, contest)) = rival {
            if rival[c] < dist[c] {
                value *= contest;
            }
        }
        best = best.max(value);
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::idx;

    #[test]
    fn a_box_a_rival_reaches_first_is_worth_less() {
        let mut s = State::empty();
        for (p, pl) in s.players.iter_mut().enumerate() {
            pl.alive = p < 2;
            pl.range = 3;
        }
        s.players[0].pos = idx(0, 0);
        s.players[1].pos = idx(12, 0);
        s.boxes[idx(10, 0) as usize] = true;
        let dist: [[u8; N]; P] = std::array::from_fn(|p| distances(&s, p));
        let rival = rival_distances(&s, &dist, 0);
        let free = bombing_potential(&s, 0, &dist[0], None);
        assert_eq!(free, 1.0 / (8.0 + 2.0), "nearest spot hitting the box: (8, 0)");
        assert_eq!(bombing_potential(&s, 0, &dist[0], Some((&rival, 0.5))), free * 0.5);
        let near = rival_distances(&s, &dist, 1);
        let theirs = bombing_potential(&s, 1, &dist[1], None);
        assert_eq!(bombing_potential(&s, 1, &dist[1], Some((&near, 0.5))), theirs, "player 1 is first");
    }
}
