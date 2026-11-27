//! Rollout policy used once a player is out of its search tree.
//!
//! Pure random play is suicidal once bombs hurt their owner: half the random
//! actions place a bomb and random walks rarely leave its blast. This policy
//! steps out of every bomb's blast when it can and only bombs occasionally.

use crate::bitboard::Bits;
use crate::game::{neighbor, State, N};
use crate::rng::nth_set_bit;

/// Cells inside the blast of any bomb on the map (whatever its timer).
pub fn danger_map(s: &State) -> Bits {
    s.bombs().iter().fold(Bits::EMPTY, |acc, b| acc | s.blast(b.pos, b.range))
}

/// Steps from each cell to the nearest walkable cell out of danger, walking only on
/// walkable cells (`UNREACHABLE` when no such cell can be reached). The plain rollout
/// steps to any neighbor out of danger, so inside a blast it wanders into dead ends:
/// the simulated opponent then dies far more often than the real one (option D,
/// plans/reports/brainstorm-261127-2016-duel-self-sealing.md, finding 3).
pub fn escape_distance(s: &State, danger: &Bits) -> [u8; N] {
    let mut dist = [UNREACHABLE; N];
    let mut queue = [0u8; N];
    let mut len = 0;
    for c in 0..N as u8 {
        if !danger.has(c) && s.walkable(c) {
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
            if let Some(n) = neighbor(c, dir) {
                if dist[n as usize] == UNREACHABLE && s.walkable(n) {
                    dist[n as usize] = dist[c as usize] + 1;
                    queue[len] = n;
                    len += 1;
                }
            }
        }
    }
    dist
}

pub const UNREACHABLE: u8 = u8::MAX;

/// Picks a rollout action for player `p`: a random legal move whose target cell
/// is out of danger (any legal move if none is), plus a bomb 1 time in `bomb_odds`.
/// With `escape` (from `escape_distance`), a player in danger with no safe neighbor
/// steps toward the nearest safe cell instead of at random.
pub fn rollout_action(s: &State, p: usize, danger: &Bits, escape: Option<&[u8; N]>, bomb_odds: u64, rnd: u64) -> usize {
    let mask = s.legal_mask(p);
    let pos = s.players[p].pos;
    let mut safe = 0u16;
    let mut moves = 0u16;
    let mut closer = 0u16;
    let mut best = UNREACHABLE;
    for dir in 0..5 {
        if mask & (1 << dir) == 0 {
            continue;
        }
        moves |= 1 << dir;
        if let Some(n) = neighbor(pos, dir) {
            if !danger.has(n) {
                safe |= 1 << dir;
            }
            if let Some(d) = escape.map(|e| e[n as usize]) {
                if d < best {
                    (best, closer) = (d, 1 << dir);
                } else if d == best && d != UNREACHABLE {
                    closer |= 1 << dir;
                }
            }
        }
    }
    let pool = if safe != 0 {
        safe
    } else if closer != 0 {
        closer
    } else {
        moves
    };
    let dir = nth_set_bit(pool, ((rnd >> 8) % pool.count_ones() as u64) as u32);
    let legal = mask & (1 << (dir + 5)) != 0;
    #[allow(clippy::manual_is_multiple_of)] // `is_multiple_of` is too new for CodinGame's rustc
    let bomb = legal && rnd % bomb_odds == 0;
    dir + if bomb { 5 } else { 0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{idx, Bomb, W};

    #[test]
    fn rollout_steps_out_of_a_blast_and_bombs_one_time_in_odds() {
        let mut s = State::empty();
        s.players[0].pos = idx(0, 0);
        s.players[1].pos = idx(12, 10);
        // The bomb at (0,2) covers column 0 up to (0,0): only "right" to (1,0) is safe.
        s.add_bomb(Bomb { pos: idx(0, 2), owner: 1, timer: 5, range: 3 });
        let danger = danger_map(&s);
        let acts: Vec<usize> = (0..64u64).map(|r| rollout_action(&s, 0, &danger, None, 4, r << 8 | r)).collect();
        assert!(acts.iter().all(|&a| a % 5 == 1), "always right, out of the blast: {acts:?}");
        assert_eq!(acts.iter().filter(|&&a| a >= 5).count(), 16, "a bomb 1 time in 4");
    }

    #[test]
    fn escape_steps_toward_the_nearest_safe_cell() {
        // Row 0 is a corridor (walls under it from x=1). A bomb at (6,0), range 9, covers
        // (0,0)..(12,0) and column 6; column 0 below row 0 is the only way out, at (0,1).
        let mut s = State::empty();
        for x in 1..W {
            s.walls[idx(x, 1) as usize] = true;
        }
        s.players[0].pos = idx(3, 0);
        s.players[1].pos = idx(12, 10);
        s.add_bomb(Bomb { pos: idx(6, 0), owner: 1, timer: 5, range: 9 });
        let danger = danger_map(&s);
        let escape = escape_distance(&s, &danger);
        assert_eq!(escape[idx(3, 0) as usize], 4, "(3,0) -> (0,0) -> (0,1)");
        let acts: Vec<usize> = (0..64u64).map(|r| rollout_action(&s, 0, &danger, Some(&escape), 1000, r << 8 | r)).collect();
        assert!(acts.iter().all(|&a| a % 5 == 2), "always left, toward the exit: {acts:?}");
        let plain: Vec<usize> = (0..64u64).map(|r| rollout_action(&s, 0, &danger, None, 1000, r << 8 | r)).collect();
        assert!(plain.iter().any(|&a| a % 5 != 2), "the plain rollout wanders");
    }
}

