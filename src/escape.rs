//! Root check against sealing ourselves in: an action after which a player has no
//! way to survive the bombs on the map even if everybody else stands still.
//!
//! All 17 duel deaths of v1 and game 929651452 were such moves, taken as a bet that
//! the opponent dies in the same round; the 6 bets where the opponent could still
//! escape were all lost (plans/reports/brainstorm-261127-2016-duel-self-sealing.md).

use crate::game::{neighbor, xy, Bomb, State, ACTIONS, BOMB_TIMER, P};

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

/// Mask of the legal root actions of `p` that leave it no way out when one opponent within
/// Manhattan `reach` (with `predicted`: playing its predicted move this round)
/// drops a bomb now, next round, or both (where it stands now and where it steps to), the
/// others standing still. Includes `sealed_mask`'s case (nobody drops anything), without
/// trades. The 2nd of the Hypersonic contest forbade such first moves (2-move brute force).
pub fn trapped_mask(root: &State, p: usize, reach: i32, predicted: Option<[usize; P]>) -> u16 {
    let after = {
        let mut s = root.clone();
        s.explode();
        s
    };
    let legal = after.legal_mask(p);
    let (px, py) = xy(root.players[p].pos);
    let near: Vec<usize> = (0..P)
        .filter(|&q| q != p && root.players[q].alive)
        .filter(|&q| {
            let (qx, qy) = xy(root.players[q].pos);
            (qx - px).abs() + (qy - py).abs() <= reach
        })
        .collect();
    let mut mask = 0u16;
    for a in (0..ACTIONS).filter(|&a| legal & (1 << a) != 0) {
        let mut acts = [0usize; P];
        acts[p] = a;
        let mut world = root.clone();
        world.step(acts);
        let mut trapped = doomed(&world, p);
        for &q in &near {
            let q_legal = after.legal_mask(q);
            let only = predicted.map(|acts| acts[q]);
            for qa in (0..ACTIONS).filter(|&qa| q_legal & (1 << qa) != 0 && (only.is_none() || only == Some(qa))) {
                if trapped {
                    break;
                }
                let mut w = root.clone();
                acts[q] = qa;
                w.step(acts);
                acts[q] = 0;
                // Round 1 bomb only (`qa` >= 5); then a bomb in round 2 where `q` now stands.
                trapped = (qa >= 5 && doomed(&w, p)) || (drop_next_round(&mut w, q) && doomed(&w, p));
            }
        }
        if trapped {
            mask |= 1 << a;
        }
    }
    mask
}

/// `p` is dead or cannot escape the bombs on the map.
fn doomed(world: &State, p: usize) -> bool {
    !world.players[p].alive || !can_escape(world.clone(), p)
}

/// Puts the bomb `q` would drop in the coming round on its cell (timer one more: it is
/// placed after that round's explosions). False when `q` cannot drop one.
fn drop_next_round(world: &mut State, q: usize) -> bool {
    let pl = world.players[q];
    if !pl.alive || pl.bombs_left == 0 || world.bomb_at(pl.pos) {
        return false;
    }
    world.add_bomb(Bomb { pos: pl.pos, owner: q as u8, timer: BOMB_TIMER + 1, range: pl.range });
    world.players[q].bombs_left -= 1;
    true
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
fn can_escape(mut world: State, p: usize) -> bool {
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
    use crate::game::idx;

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
    fn a_bomb_drop_an_opponent_can_answer_with_a_trap_is_vetoed() {
        // Row 0 is a corridor (boxes below it). Dropping a bomb on (0,0) and stepping right
        // is safe alone (run right past x = 2), but an opponent on (4,0) stepping to (3,0)
        // and bombing there closes the corridor inside our blast.
        let mut s = State::empty();
        for x in 0..6 {
            s.boxes[idx(x, 1) as usize] = true;
        }
        s.players[0].pos = idx(0, 0);
        s.players[1].pos = idx(4, 0);
        let (right_bomb, stay) = (1 + 5, 0);
        assert_eq!(sealed_mask(&s, 0, false) & (1 << right_bomb), 0, "nobody bombs: we get out");
        let mask = trapped_mask(&s, 0, 6, None);
        assert!(mask & (1 << right_bomb) != 0, "the opponent can close the corridor: {mask:#b}");
        assert_eq!(mask & (1 << stay), 0, "no bomb of ours: its blast alone misses (0,0)");
        let mut predicted = [0; P];
        predicted[1] = 2; // steps left to (3,0), then bombs there
        assert!(trapped_mask(&s, 0, 6, Some(predicted)) & (1 << right_bomb) != 0, "predicted trap");
        predicted[1] = 4; // up: blocked by a box, so never checked
        assert_eq!(trapped_mask(&s, 0, 6, Some(predicted)) & (1 << right_bomb), 0, "illegal prediction");
        assert_eq!(trapped_mask(&s, 0, 3, None) & (1 << right_bomb), 0, "opponent at 4 > reach 3");
        s.players[1].pos = idx(12, 0);
        assert_eq!(trapped_mask(&s, 0, 6, None) & (1 << right_bomb), 0, "opponent too far to matter");
    }
}
