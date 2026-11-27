//! Worst-case check against being sealed in: the search predicts each opponent's
//! most likely move, so it can walk into a dead end next to an opponent who then
//! drops a bomb on the only exit (game 929576667, turn 34). For each of our root
//! actions this checks whether a nearby opponent bombing in place right now would
//! leave us no way to survive the bombs already on the map.

use crate::game::{neighbor, xy, State, ACTIONS, P};

/// Rounds simulated for escaping: every bomb on the map goes off within 8.
const HORIZON: usize = 9;

/// Mask of our actions that do not survive the worst case: an opponent within
/// Manhattan distance `near` bombing in place (the others standing still), or no
/// escape at all. Dead-anyway actions are marked too, or the caller could swap a
/// risky move for a certain death (game 929578937, turn 40).
pub fn trap_mask(root: &State, me: usize, near: i32) -> u16 {
    let (mx, my) = xy(root.players[me].pos);
    let threats: Vec<usize> = (0..P)
        .filter(|&q| q != me && root.players[q].alive && root.players[q].bombs_left > 0)
        .filter(|&q| {
            let (x, y) = xy(root.players[q].pos);
            (x - mx).abs() + (y - my).abs() <= near
        })
        .collect();
    let legal = {
        let mut s = root.clone();
        s.explode();
        s.legal_mask(me)
    };
    let mut mask = 0u16;
    for a in (0..ACTIONS).filter(|&a| legal & (1 << a) != 0) {
        if !survives_after(root, me, a, None) || threats.iter().any(|&q| !survives_after(root, me, a, Some(q))) {
            mask |= 1 << a;
        }
    }
    mask
}

/// We play `a` this round, `bomber` (if any) bombs in place, everyone else stands still.
fn survives_after(root: &State, me: usize, a: usize, bomber: Option<usize>) -> bool {
    let mut world = root.clone();
    let mut acts = [0usize; P];
    acts[me] = a;
    if let Some(q) = bomber {
        acts[q] = 5; // stay + bomb
    }
    world.step(acts);
    world.players[me].alive && can_escape(world, me)
}

/// Whether some sequence of our moves (no bombs, opponents standing still) survives
/// until the bombs now on the map have gone off.
fn can_escape(mut world: State, me: usize) -> bool {
    let mut cells = vec![world.players[me].pos];
    for _ in 0..HORIZON {
        if world.bombs().is_empty() {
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
        cells = next;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{idx, Bomb};

    /// Dead-end pocket (6,2)-(7,2): walls above and below, a box on the left and our
    /// own bomb at (8,2) on the right. Going in is fine unless the opponent on (6,1),
    /// the only other exit, drops a bomb there.
    #[test]
    fn entering_a_pocket_next_to_an_opponent_is_a_trap() {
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
        s.add_bomb(Bomb { pos: idx(8, 2), owner: 0, timer: 7, range: 5 });
        for pl in s.players.iter_mut().skip(2) {
            pl.alive = false;
        }
        let left = 2; // into the pocket's dead end (6,2)
        let mask = trap_mask(&s, 0, 3);
        assert!(mask & (1 << left) != 0, "left is a trap: mask {mask:#b}");
        let right = 1; // onto our own bomb: illegal, never marked
        assert_eq!(trap_mask(&s, 0, 0) & (1 << right), 0);
        // Nobody near: going in is fine (the exit at (6,1) stays open).
        assert_eq!(trap_mask(&s, 0, 0) & (1 << left), 0, "nobody near enough");
    }
}
