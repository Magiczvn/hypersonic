//! Rollout policy used once a player is out of its search tree.
//!
//! Pure random play is suicidal once bombs hurt their owner: half the random
//! actions place a bomb and random walks rarely leave its blast. This policy
//! steps out of every bomb's blast when it can and only bombs occasionally.

use crate::bitboard::Bits;
use crate::game::{neighbor, State};

/// Cells inside the blast of any bomb on the map (whatever its timer).
pub fn danger_map(s: &State) -> Bits {
    s.bombs().iter().fold(Bits::EMPTY, |acc, b| acc | s.blast(b.pos, b.range))
}

/// Picks a rollout action for player `p`: a random legal move whose target cell
/// is out of danger (any legal move if none is), plus a bomb 1 time in `bomb_odds`,
/// or 1 time in `fresh_odds` (when > 0) if the bomb would reach a box no bomb targets yet.
pub fn rollout_action(s: &State, p: usize, danger: &Bits, bomb_odds: u64, fresh_odds: u64, rnd: u64) -> usize {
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
    let pool = if safe != 0 { safe } else { moves };
    let k = ((rnd >> 8) % pool.count_ones() as u64) as u32;
    let mut m = pool;
    for _ in 0..k {
        m &= m - 1;
    }
    let dir = m.trailing_zeros() as usize;
    let legal = mask & (1 << (dir + 5)) != 0;
    let odds = if legal && fresh_odds > 0 && s.bomb_has_fresh_box(p, danger) { fresh_odds } else { bomb_odds };
    #[allow(clippy::manual_is_multiple_of)] // `is_multiple_of` is too new for CodinGame's rustc
    let bomb = legal && rnd % odds == 0;
    dir + if bomb { 5 } else { 0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::idx;

    #[test]
    fn rollout_bombs_fresh_boxes_with_fresh_odds() {
        let mut s = State::empty();
        s.players[0].pos = idx(0, 0);
        s.players[1].pos = idx(12, 10);
        let bombs = |s: &State| (0..64u64).filter(|&r| rollout_action(s, 0, &danger_map(s), 1000, 1, r << 8) >= 5).count();
        assert_eq!(bombs(&s), 1, "no box in reach: only the plain odds (r = 0)");
        s.boxes[idx(2, 0) as usize] = true;
        assert_eq!(bombs(&s), 64, "fresh box in reach: always bomb with fresh_odds = 1");
    }
}
