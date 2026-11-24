//! Random Bronze-like maps, modelled on real CodinGame maps (dumped with the
//! bot's first-turn `MAP` stderr line):
//! - walls on every cell with odd x and odd y;
//! - 30..=65 boxes, mirrored on both axes; ~1/3 empty, ~1/3 range item, ~1/3 bomb item;
//! - players start in the corners: id 0 (0,0), 1 (12,10), 2 (12,0), 3 (0,10).

use crate::game::{idx, State, H, ITEM_BOMB, ITEM_RANGE, P, W};

pub const STARTS: [(i32, i32); P] = [(0, 0), (12, 10), (12, 0), (0, 10)];

/// SplitMix64: tiny deterministic generator for map seeds.
pub struct SplitMix(pub u64);

impl SplitMix {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

/// Cells near a corner stay free so nobody starts boxed in.
fn near_start(x: i32, y: i32) -> bool {
    STARTS.iter().any(|&(sx, sy)| (x - sx).abs() + (y - sy).abs() <= 1)
}

pub fn generate(seed: u64, players: usize) -> State {
    let mut rng = SplitMix(seed);
    let mut s = State::empty();
    for y in 0..H {
        for x in 0..W {
            s.walls[idx(x, y) as usize] = x % 2 == 1 && y % 2 == 1;
        }
    }
    // Candidate cells in the top-left quadrant (center row/column included); each one
    // stands for its whole mirror orbit.
    let mut quadrant: Vec<(i32, i32)> = (0..=H / 2)
        .flat_map(|y| (0..=W / 2).map(move |x| (x, y)))
        .filter(|&(x, y)| !(x % 2 == 1 && y % 2 == 1) && !near_start(x, y))
        .collect();
    let target = 30 + rng.below(36) as usize;
    let mut placed = 0;
    while placed < target && !quadrant.is_empty() {
        let (x, y) = quadrant.swap_remove(rng.below(quadrant.len() as u64) as usize);
        let item = [0, ITEM_RANGE, ITEM_BOMB][rng.below(3) as usize];
        let mut orbit = vec![(x, y), (W - 1 - x, y), (x, H - 1 - y), (W - 1 - x, H - 1 - y)];
        orbit.sort_unstable();
        orbit.dedup();
        for (ox, oy) in orbit {
            let c = idx(ox, oy) as usize;
            s.boxes[c] = true;
            s.items[c] = item;
            placed += 1;
        }
    }
    for (p, pl) in s.players.iter_mut().enumerate() {
        let (x, y) = STARTS[p];
        pl.pos = idx(x, y);
        pl.alive = p < players;
    }
    s
}
