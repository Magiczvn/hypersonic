//! Hypersonic rules simulator (Bronze: up to 4 players, walls, items, every bomb kills).
//!
//! A round is split in two so the search can pick actions with exact legality:
//! `explode()` (timers tick, chain explosions, scoring) then `act()` (bombs are
//! placed, players move and pick items, destroyed boxes vanish and reveal their
//! item, new bombs appear).

pub const W: i32 = 13;
pub const H: i32 = 11;
pub const N: usize = (W * H) as usize;
pub const BOMB_TIMER: u8 = 8;
/// Player slots. Absent / eliminated players have `alive == false`.
pub const P: usize = 4;
/// Action slots: direction (0 stay, 1 right, 2 left, 3 down, 4 up), +5 = place a bomb first.
pub const ACTIONS: usize = 10;
pub const DIRS: [(i32, i32); 5] = [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)];
pub const ITEM_RANGE: u8 = 1;
pub const ITEM_BOMB: u8 = 2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Bomb {
    pub pos: u8,
    pub owner: u8,
    pub timer: u8,
    pub range: u8,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Player {
    pub pos: u8,
    pub bombs_left: u8,
    pub range: u8,
    pub alive: bool,
}

#[derive(Clone, Debug)]
pub struct State {
    pub walls: [bool; N],
    pub boxes: [bool; N],
    /// Item in a cell: inside the box if `boxes[c]`, else lying on the floor. 0 = none.
    pub items: [u8; N],
    pub bombs: Vec<Bomb>,
    pub players: [Player; P],
    /// Boxes hit this round: they still block moves, removed at the end of `act()`.
    doomed: Vec<u8>,
}

pub fn idx(x: i32, y: i32) -> u8 {
    (y * W + x) as u8
}

pub fn xy(pos: u8) -> (i32, i32) {
    (pos as i32 % W, pos as i32 / W)
}

/// Cell next to `pos` in direction `dir` (0 = `pos` itself), `None` outside the grid.
pub fn neighbor(pos: u8, dir: usize) -> Option<u8> {
    let (x, y) = xy(pos);
    let (nx, ny) = (x + DIRS[dir].0, y + DIRS[dir].1);
    ((0..W).contains(&nx) && (0..H).contains(&ny)).then(|| idx(nx, ny))
}

impl State {
    pub fn empty() -> State {
        let p = Player { pos: 0, bombs_left: 1, range: 3, alive: true };
        let gone = Player { alive: false, ..p };
        // Two players by default (tests); the input parser sets who is really in the game.
        State { walls: [false; N], boxes: [false; N], items: [0; N], bombs: Vec::new(), players: [p, p, gone, gone], doomed: Vec::new() }
    }

    pub fn bomb_at(&self, pos: u8) -> bool {
        self.bombs.iter().any(|b| b.pos == pos)
    }

    pub fn walkable(&self, pos: u8) -> bool {
        !self.walls[pos as usize] && !self.boxes[pos as usize] && !self.bomb_at(pos)
    }

    /// Calls `f` on each cell hit by a bomb at `pos`: the center, then up to `range - 1`
    /// cells per direction, stopping on (and including) a box, item or bomb, and before a wall.
    pub fn for_blast(&self, pos: u8, range: u8, mut f: impl FnMut(u8)) {
        f(pos);
        for dir in 1..5 {
            let mut cur = pos;
            for _ in 1..range {
                let Some(n) = neighbor(cur, dir) else { break };
                if self.walls[n as usize] {
                    break;
                }
                cur = n;
                f(n);
                if self.boxes[n as usize] || self.items[n as usize] != 0 || self.bomb_at(n) {
                    break;
                }
            }
        }
    }

    /// Bit `a` set when action slot `a` is legal for player `p` right now.
    pub fn legal_mask(&self, p: usize) -> u16 {
        let pl = self.players[p];
        if !pl.alive {
            return 1; // only "stay"
        }
        let can_bomb = pl.bombs_left > 0 && !self.bomb_at(pl.pos);
        let mut mask = 0u16;
        for dir in 0..5 {
            if dir == 0 || neighbor(pl.pos, dir).is_some_and(|n| self.walkable(n)) {
                mask |= 1 << dir;
                if can_bomb {
                    mask |= 1 << (dir + 5);
                }
            }
        }
        mask
    }

    /// Round phase 1: tick timers and resolve explosions. Returns boxes scored per player.
    pub fn explode(&mut self) -> [i32; P] {
        for b in &mut self.bombs {
            b.timer = b.timer.saturating_sub(1);
        }
        if !self.bombs.iter().any(|b| b.timer == 0) {
            return [0; P];
        }
        debug_assert!(self.bombs.len() <= 64);
        let mut exploded: u64 = 0;
        let mut stack = [0usize; 64];
        let mut sp = 0;
        for (i, b) in self.bombs.iter().enumerate() {
            if b.timer == 0 {
                exploded |= 1 << i;
                stack[sp] = i;
                sp += 1;
            }
        }
        // Bit k of hit[c] = cell c is hit by an explosion of player k.
        let mut hit = [0u8; N];
        while sp > 0 {
            sp -= 1;
            let b = self.bombs[stack[sp]];
            self.for_blast(b.pos, b.range, |c| {
                hit[c as usize] |= 1 << b.owner;
                for (j, other) in self.bombs.iter().enumerate() {
                    if other.pos == c && exploded & (1 << j) == 0 {
                        exploded |= 1 << j;
                        stack[sp] = j;
                        sp += 1;
                    }
                }
            });
        }
        // Any explosion eliminates the players it hits, the bomb's owner included.
        for pl in &mut self.players {
            if hit[pl.pos as usize] != 0 {
                pl.alive = false;
            }
        }
        let mut gains = [0i32; P];
        for (c, &h) in hit.iter().enumerate() {
            if h == 0 {
                continue;
            }
            if self.boxes[c] {
                for (p, g) in gains.iter_mut().enumerate() {
                    *g += ((h >> p) & 1) as i32;
                }
                self.doomed.push(c as u8);
            } else {
                self.items[c] = 0; // floor item destroyed
            }
        }
        // Exploded bombs (timer 0) keep their cell until the end of `act()`.
        for (i, b) in self.bombs.iter_mut().enumerate() {
            if exploded & (1 << i) != 0 {
                b.timer = 0;
            }
        }
        gains
    }

    /// Round phase 2: all players act simultaneously (`actions` indexed by player id).
    /// Returns the number of items picked up per player.
    pub fn act(&mut self, actions: [usize; P]) -> [i32; P] {
        let mut placed: [Option<Bomb>; P] = [None; P];
        for (p, &a) in actions.iter().enumerate() {
            let pl = self.players[p];
            if a >= 5 && pl.alive && pl.bombs_left > 0 && !self.bomb_at(pl.pos) {
                placed[p] = Some(Bomb { pos: pl.pos, owner: p as u8, timer: BOMB_TIMER, range: pl.range });
                self.players[p].bombs_left -= 1;
            }
        }
        for (p, &a) in actions.iter().enumerate() {
            if let Some(n) = neighbor(self.players[p].pos, a % 5) {
                if a % 5 != 0 && self.players[p].alive && self.walkable(n) {
                    self.players[p].pos = n;
                }
            }
        }
        // Items are picked by every player standing on them (simultaneous arrival shares).
        let mut picked = [0i32; P];
        for p in 0..P {
            let c = self.players[p].pos as usize;
            if !self.players[p].alive {
                continue;
            }
            match self.items[c] {
                ITEM_RANGE if !self.boxes[c] => self.players[p].range += 1,
                ITEM_BOMB if !self.boxes[c] => self.players[p].bombs_left += 1,
                _ => continue,
            }
            picked[p] += 1;
        }
        for p in (0..P).filter(|&p| self.players[p].alive) {
            let c = self.players[p].pos as usize;
            if !self.boxes[c] {
                self.items[c] = 0;
            }
        }
        for c in self.doomed.drain(..) {
            self.boxes[c as usize] = false; // its item (if any) now lies on the floor
        }
        // Exploded bombs leave and go back to their owner only now.
        let players = &mut self.players;
        self.bombs.retain(|b| {
            if b.timer == 0 {
                players[b.owner as usize].bombs_left += 1;
            }
            b.timer > 0
        });
        self.bombs.extend(placed.into_iter().flatten());
        picked
    }

    pub fn alive_count(&self) -> usize {
        self.players.iter().filter(|p| p.alive).count()
    }

    /// Full round: `explode()` then `act()`. Returns boxes scored per player.
    pub fn step(&mut self, actions: [usize; P]) -> [i32; P] {
        let gains = self.explode();
        self.act(actions);
        gains
    }
}

#[cfg(test)]
#[path = "game_tests.rs"]
mod tests;
