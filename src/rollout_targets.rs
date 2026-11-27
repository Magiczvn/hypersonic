//! Box targets for the box-seeking rollout (option F, `SearchConfig::rollout_boxes`).
//!
//! Legend losses are mostly box races (78% of them: alive at the end, fewer boxes), yet a
//! rollout player out of danger walks at random and bombs at random. With this it walks
//! toward a cell whose blast would hit a box no bomb targets yet, and bombs there.

use crate::bitboard::Bits;
use crate::game::{neighbor, State, N};

/// Not reachable from any target cell.
pub const FAR: u8 = u8::MAX;

/// Whether a bomb of `range` at `pos` would hit a box outside `danger` (the blast of the
/// bombs already on the map): a box nobody targets yet.
pub fn hits_fresh_box(s: &State, pos: u8, range: u8, danger: &Bits) -> bool {
    let mut hit = false;
    s.for_blast(pos, range, |c| hit |= s.boxes[c as usize] && !danger.has(c));
    hit
}

/// Walking distance, over cells walkable in `s`, from each cell to the nearest cell where
/// a bomb of `range` hits a fresh box (`hits_fresh_box`); `FAR` where none is reachable.
/// Computed once per search at the root: boxes change slowly over a rollout.
pub fn box_distance(s: &State, range: u8, danger: &Bits) -> [u8; N] {
    let mut dist = [FAR; N];
    let mut queue = [0u8; N];
    let mut len = 0;
    for c in 0..N as u8 {
        if s.walkable(c) && hits_fresh_box(s, c, range, danger) {
            dist[c as usize] = 0;
            queue[len] = c;
            len += 1;
        }
    }
    let mut head = 0;
    while head < len {
        let c = queue[head];
        head += 1;
        for dir in 1..5 {
            let Some(n) = neighbor(c, dir) else { continue };
            if dist[n as usize] == FAR && s.walkable(n) {
                dist[n as usize] = dist[c as usize] + 1;
                queue[len] = n;
                len += 1;
            }
        }
    }
    dist
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{idx, Bomb};
    use crate::rollout::danger_map;

    #[test]
    fn distance_counts_steps_to_a_cell_that_hits_an_untargeted_box() {
        let mut s = State::empty();
        s.boxes[idx(6, 0) as usize] = true;
        let danger = danger_map(&s);
        let dist = box_distance(&s, 2, &danger);
        assert_eq!(dist[idx(5, 0) as usize], 0, "next to the box");
        assert_eq!(dist[idx(3, 0) as usize], 2);
        assert_eq!(dist[idx(6, 0) as usize], FAR, "the box itself is not walkable");
        // A bomb already aiming at the box: nothing left to target.
        s.add_bomb(Bomb { pos: idx(6, 2), owner: 1, timer: 5, range: 3 });
        let danger = danger_map(&s);
        assert!(!hits_fresh_box(&s, idx(5, 0), 2, &danger));
        assert_eq!(box_distance(&s, 2, &danger)[idx(5, 0) as usize], FAR);
    }
}
