//! Rollout policy used once a player is out of its search tree.
//!
//! Pure random play is suicidal once bombs hurt their owner: half the random
//! actions place a bomb and random walks rarely leave its blast. This policy
//! steps out of every bomb's blast when it can and only bombs occasionally.

use crate::bitboard::Bits;
use crate::game::{neighbor, State, N};
use crate::rng::nth_set_bit;
use crate::rollout_targets::hits_fresh_box;

/// Cells inside the blast of any bomb on the map (whatever its timer).
pub fn danger_map(s: &State) -> Bits {
    s.bombs().iter().fold(Bits::EMPTY, |acc, b| acc | s.blast(b.pos, b.range))
}

/// Directions (of `moves`, a mask of legal moves of a player at `pos`) that start a
/// shortest walk to a walkable cell out of danger, over walkable cells; 0 if none.
/// The plain rollout steps to any neighbor out of danger, so inside a blast it wanders
/// into dead ends: the simulated opponent then dies far more often than the real one
/// (option D, plans/reports/brainstorm-261127-2016-duel-self-sealing.md, finding 3).
///
/// Called only when no neighbor is safe. A breadth-first search from the move targets
/// that carries the set of first moves reaching each cell first, stopped at the first
/// layer holding a safe cell: usually a handful of cells, not the whole map.
pub fn escape_moves(s: &State, pos: u8, moves: u16, danger: &Bits) -> u16 {
    let mut first = [0u16; N]; // first moves reaching the cell at its BFS depth
    let mut depth = [u8::MAX; N];
    let mut layer = [0u8; N];
    let mut len = 0;
    for dir in (0..5).filter(|&d| moves & (1 << d) != 0) {
        let Some(n) = neighbor(pos, dir) else { continue };
        // "Stay" keeps us on `pos`, which a bomb under us makes unwalkable.
        if !s.walkable(n) {
            continue;
        }
        if depth[n as usize] == u8::MAX {
            depth[n as usize] = 0;
            layer[len] = n;
            len += 1;
        }
        first[n as usize] |= 1 << dir;
    }
    let mut next = [0u8; N];
    for d in 0..N as u8 {
        if len == 0 {
            return 0;
        }
        let found = layer[..len].iter().filter(|&&c| !danger.has(c)).fold(0, |acc, &c| acc | first[c as usize]);
        if found != 0 {
            return found;
        }
        let mut next_len = 0;
        for &c in &layer[..len] {
            for dir in 1..5 {
                let Some(n) = neighbor(c, dir) else { continue };
                if depth[n as usize] == u8::MAX && s.walkable(n) {
                    depth[n as usize] = d + 1;
                    next[next_len] = n;
                    next_len += 1;
                }
                if depth[n as usize] == d + 1 {
                    first[n as usize] |= first[c as usize];
                }
            }
        }
        layer[..next_len].copy_from_slice(&next[..next_len]);
        len = next_len;
    }
    0
}

/// How rollout players choose (see `rollout_action`).
pub struct Policy<'a> {
    /// A player with no safe neighbor steps toward the nearest safe cell (`escape_moves`).
    pub escape: bool,
    pub bomb_odds: u64,
    /// Box seeking: this player's `rollout_targets::box_distance` map, the bomb odds on a
    /// cell whose blast hits a fresh box, and how many times in 4 a nearer step is taken.
    pub seek: Option<(&'a [u8; N], u64, u64)>,
}

