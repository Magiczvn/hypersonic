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

/// Leaf options of `bombing_potential` beyond the player's own distances.
#[derive(Clone, Copy)]
pub struct Spots<'a> {
    /// Rival distances and the factor on a spot a rival reaches strictly sooner.
    pub rival: Option<(&'a [u8; N], f32)>,
    /// Spots counted (at least 1): with several bombs, more than one spot can be bombed soon.
    pub count: usize,
    /// Passed to `later_spot_weight` for spots after the first.
    pub decay: f32,
}

impl Spots<'_> {
    /// The single best spot, no rival discount.
    #[allow(dead_code)] // used by tests
    pub const ONE: Spots<'static> = Spots { rival: None, count: 1, decay: 1.0 };
}

/// Sum over up to `opt.count` spots, picked greedily, of `boxes_hit / (distance + 2)`
/// (times the rival factor for a spot a rival reaches first, times `later_spot_weight`),
/// where a box already hit by an earlier pick no longer counts. With `count` 1 this is
/// the max over reachable cells. Counts every box, so call it after pending bombs are resolved.
pub fn bombing_potential(s: &State, p: usize, dist: &[u8; N], opt: Spots) -> f32 {
    let range = s.players[p].range;
    let mut used = [false; N];
    let mut total = 0.0f32;
    for k in 0..opt.count.max(1) {
        let mut best: Option<(f32, u8)> = None;
        for c in (0..N).filter(|&c| dist[c] != FAR) {
            let mut boxes = 0;
            s.for_blast(c as u8, range, |h| boxes += (s.boxes[h as usize] && !used[h as usize]) as i32);
            if boxes == 0 {
                continue;
            }
            let mut value = boxes as f32 / (dist[c] as f32 + 2.0);
            if let Some((rival, contest)) = opt.rival {
                if rival[c] < dist[c] {
                    value *= contest;
                }
            }
            #[allow(clippy::unnecessary_map_or)] // `Option::is_none_or` is too new for CodinGame's rustc
            let better = best.map_or(true, |(v, _)| value > v);
            if better {
                best = Some((value, c as u8));
            }
        }
        let Some((value, c)) = best else { break };
        total += value * if k == 0 { 1.0 } else { later_spot_weight(k, opt.decay) };
        s.for_blast(c, range, |h| used[h as usize] = true);
    }
    total
}

/// Weight of the `k`-th spot picked (k >= 1; the first one weighs 1), from `decay`
/// (config key `spot_decay`).
fn later_spot_weight(k: usize, decay: f32) -> f32 {
    decay.powi(k as i32)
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
        let free = bombing_potential(&s, 0, &dist[0], Spots::ONE);
        assert_eq!(free, 1.0 / (8.0 + 2.0), "nearest spot hitting the box: (8, 0)");
        assert_eq!(bombing_potential(&s, 0, &dist[0], Spots { rival: Some((&rival, 0.5)), ..Spots::ONE }), free * 0.5);
        let near = rival_distances(&s, &dist, 1);
        let theirs = bombing_potential(&s, 1, &dist[1], Spots::ONE);
        assert_eq!(bombing_potential(&s, 1, &dist[1], Spots { rival: Some((&near, 0.5)), ..Spots::ONE }), theirs, "player 1 is first");
    }

    #[test]
    fn later_spots_count_only_new_boxes() {
        let mut s = State::empty();
        s.players[0].range = 3;
        s.players[0].pos = idx(0, 0);
        s.boxes[idx(0, 2) as usize] = true;
        let two = Spots { count: 2, decay: 0.5, ..Spots::ONE };
        let dist = distances(&s, 0);
        let near_only = bombing_potential(&s, 0, &dist, Spots::ONE);
        assert_eq!(bombing_potential(&s, 0, &dist, two), near_only, "a box is counted once");
        s.boxes[idx(10, 0) as usize] = true;
        let dist = distances(&s, 0);
        assert_eq!(bombing_potential(&s, 0, &dist, Spots::ONE), near_only, "count 1: the best spot only");
        let far = 1.0 / (8.0 + 2.0);
        assert_eq!(bombing_potential(&s, 0, &dist, two), near_only + 0.5 * far, "second spot: (8, 0), weight 0.5");
        assert_eq!(bombing_potential(&s, 0, &dist, Spots { decay: 0.0, ..two }), near_only, "decay 0: off");
    }
}
