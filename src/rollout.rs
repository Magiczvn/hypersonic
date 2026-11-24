//! Rollout policy used once a player is out of its search tree.
//!
//! Pure random play is suicidal once bombs hurt their owner: half the random
//! actions place a bomb and random walks rarely leave its blast. This policy
//! steps out of every bomb's blast when it can and only bombs occasionally.

use crate::game::{neighbor, State, N};

/// 1 in `BOMB_ODDS` rollout actions places a bomb (when legal).
const BOMB_ODDS: u64 = 8;

/// Cells inside the blast of any bomb on the map (whatever its timer).
pub fn danger_map(s: &State) -> [bool; N] {
    let mut danger = [false; N];
    for b in &s.bombs {
        s.for_blast(b.pos, b.range, |c| danger[c as usize] = true);
    }
    danger
}

/// Picks a rollout action for player `p`: a random legal move whose target cell
/// is out of danger (any legal move if none is), plus a bomb now and then.
pub fn rollout_action(s: &State, p: usize, danger: &[bool; N], rnd: u64) -> usize {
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
            if !danger[n as usize] {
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
    #[allow(clippy::manual_is_multiple_of)] // `is_multiple_of` is too new for CodinGame's rustc
    let bomb = rnd % BOMB_ODDS == 0 && mask & (1 << (dir + 5)) != 0;
    dir + if bomb { 5 } else { 0 }
}
