//! What happened between two consecutive turns of the real game: the action each
//! player played, and whether the simulator replays the same round.

use crate::game::{neighbor, Bomb, State, BOMB_TIMER};

/// Action of player `p` that explains the move from `before` to `after`.
pub fn infer_action(before: &State, after: &State, p: usize) -> usize {
    let (from, to) = (before.players[p].pos, after.players[p].pos);
    let dir = (0..5).find(|&d| neighbor(from, d) == Some(to)).unwrap_or(0);
    let placed = !before.bomb_at(from)
        && after.bombs().iter().any(|b| b.pos == from && b.owner as usize == p && b.timer == BOMB_TIMER);
    dir + if placed { 5 } else { 0 }
}

pub fn sorted_bombs(s: &State) -> Vec<Bomb> {
    let mut v = s.bombs().to_vec();
    v.sort_by_key(|b| (b.pos, b.owner));
    v
}

/// Living players (eliminated ones vanish from the input).
pub fn living(s: &State) -> Vec<crate::game::Player> {
    s.players.iter().filter(|p| p.alive).copied().collect()
}

/// Whether `sim` (a simulated round) and `real` (the next input) agree on boxes,
/// items, living players and bombs.
pub fn same_round(sim: &State, real: &State) -> bool {
    sim.boxes == real.boxes && sim.items == real.items && living(sim) == living(real) && sorted_bombs(sim) == sorted_bombs(real)
}
