//! Worst-case check against being sealed in: the search predicts each opponent's
//! most likely move, so it can walk into a dead end next to an opponent who then
//! drops a bomb on the only exit (game 929576667, turn 34). For each of our root
//! actions this checks whether a nearby opponent bombing in place right now, or one
//! step away next turn (game 929580861: a bomb that links a chain into our column),
//! would leave us no way to survive the bombs on the map.

use crate::game::{neighbor, xy, State, ACTIONS, P};

/// Rounds simulated for escaping: every bomb on the map goes off within 8.
const HORIZON: usize = 9;

/// Mask of our actions that do not survive the worst case: an opponent within
/// Manhattan distance `near` bombing in place now, or moving one step and bombing
/// next turn (the others standing still), or no escape at all. Dead-anyway actions are marked too, or the caller could swap a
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
    // (opponent, direction): 0 = bomb in place now, 1..4 = step there, bomb next turn.
    let plays: Vec<(usize, usize)> = threats
        .iter()
        .flat_map(|&q| {
            let moves = root.legal_mask(q);
            (0..5).filter(move |&d| moves & (1 << d) != 0).map(move |d| (q, d))
        })
        .collect();
    let mut mask = 0u16;
    for a in (0..ACTIONS).filter(|&a| legal & (1 << a) != 0) {
        if !survives_after(root, me, a, None) || plays.iter().any(|&t| !survives_after(root, me, a, Some(t))) {
            mask |= 1 << a;
        }
    }
    mask
}

/// We play `a` this round and `threat` (opponent, direction) as in `trap_mask`;
/// everyone else stands still.
fn survives_after(root: &State, me: usize, a: usize, threat: Option<(usize, usize)>) -> bool {
    let mut world = root.clone();
    let mut acts = [0usize; P];
    acts[me] = a;
    let mut late = None;
    if let Some((q, d)) = threat {
        if d == 0 {
            acts[q] = 5; // stay + bomb
        } else {
            acts[q] = d;
            late = Some(q);
        }
    }
    world.step(acts);
    world.players[me].alive && can_escape(world, me, late)
}

/// Whether some sequence of our moves (no bombs, opponents standing still) survives
/// until the bombs on the map have gone off; `late_bomber` drops a bomb in the first round.
fn can_escape(mut world: State, me: usize, late_bomber: Option<usize>) -> bool {
    // Items on the floor stop blasts, but we may pick them up on the way (game
    // 929580861: the item that "shielded" our escape cell was gone once we stepped on it).
    for c in 0..world.items.len() {
        if !world.boxes[c] {
            world.items[c] = 0;
        }
    }
    let mut cells = vec![world.players[me].pos];
    for round in 0..HORIZON {
        if world.bombs().is_empty() && (round > 0 || late_bomber.is_none()) {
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
        let mut acts = [0usize; P];
        if let (0, Some(q)) = (round, late_bomber) {
            acts[q] = 5;
        }
        world.act(acts);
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
