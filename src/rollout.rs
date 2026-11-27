//! Rollout policy used once a player is out of its search tree.
//!
//! Pure random play is suicidal once bombs hurt their owner: half the random
//! actions place a bomb and random walks rarely leave its blast. This policy
//! steps out of every bomb's blast when it can and only bombs occasionally.

use crate::bitboard::Bits;
use crate::game::{neighbor, State};
use crate::rng::nth_set_bit;

/// Cells inside the blast of any bomb on the map (whatever its timer).
pub fn danger_map(s: &State) -> Bits {
    s.bombs().iter().fold(Bits::EMPTY, |acc, b| acc | s.blast(b.pos, b.range))
}

/// Picks a rollout action for player `p`: a random legal move whose target cell
/// is out of danger (any legal move if none is), plus a bomb 1 time in `bomb_odds`.
pub fn rollout_action(s: &State, p: usize, danger: &Bits, bomb_odds: u64, rnd: u64) -> usize {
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
    let dir = nth_set_bit(pool, ((rnd >> 8) % pool.count_ones() as u64) as u32);
    let legal = mask & (1 << (dir + 5)) != 0;
    #[allow(clippy::manual_is_multiple_of)] // `is_multiple_of` is too new for CodinGame's rustc
    let bomb = legal && rnd % bomb_odds == 0;
    dir + if bomb { 5 } else { 0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{idx, Bomb};

    #[test]
    fn rollout_steps_out_of_a_blast_and_bombs_one_time_in_odds() {
        let mut s = State::empty();
        s.players[0].pos = idx(0, 0);
        s.players[1].pos = idx(12, 10);
        // The bomb at (0,2) covers column 0 up to (0,0): only "right" to (1,0) is safe.
        s.add_bomb(Bomb { pos: idx(0, 2), owner: 1, timer: 5, range: 3 });
        let danger = danger_map(&s);
        let acts: Vec<usize> = (0..64u64).map(|r| rollout_action(&s, 0, &danger, 4, r << 8 | r)).collect();
        assert!(acts.iter().all(|&a| a % 5 == 1), "always right, out of the blast: {acts:?}");
        assert_eq!(acts.iter().filter(|&&a| a >= 5).count(), 16, "a bomb 1 time in 4");
    }
}