/// Picks a rollout action for player `p`: a random legal move whose target cell
/// is out of danger (any legal move if none is), plus a bomb 1 time in `bomb_odds`.
/// With `escape`, a player with no safe neighbor steps toward the nearest safe cell
/// (`escape_moves`) instead of at random. With `seek`, a safe step that gets closer to
/// a box target is taken `share` times in 4, and a bomb hitting a fresh box is placed
/// 1 time in its odds.
pub fn rollout_action(s: &State, p: usize, danger: &Bits, policy: &Policy, rnd: u64) -> usize {
    let mask = s.legal_mask(p);
    let pos = s.players[p].pos;
    let mut safe = 0u16;
    let mut moves = 0u16;
    for dir in 0..5 {
        if mask & (1 << dir) == 0 {
            continue;
        }
        moves |= 1 << dir;
        if let Some(n) = neighbor(pos, dir) {
            if !danger.has(n) {
                safe |= 1 << dir;
            }
        }
    }
    let closer = if safe == 0 && policy.escape { escape_moves(s, pos, moves, danger) } else { 0 };
    let mut pool = if safe != 0 {
        safe
    } else if closer != 0 {
        closer
    } else {
        moves
    };
    let mut odds = policy.bomb_odds;
    if let Some((dist, box_odds, share)) = policy.seek {
        let here = dist[pos as usize];
        let nearer = (1..5)
            .filter(|&d| safe & (1 << d) != 0)
            .filter(|&d| neighbor(pos, d).is_some_and(|n| dist[n as usize] < here))
            .fold(0u16, |m, d| m | (1 << d));
        // `>= 4 - share`: share 3 takes 1..=3, as the first version did (`!= 0`).
        if nearer != 0 && (rnd >> 48) & 3 >= 4u64.saturating_sub(share) {
            pool = nearer;
        }
        if hits_fresh_box(s, pos, s.players[p].range, danger) {
            odds = box_odds;
        }
    }
    let dir = nth_set_bit(pool, ((rnd >> 8) % pool.count_ones() as u64) as u32);
    let legal = mask & (1 << (dir + 5)) != 0;
    #[allow(clippy::manual_is_multiple_of)] // `is_multiple_of` is too new for CodinGame's rustc
    let bomb = legal && rnd % odds == 0;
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
        let policy = Policy { escape: false, bomb_odds: 4, seek: None };
        let acts: Vec<usize> = (0..64u64).map(|r| rollout_action(&s, 0, &danger, &policy, r << 8 | r)).collect();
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
        // Legal moves from (3,0): stay, right, left. Only left leads to (0,1).
        assert_eq!(escape_moves(&s, idx(3, 0), 0b111, &danger), 1 << 2);
        let escape = Policy { escape: true, bomb_odds: 1000, seek: None };
        let acts: Vec<usize> = (0..64u64).map(|r| rollout_action(&s, 0, &danger, &escape, r << 8 | r)).collect();
        assert!(acts.iter().all(|&a| a % 5 == 2), "always left, toward the exit: {acts:?}");
        let wander = Policy { escape: false, bomb_odds: 1000, seek: None };
        let plain: Vec<usize> = (0..64u64).map(|r| rollout_action(&s, 0, &danger, &wander, r << 8 | r)).collect();
        assert!(plain.iter().any(|&a| a % 5 != 2), "the plain rollout wanders");
    }

    #[test]
    fn seeking_walks_toward_a_box_and_bombs_it() {
        let mut s = State::empty();
        s.players[0].pos = idx(3, 0);
        s.players[0].range = 2;
        s.players[1].pos = idx(12, 10);
        s.boxes[idx(6, 0) as usize] = true;
        let danger = danger_map(&s);
        let dist = crate::rollout_targets::box_distance(&s, 2, &danger);
        let seek = Policy { escape: false, bomb_odds: 1000, seek: Some((&dist, 1, 3)) };
        let rnd = |r: u64| r << 8 | r << 48;
        let acts: Vec<usize> = (0..64u64).map(|r| rollout_action(&s, 0, &danger, &seek, rnd(r))).collect();
        let right = acts.iter().filter(|&&a| a == 1).count();
        assert!(right >= 40, "mostly right, toward (5,0): {acts:?}");
        s.players[0].pos = idx(5, 0);
        let acts: Vec<usize> = (0..16u64).map(|r| rollout_action(&s, 0, &danger, &seek, rnd(r))).collect();
        assert!(acts.iter().all(|&a| a >= 5), "bombs next to the box: {acts:?}");
    }
}

