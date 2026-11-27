//! Worst-case check against being sealed in: the search predicts each opponent's
//! most likely move, so it can walk into a dead end next to an opponent who then
//! drops a bomb on the only exit (game 929576667, turn 34), or one that links a chain
//! of bombs into our corridor (game 929580861).
//!
//! A threat is an opponent bombing cell `c` in round `r`: it can walk there in `r`
//! moves and has a bomb by then (one left now, or back when its own bomb goes off).
//! For each of our root actions this checks whether some threat within `TRAP_ROUNDS`
//! rounds would leave us no way to survive the bombs on the map.

use crate::game::{neighbor, xy, Bomb, State, ACTIONS, BOMB_TIMER, P};

/// Rounds simulated for escaping: every bomb on the map goes off within 8.
const HORIZON: usize = 9;
/// Latest round (0 = this one) a threat may drop its bomb.
const TRAP_ROUNDS: usize = 2;

#[derive(Clone, Copy)]
struct Threat {
    cell: u8,
    round: usize,
    owner: u8,
    range: u8,
}

/// Mask of our actions that do not survive the worst case: a threat (see module doc)
/// from an opponent within Manhattan distance `near`, its bomb on a cell within `near`
/// of us, the others standing still; or no escape at all. Dead-anyway actions are
/// marked too, or the caller could swap a risky move for a certain death.
pub fn trap_mask(root: &State, me: usize, near: i32) -> u16 {
    let threats = threats(root, me, near);
    let legal = {
        let mut s = root.clone();
        s.explode();
        s.legal_mask(me)
    };
    let mut mask = 0u16;
    for a in (0..ACTIONS).filter(|&a| legal & (1 << a) != 0) {
        if !survives_after(root, me, a, None) || threats.iter().any(|&t| !survives_after(root, me, a, Some(t))) {
            mask |= 1 << a;
        }
    }
    mask
}

fn threats(root: &State, me: usize, near: i32) -> Vec<Threat> {
    let (mx, my) = xy(root.players[me].pos);
    let dist_to_me = |c: u8| {
        let (x, y) = xy(c);
        (x - mx).abs() + (y - my).abs()
    };
    let mut out = Vec::new();
    for q in (0..P).filter(|&q| q != me && root.players[q].alive) {
        let pl = root.players[q];
        if dist_to_me(pl.pos) > near {
            continue;
        }
        // Round from which q has a bomb: now, or when its first bomb goes off
        // (a bomb with timer k explodes in round k - 1, and is back for that round's move).
        let refill = if pl.bombs_left > 0 {
            0
        } else {
            match root.bombs().iter().filter(|b| b.owner as usize == q).map(|b| b.timer as usize - 1).min() {
                Some(r) => r,
                None => continue,
            }
        };
        if refill > TRAP_ROUNDS {
            continue;
        }
        // Cells q reaches in d moves (breadth first, bombs and boxes block).
        let mut seen = [false; 256];
        seen[pl.pos as usize] = true;
        let mut frontier = vec![pl.pos];
        for d in 0..=TRAP_ROUNDS {
            // q reaches these cells in d moves and bombs there once it has a bomb.
            let round = d.max(refill);
            for &c in frontier.iter().filter(|&&c| dist_to_me(c) <= near && !root.bomb_at(c)) {
                out.push(Threat { cell: c, round, owner: q as u8, range: pl.range });
            }
            let mut next = Vec::new();
            for &c in &frontier {
                for dir in 1..5 {
                    if let Some(n) = neighbor(c, dir).filter(|&n| root.walkable(n)) {
                        if !std::mem::replace(&mut seen[n as usize], true) {
                            next.push(n);
                        }
                    }
                }
            }
            frontier = next;
        }
    }
    out
}

/// We play `a` this round and `threat` (if any) drops its bomb; everyone else stands still.
fn survives_after(root: &State, me: usize, a: usize, threat: Option<Threat>) -> bool {
    let mut world = root.clone();
    let mut acts = [0usize; P];
    acts[me] = a;
    world.step(acts);
    drop_bomb(&mut world, threat, 0);
    world.players[me].alive && can_escape(world, me, threat)
}

/// Adds the threat's bomb at the end of round `round` (as `act` would place it).
fn drop_bomb(world: &mut State, threat: Option<Threat>, round: usize) {
    if let Some(t) = threat.filter(|t| t.round == round && !world.bomb_at(t.cell)) {
        world.add_bomb(Bomb { pos: t.cell, owner: t.owner, timer: BOMB_TIMER, range: t.range });
    }
}

/// Whether some sequence of our moves (no bombs, opponents standing still) survives
/// until the bombs on the map have gone off; a later `threat` drops its bomb on the way.
fn can_escape(mut world: State, me: usize, threat: Option<Threat>) -> bool {
    // Items on the floor stop blasts, but we may pick them up on the way (game
    // 929580861: the item that "shielded" our escape cell was gone once we stepped on it).
    for c in 0..world.items.len() {
        if !world.boxes[c] {
            world.items[c] = 0;
        }
    }
    let pending = threat.is_some_and(|t| t.round > 0);
    let mut cells = vec![world.players[me].pos];
    for round in 1..=HORIZON {
        if world.bombs().is_empty() && (!pending || round > TRAP_ROUNDS) {
            return true;
        }
        let mut seen = [false; 256];
        let mut next = Vec::new();
        for &c in &cells {
            let mut t = world.clone();
            t.players[me].pos = c;
            t.explode();
            if !t.players[me].alive {
                continue;
            }
            let legal = t.legal_mask(me);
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
        drop_bomb(&mut world, threat, round);
        cells = next;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::idx;

    /// Dead-end pocket (6,2)-(7,2): walls above and below, a box on the left and our
    /// own bomb at (8,2) on the right. Going in is fine unless the opponent on (6,1),
    /// the only other exit, drops a bomb there right away.
    fn pocket(opponent_bombs: u8) -> State {
        let mut s = State::empty();
        for (x, y) in [(5, 1), (7, 1), (5, 3), (7, 3)] {
            s.walls[idx(x, y) as usize] = true;
        }
        s.boxes[idx(5, 2) as usize] = true;
        s.boxes[idx(6, 3) as usize] = true;
        s.players[0].pos = idx(7, 2);
        s.players[0].range = 5;
        s.players[1].pos = idx(6, 1);
        s.players[1].range = 4;
        s.players[1].bombs_left = opponent_bombs;
        s.add_bomb(Bomb { pos: idx(8, 2), owner: 0, timer: 7, range: 5 });
        for pl in s.players.iter_mut().skip(2) {
            pl.alive = false;
        }
        s
    }

    #[test]
    fn entering_a_pocket_next_to_an_opponent_is_a_trap() {
        let left = 2; // into the pocket's dead end (6,2)
        let s = pocket(1);
        assert!(trap_mask(&s, 0, 3) & (1 << left) != 0, "opponent bombs (6,1)");
        assert_eq!(trap_mask(&s, 0, 0) & (1 << left), 0, "nobody near enough");
    }

    #[test]
    fn an_opponent_without_bombs_threatens_once_its_bomb_is_back() {
        let left = 2;
        let mut s = pocket(0);
        assert_eq!(trap_mask(&s, 0, 3) & (1 << left), 0, "no bomb, none coming back");
        // Its bomb far away goes off this round: the bomb is back in time to seal (6,1).
        s.add_bomb(Bomb { pos: idx(12, 10), owner: 1, timer: 1, range: 2 });
        assert!(trap_mask(&s, 0, 3) & (1 << left) != 0);
    }
}
