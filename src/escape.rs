//! Root check against sealing ourselves in: an action after which a player has no
//! way to survive the bombs on the map even if everybody else stands still.
//!
//! All 17 duel deaths of v1 and game 929651452 were such moves, taken as a bet that
//! the opponent dies in the same round; the 6 bets where the opponent could still
//! escape were all lost (plans/reports/brainstorm-261127-2016-duel-self-sealing.md).

use crate::game::{neighbor, State, ACTIONS, P};

/// Rounds simulated for escaping: every bomb on the map goes off within 8.
const HORIZON: usize = 9;

/// Mask of the legal root actions of `p` that leave it no way out, the others standing
/// still and dropping nothing. With `allow_won_trades`, a sealing action stays allowed in
/// a duel when the opponent cannot escape either and `p` ends with more boxes once the
/// bombs have gone off (option B: the 9 won trades of v1 were all of this kind).
pub fn sealed_mask(root: &State, p: usize, allow_won_trades: bool) -> u16 {
    let legal = {
        let mut s = root.clone();
        s.explode();
        s.legal_mask(p)
    };
    let mut mask = 0u16;
    for a in (0..ACTIONS).filter(|&a| legal & (1 << a) != 0) {
        let mut world = root.clone();
        let mut acts = [0usize; P];
        acts[p] = a;
        world.step(acts);
        if (!world.players[p].alive || !can_escape(world.clone(), p)) && !(allow_won_trades && won_trade(world, p)) {
            mask |= 1 << a;
        }
    }
    mask
}

/// In a duel where `p` is doomed: whether the opponent is doomed too (ignoring the
/// moves `p` could still make) and `p` has more boxes once every bomb has gone off.
fn won_trade(mut world: State, p: usize) -> bool {
    let others: Vec<usize> = (0..P).filter(|&q| q != p && world.players[q].alive).collect();
    let [q] = others[..] else { return false };
    if can_escape(world.clone(), q) {
        return false;
    }
    for _ in 0..HORIZON {
        if world.bombs().is_empty() {
            break;
        }
        world.step([0; P]);
    }
    world.scored[p] > world.scored[q]
}

/// Whether some sequence of moves of `p` (no more bombs, the others standing still)
/// survives until the bombs on the map have gone off.
pub fn can_escape(mut world: State, p: usize) -> bool {
    // Floor items stop blasts, but `p` may pick them up on its way (game 929580861).
    for c in 0..world.items.len() {
        if !world.boxes[c] {
            world.items[c] = 0;
        }
    }
    let mut cells = vec![world.players[p].pos];
    for _ in 0..HORIZON {
        if world.bombs().is_empty() {
            return true;
        }
        let mut seen = [false; 256];
        let mut next = Vec::new();
        for &c in &cells {
            let mut probe = world.clone();
            probe.players[p].pos = c;
            // `world` keeps `p` on its start cell, where an earlier blast may have killed
            // it: the path to `c` survived, so the probe's `p` is alive.
            probe.players[p].alive = true;
            probe.explode();
            if !probe.players[p].alive {
                continue;
            }
            let legal = probe.legal_mask(p);
            for dir in (0..5).filter(|&d| legal & (1 << d) != 0) {
                let n = neighbor(c, dir).unwrap_or(c);
                if !std::mem::replace(&mut seen[n as usize], true) {
                    next.push(n);
                }
            }
        }
        if next.is_empty() {
            return false;
        }
        world.explode();
        world.act([0; P]);
        cells = next;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{idx, Bomb};

    #[test]
    fn walking_between_own_bombs_into_a_pocket_is_sealed() {
        // Game 929651452 turn 44 in small: our bomb above (2,4); walls left and right of
        // (2,5); dropping a bomb on (2,6) and stepping up into (2,5) leaves no way out.
        let mut s = State::empty();
        for (x, y) in [(1, 5), (3, 5), (1, 7), (3, 7)] {
            s.walls[idx(x, y) as usize] = true;
        }
        s.players[0].pos = idx(2, 6);
        s.players[0].range = 5;
        s.players[1].pos = idx(12, 0);
        s.add_bomb(Bomb { pos: idx(2, 4), owner: 0, timer: 6, range: 5 });
        let mask = sealed_mask(&s, 0, false);
        let (up_bomb, up, right) = (4 + 5, 4, 1);
        assert!(mask & (1 << up_bomb) != 0, "up+bomb seals us in: {mask:#b}");
        assert_eq!(mask & (1 << up), 0, "up alone: the way back down stays open");
        assert_eq!(mask & (1 << right), 0);
    }

    #[test]
    fn sealing_trade_is_kept_only_when_ahead_on_boxes() {
        // Same pocket; the opponent stands below in a dead end (walls beside it, a box
        // under it) that our new bomb on (2,6) blasts: it is doomed too.
        let mut s = State::empty();
        for (x, y) in [(1, 5), (3, 5), (1, 7), (3, 7)] {
            s.walls[idx(x, y) as usize] = true;
        }
        s.boxes[idx(2, 8) as usize] = true;
        s.players[0].pos = idx(2, 6);
        s.players[0].range = 5;
        s.players[1].pos = idx(2, 7);
        s.players[2].alive = false;
        s.players[3].alive = false;
        s.add_bomb(Bomb { pos: idx(2, 4), owner: 0, timer: 6, range: 5 });
        let up_bomb = 4 + 5;
        assert!(sealed_mask(&s, 0, false) & (1 << up_bomb) != 0, "veto alone drops it");
        assert_eq!(sealed_mask(&s, 0, true) & (1 << up_bomb), 0, "doomed opponent, we end ahead");
        s.scored[1] = 5;
        assert!(sealed_mask(&s, 0, true) & (1 << up_bomb) != 0, "behind on boxes: vetoed");
    }

    #[test]
    fn an_early_blast_on_the_start_cell_does_not_end_the_escape() {
        // The first bomb hits (4,5) while a later one still ticks far away: one step down
        // is safe from both. The world's player, left on (4,5), dies in the first blast.
        let mut s = State::empty();
        s.players[0].pos = idx(4, 5);
        s.players[1].pos = idx(12, 0);
        s.add_bomb(Bomb { pos: idx(3, 5), owner: 1, timer: 2, range: 3 });
        s.add_bomb(Bomb { pos: idx(9, 9), owner: 1, timer: 6, range: 2 });
        assert!(can_escape(s, 0));
    }
}
