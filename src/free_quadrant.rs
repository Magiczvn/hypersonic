//! Leaf term for the "empty corner": the spawn quadrant of a player that is not in the game (3p) or is
//! dead holds boxes nobody defends. Its value for a player is the boxes left there over the steps to
//! get in, where a box on the way costs `door_cost` extra steps: so the leaf sees the corner behind a
//! wall of boxes, and a bomb that opens the way gains value (plans/261201-0637-trio-empty-corner).

use crate::bitboard::Bits;
use crate::game::{State, N, P, W};
use crate::heuristic::BoxRays;
use std::sync::OnceLock;

/// Spawn corner of each player id (referee): 0 top-left, 1 bottom-right, 2 top-right, 3 bottom-left.
const HOMES: [(bool, bool); P] = [(false, false), (true, true), (true, false), (false, true)];

/// Farther than this many steps, a player gets nothing (keeps the layer loop short).
const MAX_STEPS: u32 = 40;

/// Cells of each player's spawn quadrant (the middle column 6 and row 5 belong to none).
fn quadrants() -> &'static [Bits; P] {
    static Q: OnceLock<[Bits; P]> = OnceLock::new();
    Q.get_or_init(|| {
        std::array::from_fn(|p| {
            let mut b = Bits::EMPTY;
            for c in 0..N as u8 {
                let (x, y) = (c as i32 % W, c as i32 / W);
                if x != 6 && y != 5 && (x > 6, y > 5) == HOMES[p] {
                    b.set(c);
                }
            }
            b
        })
    })
}

/// Union of the spawn quadrants of the players not alive.
pub fn free_cells(s: &State) -> Bits {
    let q = quadrants();
    (0..P).filter(|&p| !s.players[p].alive).fold(Bits::EMPTY, |acc, p| acc | q[p])
}

/// Steps from each living player into `target`: a move onto floor (bombs and items included) costs 1,
/// onto a box 1 + `door`; walls block. Bucketed BFS from `target` outward, one bitboard layer per step.
pub fn steps_into(s: &State, rays: &BoxRays, target: Bits, door: u8) -> [Option<u32>; P] {
    let passable = rays.walkable | rays.boxes | s.bomb_cells();
    let floor = passable.minus(rays.boxes);
    let target = target & passable;
    let ring_len = door as usize + 2;
    let mut ring = vec![Bits::EMPTY; ring_len];
    ring[0] = target & floor;
    ring[door as usize] = ring[door as usize] | (target & rays.boxes);
    let mut out = [None; P];
    let mut left: Vec<usize> = (0..P).filter(|&p| s.players[p].alive).collect();
    let mut seen = Bits::EMPTY;
    for d in 0..=MAX_STEPS {
        let slot = d as usize % ring_len;
        let layer = ring[slot].minus(seen);
        ring[slot] = Bits::EMPTY;
        seen = seen | layer;
        left.retain(|&p| {
            let hit = layer.has(s.players[p].pos);
            if hit {
                out[p] = Some(d);
            }
            !hit
        });
        if left.is_empty() {
            break;
        }
        let next = (layer.neighbors() & passable).minus(seen);
        let near = (d as usize + 1) % ring_len;
        let far = (d as usize + 1 + door as usize) % ring_len;
        ring[near] = ring[near] | next.minus(rays.boxes);
        ring[far] = ring[far] | (next & rays.boxes);
    }
    out
}

/// Free-quadrant value per player: boxes left in free quadrants / (steps + 2), times `contest` when a
/// rival gets in strictly sooner. All zero when no quadrant is free or it has no box left.
pub fn reach(s: &State, rays: &BoxRays, door: u8, contest: f32) -> [f32; P] {
    let target = free_cells(s);
    let boxes = (target & rays.boxes).count();
    if boxes == 0 {
        return [0.0; P];
    }
    let steps = steps_into(s, rays, target, door);
    std::array::from_fn(|p| {
        let Some(d) = steps[p] else { return 0.0 };
        let raced = (0..P).any(|q| q != p && steps[q].is_some_and(|e| e < d));
        boxes as f32 / (d as f32 + 2.0) * if raced { contest } else { 1.0 }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::idx;

    fn three_players() -> State {
        let mut s = State::empty();
        s.players[0].pos = idx(0, 0);
        s.players[1].pos = idx(12, 10);
        s.players[2] = s.players[0];
        s.players[2].pos = idx(12, 0);
        s
    }

    #[test]
    fn free_cells_are_the_quadrants_of_the_players_not_alive() {
        let mut s = three_players();
        let free = free_cells(&s);
        assert_eq!(free.count(), 30, "6 x 5 bottom-left quadrant");
        assert!(free.has(idx(0, 10)) && free.has(idx(5, 6)) && !free.has(idx(6, 10)) && !free.has(idx(0, 5)));
        s.players[2].alive = false;
        assert_eq!(free_cells(&s).count(), 60);
    }

    #[test]
    fn a_box_on_the_way_costs_door_extra_steps() {
        let mut s = three_players();
        let rays = BoxRays::new(&s);
        let open = steps_into(&s, &rays, free_cells(&s), 3);
        assert_eq!(open[0], Some(6), "(0,0) -> (0,6)");
        assert_eq!(open[3], None, "dead player");
        for x in 0..13 {
            s.boxes[idx(x, 3) as usize] = true;
        }
        let rays = BoxRays::new(&s);
        assert_eq!(steps_into(&s, &rays, free_cells(&s), 3)[0], Some(9), "one box row to cross");
        assert_eq!(steps_into(&s, &rays, free_cells(&s), 0)[0], Some(6));
    }

    #[test]
    fn reach_counts_free_boxes_and_the_race() {
        let mut s = three_players();
        assert_eq!(reach(&s, &BoxRays::new(&s), 3, 0.5), [0.0; P], "no box in the free quadrant");
        s.boxes[idx(2, 8) as usize] = true;
        s.boxes[idx(4, 8) as usize] = true;
        let r = reach(&s, &BoxRays::new(&s), 3, 0.5);
        assert_eq!(r[0], 2.0 / 8.0, "player 0 is first in: 6 steps");
        assert!(r[1] > 0.0 && r[1] < 2.0 / 8.0 * 0.5 + 1e-6, "player 1 is raced");
        assert_eq!(r[3], 0.0);
    }
}
