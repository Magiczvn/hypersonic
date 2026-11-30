//! Positional potential used at search leaves: how good is a player's spot
//! for bombing boxes soon? (The old greedy bot's scoring, as a function.)

use crate::bitboard::{Bits, ALL};
use crate::game::{idx, State, H, N, P, W};

/// Distance of unreachable cells.
pub const FAR: u8 = u8::MAX;

/// Cells a player can walk into (no wall, box or bomb).
pub fn walkable_cells(s: &State) -> Bits {
    let mut blocked = s.bomb_cells();
    for c in (0..N).filter(|&c| s.walls[c] || s.boxes[c]) {
        blocked.set(c as u8);
    }
    ALL.minus(blocked)
}

/// Per direction (`DIRS[1..5]`: right, left, down, up) and cell: steps to the first cell that
/// stops a blast going that way (`State::for_blast` rules) when that cell is a box, else `FAR`.
/// A bomb of range r at `c` hits a box that way iff `rays[d][c] < r`. Built once per leaf.
pub struct BoxRays([[u8; N]; 4]);

impl BoxRays {
    pub fn new(s: &State) -> BoxRays {
        // 1 = box (counted, stops), 2 = wall, item or bomb (stops), 0 = open.
        let kind: [u8; N] = std::array::from_fn(|c| {
            if s.boxes[c] {
                1
            } else {
                2 * (s.walls[c] || s.items[c] != 0 || s.bomb_at(c as u8)) as u8
            }
        });
        let mut rays = [[FAR; N]; 4];
        for y in 0..H {
            sweep(&mut rays[0], &kind, (0..W).rev().map(|x| idx(x, y)));
            sweep(&mut rays[1], &kind, (0..W).map(|x| idx(x, y)));
        }
        for x in 0..W {
            sweep(&mut rays[2], &kind, (0..H).rev().map(|y| idx(x, y)));
            sweep(&mut rays[3], &kind, (0..H).map(|y| idx(x, y)));
        }
        BoxRays(rays)
    }

    /// Boxes hit by a bomb of `range` at `c`.
    pub fn boxes_hit(&self, s: &State, c: usize, range: u8) -> i32 {
        s.boxes[c] as i32 + self.0.iter().filter(|ray| ray[c] < range).count() as i32
    }
}

/// One line of `BoxRays`, walked against the ray: `run` is the ray of the next cell on the line.
fn sweep(ray: &mut [u8; N], kind: &[u8; N], cells: impl Iterator<Item = u8>) {
    let mut run = FAR;
    for c in cells {
        ray[c as usize] = run;
        run = match kind[c as usize] {
            1 => 1,
            2 => FAR,
            _ => run.saturating_add(1),
        };
    }
}

/// Bombing potential of every living player (0 for the others): max over the cells it reaches
/// of `boxes_hit / (distance + 2)`, times `contest` (< 1) for a cell a rival reaches strictly
/// sooner. Counts every box, so call it after pending bombs are resolved.
///
/// One bitboard BFS layer at a time for all players together (so rivals' earlier layers are
/// known), and a player stops once no farther cell can beat its best: a cell hits at most 4
/// boxes, so layer d is worth at most 4 / (d + 2).
pub fn potentials(s: &State, rays: &BoxRays, contest: f32) -> [f32; P] {
    let walkable = walkable_cells(s);
    let contested = contest < 1.0;
    let alive: [bool; P] = std::array::from_fn(|p| s.players[p].alive);
    let mut best = [0f32; P];
    let mut frontier = [Bits::EMPTY; P];
    for p in (0..P).filter(|&p| alive[p]) {
        frontier[p].set(s.players[p].pos);
    }
    let mut seen = frontier;
    let mut searching = alive;
    let mut d = 0u32;
    while searching.iter().any(|&b| b) {
        for p in 0..P {
            if !searching[p] {
                continue;
            }
            let mut rival = Bits::EMPTY;
            if contested {
                for q in (0..P).filter(|&q| q != p && alive[q]) {
                    rival |= seen[q].minus(frontier[q]);
                }
            }
            let range = s.players[p].range;
            for c in frontier[p].iter() {
                let boxes = rays.boxes_hit(s, c as usize, range);
                if boxes == 0 {
                    continue;
                }
                let mut value = boxes as f32 / (d as f32 + 2.0);
                if contested && rival.has(c) {
                    value *= contest;
                }
                best[p] = best[p].max(value);
            }
            if best[p] >= 4.0 / (d as f32 + 3.0) {
                searching[p] = false;
            }
        }
        // With `contest`, rivals keep expanding while anyone searches: their layers are needed.
        for p in 0..P {
            if !(searching[p] || (contested && alive[p])) {
                continue;
            }
            frontier[p] = (frontier[p].neighbors() & walkable).minus(seen[p]);
            seen[p] |= frontier[p];
            if frontier[p].is_empty() {
                searching[p] = false;
            }
        }
        d += 1;
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{idx, neighbor, Bomb};

    #[test]
    fn a_box_a_rival_reaches_first_is_worth_less() {
        let mut s = State::empty();
        for (p, pl) in s.players.iter_mut().enumerate() {
            pl.alive = p < 2;
            pl.range = 3;
        }
        s.players[0].pos = idx(0, 0);
        s.players[1].pos = idx(12, 0);
        s.boxes[idx(10, 0) as usize] = true;
        let rays = BoxRays::new(&s);
        let free = potentials(&s, &rays, 1.0);
        assert_eq!(free[0], 1.0 / (8.0 + 2.0), "nearest spot hitting the box: (8, 0)");
        let contested = potentials(&s, &rays, 0.5);
        assert_eq!(contested[0], free[0] * 0.5);
        assert_eq!(contested[1], free[1], "player 1 is first");
    }

    /// Plain queue BFS.
    fn queue_bfs(s: &State, p: usize) -> [u8; N] {
        let mut dist = [FAR; N];
        let mut queue = vec![s.players[p].pos];
        dist[s.players[p].pos as usize] = 0;
        let mut head = 0;
        while head < queue.len() {
            let c = queue[head];
            head += 1;
            for n in (1..5).filter_map(|d| neighbor(c, d)) {
                if dist[n as usize] == FAR && s.walkable(n) {
                    dist[n as usize] = dist[c as usize] + 1;
                    queue.push(n);
                }
            }
        }
        dist
    }

    /// The potential as it was computed before `potentials`: full BFS per player, `for_blast`
    /// per reachable cell, nearest rival distance per cell.
    fn plain_potential(s: &State, p: usize, contest: f32) -> f32 {
        let dist: [[u8; N]; P] = std::array::from_fn(|q| if s.players[q].alive { queue_bfs(s, q) } else { [FAR; N] });
        let mut best = 0.0f32;
        for c in (0..N).filter(|&c| dist[p][c] != FAR) {
            let mut boxes = 0;
            s.for_blast(c as u8, s.players[p].range, |h| boxes += s.boxes[h as usize] as i32);
            if boxes == 0 {
                continue;
            }
            let mut value = boxes as f32 / (dist[p][c] as f32 + 2.0);
            let rival = (0..P).filter(|&q| q != p && s.players[q].alive).map(|q| dist[q][c]).min().unwrap_or(FAR);
            if contest < 1.0 && rival < dist[p][c] {
                value *= contest;
            }
            best = best.max(value);
        }
        best
    }

    #[test]
    fn rays_and_potentials_match_the_plain_scans() {
        let mut rng = crate::rng::Rng::new(7);
        for round in 0..400 {
            let mut s = State::empty();
            for c in 0..N {
                match rng.next_u64() % 10 {
                    0 | 1 => s.walls[c] = true,
                    2..=4 => s.boxes[c] = true,
                    5 => s.items[c] = 1 + (rng.next_u64() % 2) as u8,
                    _ => {}
                }
                if s.boxes[c] && rng.next_u64() % 3 < 1 {
                    s.items[c] = 1; // a box holding an item
                }
            }
            for _ in 0..6 {
                let c = (rng.next_u64() % N as u64) as usize;
                if !s.walls[c] && !s.boxes[c] {
                    s.add_bomb(Bomb { pos: c as u8, owner: 0, timer: 5, range: 3 });
                }
            }
            let free: Vec<u8> = (0..N as u8).filter(|&c| !s.walls[c as usize] && !s.boxes[c as usize]).collect();
            for (p, pl) in s.players.iter_mut().enumerate() {
                pl.alive = p < 2 || rng.next_u64() % 2 < 1;
                pl.pos = free[(rng.next_u64() % free.len() as u64) as usize];
                pl.range = 2 + (rng.next_u64() % 6) as u8;
            }
            let rays = BoxRays::new(&s);
            for c in 0..N {
                for range in 1..12u8 {
                    let mut want = 0;
                    s.for_blast(c as u8, range, |h| want += s.boxes[h as usize] as i32);
                    assert_eq!(rays.boxes_hit(&s, c, range), want, "cell {c} range {range}");
                }
            }
            for contest in [1.0, 0.75] {
                let got = potentials(&s, &rays, contest);
                for p in 0..P {
                    let want = if s.players[p].alive { plain_potential(&s, p, contest) } else { 0.0 };
                    assert_eq!(got[p], want, "round {round} player {p} contest {contest}");
                }
            }
        }
    }
}
