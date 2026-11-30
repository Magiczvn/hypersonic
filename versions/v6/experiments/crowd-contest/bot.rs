//! Hypersonic bot: Smitsimax search with opponent prediction.
//!
//! Source is split in modules; `scripts/bundle-rust.py` inlines them into the
//! single file CodinGame needs (`submission/hypersonic-bot.rs`).

mod bitboard {
//! 143-cell bitboard (13 x 11 grid, bit `c` = cell `c` in row-major order).
//!
//! Three 64-bit words: membership tests, unions and blast masks become a few
//! integer operations instead of scans over the bomb list.

use crate::game::{N, W};
use std::ops::{BitAnd, BitOr, BitOrAssign};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Bits([u64; 3]);

/// Cells of a column, as a compile-time bitboard.
const fn column(x: usize) -> Bits {
    let mut b = [0u64; 3];
    let mut c = x;
    while c < N {
        b[c / 64] |= 1 << (c % 64);
        c += W as usize;
    }
    Bits(b)
}

/// Every cell of the grid.
pub const ALL: Bits = {
    let mut b = [u64::MAX; 3];
    b[2] = (1 << (N - 128)) - 1;
    Bits(b)
};
const NOT_FIRST_COL: Bits = column(0).not_in(ALL);
const NOT_LAST_COL: Bits = column(W as usize - 1).not_in(ALL);

impl Bits {
    pub const EMPTY: Bits = Bits([0; 3]);

    /// Cells of `all` not in `self`.
    const fn not_in(self, all: Bits) -> Bits {
        Bits([all.0[0] & !self.0[0], all.0[1] & !self.0[1], all.0[2] & !self.0[2]])
    }

    pub fn is_empty(&self) -> bool {
        self.0 == [0; 3]
    }

    /// Cells of `self` not in `o`.
    pub fn minus(self, o: Bits) -> Bits {
        Bits([self.0[0] & !o.0[0], self.0[1] & !o.0[1], self.0[2] & !o.0[2]])
    }

    /// Bit `c` moves to `c + k` (`k` < 64), bits past the grid dropped.
    fn up_by(self, k: u32) -> Bits {
        let w = self.0;
        Bits([w[0] << k, w[1] << k | w[0] >> (64 - k), w[2] << k | w[1] >> (64 - k)]) & ALL
    }

    /// Bit `c` moves to `c - k` (`k` < 64).
    fn down_by(self, k: u32) -> Bits {
        let w = self.0;
        Bits([w[0] >> k | w[1] << (64 - k), w[1] >> k | w[2] << (64 - k), w[2] >> k])
    }

    /// Cells whose neighbor in direction `DIRS[d]` (1 right, 2 left, 3 down, 4 up) is in `self`.
    pub fn pull(self, d: usize) -> Bits {
        match d {
            1 => self.down_by(1) & NOT_LAST_COL,
            2 => self.up_by(1) & NOT_FIRST_COL,
            3 => self.down_by(W as u32),
            _ => self.up_by(W as u32),
        }
    }

    /// The cells next to a cell of `self` (4 directions, within the grid).
    pub fn neighbors(self) -> Bits {
        let w = W as u32;
        (self & NOT_LAST_COL).up_by(1) | (self & NOT_FIRST_COL).down_by(1) | self.up_by(w) | self.down_by(w)
    }

    #[inline]
    pub fn has(&self, c: u8) -> bool {
        self.0[(c >> 6) as usize] >> (c & 63) & 1 != 0
    }

    #[inline]
    pub fn set(&mut self, c: u8) {
        self.0[(c >> 6) as usize] |= 1 << (c & 63);
    }

    /// Set cells in increasing order.
    pub fn iter(self) -> impl Iterator<Item = u8> {
        (0..3).flat_map(move |k| {
            let mut w = self.0[k];
            std::iter::from_fn(move || {
                (w != 0).then(|| {
                    let bit = w.trailing_zeros();
                    w &= w - 1;
                    (k as u32 * 64 + bit) as u8
                })
            })
        })
    }
}

impl BitOr for Bits {
    type Output = Bits;
    fn bitor(self, o: Bits) -> Bits {
        Bits([self.0[0] | o.0[0], self.0[1] | o.0[1], self.0[2] | o.0[2]])
    }
}

impl BitAnd for Bits {
    type Output = Bits;
    fn bitand(self, o: Bits) -> Bits {
        Bits([self.0[0] & o.0[0], self.0[1] & o.0[1], self.0[2] & o.0[2]])
    }
}

impl BitOrAssign for Bits {
    fn bitor_assign(&mut self, o: Bits) {
        *self = *self | o;
    }
}
}

mod escape {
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
}

mod game {
//! Hypersonic rules simulator (Bronze: up to 4 players, walls, items, every bomb kills).
//!
//! A round is split in two so the search can pick actions with exact legality:
//! `explode()` (timers tick, chain explosions, scoring) then `act()` (bombs are
//! placed, players move and pick items, destroyed boxes vanish and reveal their
//! item, new bombs appear).

use crate::bitboard::Bits;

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
/// Most bombs on the map at once (`explode` tracks them in a u64). The input never gets
/// close: it would take players holding 64 bombs together.
pub const MAX_BOMBS: usize = 64;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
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
    /// Bombs on the map (`bombs[..bomb_count]`); written only through `add_bomb` / `act`
    /// to keep `bomb_cells` in sync. A fixed array: the search clones `State` every
    /// iteration, and a `Vec` there costs a heap allocation each time.
    bombs: [Bomb; MAX_BOMBS],
    bomb_count: usize,
    /// Cells holding at least one bomb (players sharing a cell can each drop one).
    bomb_cells: Bits,
    pub players: [Player; P],
    /// Boxes destroyed so far per player (the referee's score; ties are ranked by it).
    pub scored: [i32; P],
    /// Boxes hit this round: they still block moves, removed at the end of `act()`.
    doomed: Bits,
}

pub fn idx(x: i32, y: i32) -> u8 {
    (y * W + x) as u8
}

pub fn xy(pos: u8) -> (i32, i32) {
    (pos as i32 % W, pos as i32 / W)
}

/// `NEIGHBORS[c][dir]`: the cell next to `c` in direction `dir`, `OFF_GRID` outside.
/// Built at compile time: `neighbor` is on the hot path of every blast and move.
const OFF_GRID: u8 = u8::MAX;
static NEIGHBORS: [[u8; 5]; N] = {
    let mut t = [[OFF_GRID; 5]; N];
    let mut c = 0;
    while c < N {
        let (x, y) = ((c as i32) % W, (c as i32) / W);
        let mut d = 0;
        while d < 5 {
            let (nx, ny) = (x + DIRS[d].0, y + DIRS[d].1);
            if nx >= 0 && nx < W && ny >= 0 && ny < H {
                t[c][d] = (ny * W + nx) as u8;
            }
            d += 1;
        }
        c += 1;
    }
    t
};

/// Cell next to `pos` in direction `dir` (0 = `pos` itself), `None` outside the grid.
#[inline]
pub fn neighbor(pos: u8, dir: usize) -> Option<u8> {
    let n = NEIGHBORS[pos as usize][dir];
    (n != OFF_GRID).then_some(n)
}

impl State {
    pub fn empty() -> State {
        let p = Player { pos: 0, bombs_left: 1, range: 3, alive: true };
        let gone = Player { alive: false, ..p };
        // Two players by default (tests); the input parser sets who is really in the game.
        State {
            walls: [false; N],
            boxes: [false; N],
            items: [0; N],
            bombs: [Bomb::default(); MAX_BOMBS],
            bomb_count: 0,
            bomb_cells: Bits::EMPTY,
            players: [p, p, gone, gone],
            scored: [0; P],
            doomed: Bits::EMPTY,
        }
    }

    pub fn bombs(&self) -> &[Bomb] {
        &self.bombs[..self.bomb_count]
    }

    /// Puts a bomb on the map (input parsing, tests, `act`). Ignored past `MAX_BOMBS`.
    pub fn add_bomb(&mut self, b: Bomb) {
        if self.bomb_count < MAX_BOMBS {
            self.bomb_cells.set(b.pos);
            self.bombs[self.bomb_count] = b;
            self.bomb_count += 1;
        }
    }

    #[inline]
    pub fn bomb_at(&self, pos: u8) -> bool {
        self.bomb_cells.has(pos)
    }

    pub fn bomb_cells(&self) -> Bits {
        self.bomb_cells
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

    /// Cells hit by a bomb at `pos` with `range` (see `for_blast`).
    pub fn blast(&self, pos: u8, range: u8) -> Bits {
        let mut area = Bits::EMPTY;
        self.for_blast(pos, range, |c| area.set(c));
        area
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
        let n = self.bomb_count;
        for b in &mut self.bombs[..n] {
            b.timer = b.timer.saturating_sub(1);
        }
        if !self.bombs[..n].iter().any(|b| b.timer == 0) {
            return [0; P];
        }
        let mut exploded: u64 = 0;
        let mut stack = [0usize; MAX_BOMBS];
        let mut sp = 0;
        for (i, b) in self.bombs[..n].iter().enumerate() {
            if b.timer == 0 {
                exploded |= 1 << i;
                stack[sp] = i;
                sp += 1;
            }
        }
        // hit[k] = cells hit by an explosion of player k's bombs.
        let mut hit = [Bits::EMPTY; P];
        while sp > 0 {
            sp -= 1;
            let b = self.bombs[stack[sp]];
            let area = self.blast(b.pos, b.range);
            hit[b.owner as usize] |= area;
            // Chain: every bomb inside the blast goes off this round too.
            for (j, other) in self.bombs[..n].iter().enumerate() {
                if exploded & (1 << j) == 0 && area.has(other.pos) {
                    exploded |= 1 << j;
                    stack[sp] = j;
                    sp += 1;
                }
            }
        }
        let all = hit[0] | hit[1] | hit[2] | hit[3];
        // Any explosion eliminates the players it hits, the bomb's owner included.
        for pl in &mut self.players {
            if all.has(pl.pos) {
                pl.alive = false;
            }
        }
        let mut gains = [0i32; P];
        for c in all.iter() {
            if self.boxes[c as usize] {
                for (p, g) in gains.iter_mut().enumerate() {
                    *g += hit[p].has(c) as i32;
                }
                self.doomed.set(c);
            } else {
                self.items[c as usize] = 0; // floor item destroyed
            }
        }
        // Exploded bombs (timer 0) keep their cell until the end of `act()`.
        for (i, b) in self.bombs[..n].iter_mut().enumerate() {
            if exploded & (1 << i) != 0 {
                b.timer = 0;
            }
        }
        for p in 0..P {
            self.scored[p] += gains[p];
        }
        gains
    }

    /// Round phase 2: all players act simultaneously (`actions` indexed by player id).
    /// Returns the kind of item picked up per player (`ITEM_RANGE`, `ITEM_BOMB`, 0 = none).
    pub fn act(&mut self, actions: [usize; P]) -> [u8; P] {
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
        let mut picked = [0u8; P];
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
            picked[p] = self.items[c];
        }
        for p in (0..P).filter(|&p| self.players[p].alive) {
            let c = self.players[p].pos as usize;
            if !self.boxes[c] {
                self.items[c] = 0;
            }
        }
        for c in std::mem::take(&mut self.doomed).iter() {
            self.boxes[c as usize] = false; // its item (if any) now lies on the floor
        }
        // Exploded bombs leave and go back to their owner only now (order kept).
        let before = self.bomb_count;
        let mut kept = 0;
        for i in 0..before {
            let b = self.bombs[i];
            if b.timer == 0 {
                self.players[b.owner as usize].bombs_left += 1;
            } else {
                self.bombs[kept] = b;
                kept += 1;
            }
        }
        self.bomb_count = kept;
        if kept != before {
            // Rebuilt rather than cleared bit by bit: a cell may still hold another bomb.
            self.bomb_cells = self.bombs().iter().fold(Bits::EMPTY, |mut acc, b| {
                acc.set(b.pos);
                acc
            });
        }
        for b in placed.into_iter().flatten() {
            self.add_bomb(b);
        }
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
}

mod heuristic {
//! Positional potential used at search leaves: how good is a player's spot
//! for bombing boxes soon? (The old greedy bot's scoring, as a function.)

use crate::bitboard::{Bits, ALL};
use crate::game::{State, P, W};

/// Distance of unreachable cells.
#[cfg(test)]
pub const FAR: u8 = u8::MAX;

/// Most cells a blast can travel from its bomb on this grid.
const MAX_STEPS: usize = W as usize - 1;

/// Leaf bitboards: walkable cells, and per blast length k and direction (`DIRS[1..5]`) the
/// cells whose blast that way hits a box within k cells (`State::for_blast` rules: a box,
/// item or bomb stops it, a wall stops it before). Built once per leaf for every player.
pub struct BoxRays {
    pub walkable: Bits,
    boxes: Bits,
    hit: [[Bits; 4]; MAX_STEPS + 1],
}

impl BoxRays {
    pub fn new(s: &State) -> BoxRays {
        let (mut boxes, mut walls, mut items) = (Bits::EMPTY, Bits::EMPTY, Bits::EMPTY);
        for c in 0..s.walls.len() {
            if s.boxes[c] {
                boxes.set(c as u8);
            } else if s.walls[c] {
                walls.set(c as u8);
            } else if s.items[c] != 0 {
                items.set(c as u8);
            }
        }
        let bombs = s.bomb_cells();
        let walkable = ALL.minus(boxes | walls | bombs);
        let open = walkable.minus(items);
        // A blast length of range - 1 is enough for the widest range of a living player.
        let longest = s.players.iter().filter(|p| p.alive).map(|p| p.range as usize).max().unwrap_or(1);
        let mut hit = [[Bits::EMPTY; 4]; MAX_STEPS + 1];
        for k in 1..longest.clamp(1, MAX_STEPS + 1) {
            for d in 0..4 {
                hit[k][d] = (boxes | (open & hit[k - 1][d])).pull(d + 1);
            }
        }
        BoxRays { walkable, boxes, hit }
    }

    /// Boxes hit by a bomb of `range` at `c`.
    pub fn boxes_hit(&self, c: u8, range: u8) -> i32 {
        let k = (range as usize).saturating_sub(1).min(MAX_STEPS);
        self.boxes.has(c) as i32 + self.hit[k].iter().filter(|m| m.has(c)).count() as i32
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
    let walkable = rays.walkable;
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
                let boxes = rays.boxes_hit(c, range);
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
}

mod reward {
//! Score bookkeeping of one search iteration: what every simulated player earned
//! (boxes, items, eliminations, leaf heuristics) and the reward backed up from it.

use crate::game::{State, ITEM_BOMB, P};
use crate::heuristic::{potentials, BoxRays};
use crate::search_config::SearchConfig;

const REWARD_SCALE: f32 = 0.2;
/// `died_at` of a player that was not eliminated.
const ALIVE: u8 = u8::MAX;

pub struct Tally {
    /// Per-player score in boxes: boxes + items - death penalty, discounted by turn.
    score: [f32; P],
    /// Round of elimination (`ALIVE` if none) and its discounted penalty, for `cfg.trade`.
    died_at: [u8; P],
    penalty: [f32; P],
    /// Discounted value of the items each player picked in this iteration (`cfg.item_void`).
    picked: [f32; P],
    discount: f32,
}

impl Tally {
    pub fn new() -> Tally {
        Tally { score: [0.0; P], died_at: [ALIVE; P], penalty: [0.0; P], picked: [0.0; P], discount: 1.0 }
    }

    /// Credits what `State::explode` just did in `round`: boxes (`gains`), eliminations
    /// (players of `was_alive` no longer alive in `s`) and the last-one-standing bonus.
    pub fn explosions(&mut self, cfg: &SearchConfig, s: &State, was_alive: &[bool; P], gains: &[i32; P], round: usize) {
        let discount = self.discount;
        let died = |p: &usize| was_alive[*p] && !s.players[*p].alive;
        let alive = was_alive.iter().filter(|&&a| a).count();
        // Box counts before this explosion: `explode` has already added `gains`.
        let before: [i32; P] = std::array::from_fn(|p| s.scored[p] - gains[p]);
        for p in 0..P {
            if gains[p] != 0 {
                let per_box = box_value(cfg, alive, behind_leader(&before, was_alive, p));
                self.score[p] += discount * per_box * gains[p] as f32;
            }
            if died(&p) {
                self.score[p] -= discount * cfg.death_value;
                self.died_at[p] = round as u8;
                self.penalty[p] = discount * cfg.death_value;
                if cfg.item_void {
                    // A dead player gets no use of its items: without this, items on the
                    // way to a dead end paid for the death (game 929854019, turn 46).
                    self.score[p] -= self.picked[p];
                    self.picked[p] = 0.0;
                }
            }
        }
        if cfg.mutual_value > 0.0 && (0..P).filter(died).count() > 1 {
            // Players eliminated in the same round are ranked by boxes: without this
            // their death penalties cancel out and trading lives looks free when behind.
            let best = (0..P).filter(died).map(|p| s.scored[p]).max().unwrap_or(0);
            for p in (0..P).filter(died).filter(|&p| s.scored[p] < best) {
                self.score[p] -= discount * cfg.mutual_value;
            }
        }
        if s.alive_count() <= 1 && was_alive.iter().filter(|&&a| a).count() > 1 {
            // The last elimination: the one left standing wins the real game.
            for p in (0..P).filter(|&p| s.players[p].alive) {
                self.score[p] += discount * cfg.win_value;
            }
        }
    }

    /// Credits the items `State::act` just handed out (`picked`: item kind per player, 0 = none).
    pub fn items(&mut self, cfg: &SearchConfig, s: &State, picked: &[u8; P]) {
        for p in (0..P).filter(|&p| picked[p] != 0) {
            let worth = self.discount * item_worth(cfg, s, p, picked[p]);
            self.score[p] += worth;
            self.picked[p] += worth;
        }
    }

    pub fn end_round(&mut self, cfg: &SearchConfig) {
        self.discount *= cfg.gamma;
    }

    /// Leaf of a game still going on after the last simulated round: the bombs left
    /// on the map and each player's position are worth something too.
    pub fn leaf(&mut self, cfg: &SearchConfig, mut s: State) {
        // Let bombs still ticking go off so their boxes are credited. Players stand
        // still here, so being hit costs no death penalty (they could still dodge in
        // reality); it only costs the potential below. The potential counts boxes too.
        // Box values are taken at the leaf, before these last explosions.
        let alive: [bool; P] = std::array::from_fn(|p| s.players[p].alive);
        let count = s.alive_count();
        let per_box: [f32; P] = std::array::from_fn(|p| box_value(cfg, count, behind_leader(&s.scored, &alive, p)));
        #[cfg(feature = "profile")]
        let t = crate::search::probe::now();
        for _ in 0..8 {
            if s.bombs().is_empty() {
                break;
            }
            let gains = s.explode();
            for p in 0..P {
                self.score[p] += self.discount * per_box[p] * gains[p] as f32;
            }
            s.act([0; P]);
        }
        #[cfg(feature = "profile")]
        let t = {
            crate::search::probe::add(11, t);
            crate::search::probe::now()
        };
        let rays = BoxRays::new(&s);
        #[cfg(feature = "profile")]
        let t = {
            crate::search::probe::add(12, t);
            crate::search::probe::now()
        };
        // `contest` < 1: spots a rival reaches first are worth less (versions/v4/experiments/contest).
        let potential = potentials(&s, &rays, cfg.contest);
        for p in (0..P).filter(|&p| s.players[p].alive) {
            self.score[p] += self.discount * per_box[p] * cfg.potential_weight * potential[p];
        }
        #[cfg(feature = "profile")]
        crate::search::probe::add(13, t);
    }

    /// Reward per player of `in_game` (0 for the others): own score minus the mean
    /// score of the other players in the game (zero-sum with two players).
    pub fn rewards(&self, cfg: &SearchConfig, in_game: &[bool; P]) -> [f32; P] {
        let players = in_game.iter().filter(|&&g| g).count().max(2) as f32;
        let total: f32 = (0..P).filter(|&p| in_game[p]).map(|p| self.score[p]).sum();
        std::array::from_fn(|p| {
            if !in_game[p] {
                return 0.0;
            }
            // Without trades, opponents eliminated with p don't count as dead for p.
            let traded: f32 = if cfg.trade || self.died_at[p] == ALIVE {
                0.0
            } else {
                (0..P).filter(|&q| q != p && in_game[q] && self.died_at[q] == self.died_at[p]).map(|q| self.penalty[q]).sum()
            };
            REWARD_SCALE * (self.score[p] - (total + traded - self.score[p]) / (players - 1.0))
        })
    }
}

/// Box gap at which the `box_lead` term reaches its full weight.
const LEAD_SPAN: i32 = 5;

/// Value of one box, in the units of every other reward term (items, death...), for a
/// player `behind` boxes behind the best other living player (negative when ahead), with
/// `alive` players in the game:
/// - `box_slope` per player beyond 2: boxes decide the ranking among survivors, and with
///   more players a box taken by one is one fewer for each of the others;
/// - `box_lead` times the gap over `LEAD_SPAN` (clamped to +-1): above 0, boxes are worth
///   more when behind the leader and less when leading.
///
/// Never below 0.1. With both weights at 0 a box is worth 1.
pub fn box_value(cfg: &SearchConfig, alive: usize, behind: i32) -> f32 {
    let lead = cfg.box_lead * behind.clamp(-LEAD_SPAN, LEAD_SPAN) as f32 / LEAD_SPAN as f32;
    (1.0 + cfg.box_slope * alive.saturating_sub(2) as f32 + lead).max(0.1)
}

/// Boxes `p` trails the best other player of `alive` by (`scored` counts); 0 when alone.
fn behind_leader(scored: &[i32; P], alive: &[bool; P], p: usize) -> i32 {
    (0..P).filter(|&q| q != p && alive[q]).map(|q| scored[q] - scored[p]).max().unwrap_or(0)
}

/// Every player starts with this range and bomb capacity (`item_balance` counts upgrades from them).
const START_RANGE: i32 = 3;
const START_BOMBS: i32 = 1;
/// Bounds of the `item_balance` factor.
const BALANCE_MIN: f32 = 0.25;
const BALANCE_MAX: f32 = 2.0;
/// Boxes left below which `item_scarcity` starts to cut item values (maps start with 30-65).
const SCARCITY_BOXES: f32 = 20.0;

/// Value of the item of kind `kind` that `p` just picked (its effect already applied).
fn item_worth(cfg: &SearchConfig, s: &State, p: usize, kind: u8) -> f32 {
    let pl = &s.players[p];
    let on_map = s.bombs().iter().filter(|b| b.owner as usize == p).count() as i32;
    let (capacity, range) = (pl.bombs_left as i32 + on_map, pl.range as i32);
    // Capacity and range before this pickup.
    let (cap_before, range_before) = if kind == ITEM_BOMB { (capacity - 1, range) } else { (capacity, range - 1) };
    // `item_balance`: range upgrades minus bomb upgrades so far; a lead in range makes bomb
    // items worth more and range items less (and the other way round).
    let lean = ((range_before - START_RANGE) - (cap_before - START_BOMBS)) as f32;
    let (value, cap, extra, before, sign) = if kind == ITEM_BOMB {
        (cfg.bomb_item, cfg.bomb_cap, cfg.bomb_extra, cap_before, 1.0)
    } else {
        (cfg.range_item, cfg.range_cap, cfg.range_extra, range_before, -1.0)
    };
    let balance = (1.0 + sign * cfg.item_balance * lean).clamp(BALANCE_MIN, BALANCE_MAX);
    let mut value = if cfg.item_balance > 0.0 { value * balance } else { value };
    if cfg.item_curve {
        // Diminishing returns on what we already have: x1/capacity for a bomb item, x3/range for
        // a range item (both x1 for the first pickup from the start values).
        let have = if kind == ITEM_BOMB { cap_before as f32 / START_BOMBS as f32 } else { range_before as f32 / START_RANGE as f32 };
        value /= have.max(1.0);
    }
    if cfg.item_scarcity > 0.0 {
        // Items only help to blow up the boxes still there: x(boxes left / 20)^p below 20 boxes.
        let left = s.boxes.iter().filter(|&&b| b).count() as f32;
        value *= (left / SCARCITY_BOXES).min(1.0).powf(cfg.item_scarcity);
    }
    if cap > 0 && before >= cap as i32 {
        value * extra
    } else {
        value
    }
}
}

mod rng {
//! Xorshift64 generator of the search, and the bit picking it shares with the rollout policy.

pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed | 1) // xorshift must not start at 0
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// Uniform pick among the set bits of a non-empty mask.
    pub fn pick(&mut self, mask: u16) -> usize {
        let k = (self.next_u64() % mask.count_ones() as u64) as u32;
        nth_set_bit(mask, k)
    }
}

/// Index of the `k`-th (0-based) set bit of `mask`, which must have more than `k` bits set.
pub fn nth_set_bit(mask: u16, k: u32) -> usize {
    let mut m = mask;
    for _ in 0..k {
        m &= m - 1;
    }
    m.trailing_zeros() as usize
}
}

mod rollout {
//! Rollout policy used once a player is out of its search tree.
//!
//! Pure random play is suicidal once bombs hurt their owner: half the random
//! actions place a bomb and random walks rarely leave its blast. This policy
//! steps out of every bomb's blast when it can and only bombs occasionally.

use crate::bitboard::Bits;
use crate::game::{neighbor, State, N};
use crate::rng::nth_set_bit;
use crate::rollout_targets::hits_fresh_box;

/// Cells inside the blast of any bomb on the map (whatever its timer).
pub fn danger_map(s: &State) -> Bits {
    s.bombs().iter().fold(Bits::EMPTY, |acc, b| acc | s.blast(b.pos, b.range))
}

/// Directions (of `moves`, a mask of legal moves of a player at `pos`) that start a
/// shortest walk to a walkable cell out of danger, over walkable cells; 0 if none.
/// The plain rollout steps to any neighbor out of danger, so inside a blast it wanders
/// into dead ends: the simulated opponent then dies far more often than the real one
/// (option D, plans/reports/brainstorm-261127-2016-duel-self-sealing.md, finding 3).
///
/// Called only when no neighbor is safe. A breadth-first search from the move targets
/// that carries the set of first moves reaching each cell first, stopped at the first
/// layer holding a safe cell: usually a handful of cells, not the whole map.
pub fn escape_moves(s: &State, pos: u8, moves: u16, danger: &Bits) -> u16 {
    let mut first = [0u16; N]; // first moves reaching the cell at its BFS depth
    let mut depth = [u8::MAX; N];
    let mut layer = [0u8; N];
    let mut len = 0;
    for dir in (0..5).filter(|&d| moves & (1 << d) != 0) {
        let Some(n) = neighbor(pos, dir) else { continue };
        // "Stay" keeps us on `pos`, which a bomb under us makes unwalkable.
        if !s.walkable(n) {
            continue;
        }
        if depth[n as usize] == u8::MAX {
            depth[n as usize] = 0;
            layer[len] = n;
            len += 1;
        }
        first[n as usize] |= 1 << dir;
    }
    let mut next = [0u8; N];
    for d in 0..N as u8 {
        if len == 0 {
            return 0;
        }
        let found = layer[..len].iter().filter(|&&c| !danger.has(c)).fold(0, |acc, &c| acc | first[c as usize]);
        if found != 0 {
            return found;
        }
        let mut next_len = 0;
        for &c in &layer[..len] {
            for dir in 1..5 {
                let Some(n) = neighbor(c, dir) else { continue };
                if depth[n as usize] == u8::MAX && s.walkable(n) {
                    depth[n as usize] = d + 1;
                    next[next_len] = n;
                    next_len += 1;
                }
                if depth[n as usize] == d + 1 {
                    first[n as usize] |= first[c as usize];
                }
            }
        }
        layer[..next_len].copy_from_slice(&next[..next_len]);
        len = next_len;
    }
    0
}

/// How rollout players choose (see `rollout_action`).
pub struct Policy<'a> {
    /// A player with no safe neighbor steps toward the nearest safe cell (`escape_moves`).
    pub escape: bool,
    pub bomb_odds: u64,
    /// Box seeking: this player's `rollout_targets::box_distance` map, the bomb odds on a
    /// cell whose blast hits a fresh box, and how many times in 4 a nearer step is taken.
    pub seek: Option<(&'a [u8; N], u64, u64)>,
}

/// Picks a rollout action for player `p`: a random legal move whose target cell
/// is out of danger (any legal move if none is), plus a bomb 1 time in `bomb_odds`.
/// With `escape`, a player with no safe neighbor steps toward the nearest safe cell
/// (`escape_moves`) instead of at random. With `seek`, a safe step that gets closer to
/// a box target is taken `share` times in 4, and a bomb hitting a fresh box is placed
/// 1 time in its odds.
pub fn rollout_action(s: &State, p: usize, danger: &Bits, policy: &Policy, rnd: u64) -> usize {
    let mask = s.legal_mask(p);
    let pos = s.players[p].pos;
    let mut safe = 0u16;
    let mut moves = 0u16;
    for dir in 0..5 {
        if mask & (1 << dir) == 0 {
            continue;
        }
        moves |= 1 << dir;
        if let Some(n) = neighbor(pos, dir) {
            if !danger.has(n) {
                safe |= 1 << dir;
            }
        }
    }
    let closer = if safe == 0 && policy.escape { escape_moves(s, pos, moves, danger) } else { 0 };
    let mut pool = if safe != 0 {
        safe
    } else if closer != 0 {
        closer
    } else {
        moves
    };
    let mut odds = policy.bomb_odds;
    if let Some((dist, box_odds, share)) = policy.seek {
        let here = dist[pos as usize];
        let nearer = (1..5)
            .filter(|&d| safe & (1 << d) != 0)
            .filter(|&d| neighbor(pos, d).is_some_and(|n| dist[n as usize] < here))
            .fold(0u16, |m, d| m | (1 << d));
        // `>= 4 - share`: share 3 takes 1..=3, as the first version did (`!= 0`).
        if nearer != 0 && (rnd >> 48) & 3 >= 4u64.saturating_sub(share) {
            pool = nearer;
        }
        if hits_fresh_box(s, pos, s.players[p].range, danger) {
            odds = box_odds;
        }
    }
    let dir = nth_set_bit(pool, ((rnd >> 8) % pool.count_ones() as u64) as u32);
    let legal = mask & (1 << (dir + 5)) != 0;
    #[allow(clippy::manual_is_multiple_of)] // `is_multiple_of` is too new for CodinGame's rustc
    let bomb = legal && rnd % odds == 0;
    dir + if bomb { 5 } else { 0 }
}
}

mod rollout_targets {
//! Box targets for the box-seeking rollout (option F, `SearchConfig::rollout_boxes`).
//!
//! Legend losses are mostly box races (78% of them: alive at the end, fewer boxes), yet a
//! rollout player out of danger walks at random and bombs at random. With this it walks
//! toward a cell whose blast would hit a box no bomb targets yet, and bombs there.

use crate::bitboard::Bits;
use crate::game::{neighbor, State, N};

/// Not reachable from any target cell.
pub const FAR: u8 = u8::MAX;

/// Whether a bomb of `range` at `pos` would hit a box outside `danger` (the blast of the
/// bombs already on the map): a box nobody targets yet.
pub fn hits_fresh_box(s: &State, pos: u8, range: u8, danger: &Bits) -> bool {
    let mut hit = false;
    s.for_blast(pos, range, |c| hit |= s.boxes[c as usize] && !danger.has(c));
    hit
}

/// Walking distance, over cells walkable in `s`, from each cell to the nearest cell where
/// a bomb of `range` hits a fresh box (`hits_fresh_box`); `FAR` where none is reachable.
/// Computed once per search at the root: boxes change slowly over a rollout.
pub fn box_distance(s: &State, range: u8, danger: &Bits) -> [u8; N] {
    let mut dist = [FAR; N];
    let mut queue = [0u8; N];
    let mut len = 0;
    for c in 0..N as u8 {
        if s.walkable(c) && hits_fresh_box(s, c, range, danger) {
            dist[c as usize] = 0;
            queue[len] = c;
            len += 1;
        }
    }
    let mut head = 0;
    while head < len {
        let c = queue[head];
        head += 1;
        for dir in 1..5 {
            let Some(n) = neighbor(c, dir) else { continue };
            if dist[n as usize] == FAR && s.walkable(n) {
                dist[n as usize] = dist[c as usize] + 1;
                queue[len] = n;
                len += 1;
            }
        }
    }
    dist
}
}

mod search {
//! Smitsimax: decoupled MCTS for simultaneous moves.
//!
//! Each player has its own tree over its own actions. Every iteration both
//! players pick an action by UCB1 in their own tree (random rollout once out of
//! tree), the joint actions are simulated, and each player backs up its own
//! reward: its score minus the mean score of the others (zero-sum for 2 players).
//! Each opponent's most visited root action is our prediction of its move.

use crate::escape::{sealed_mask, trapped_mask};
use crate::game::{State, ACTIONS, N, P};
use crate::reward::Tally;
use crate::rng::Rng;
use crate::rollout::{danger_map, rollout_action, Policy};
use crate::rollout_targets::{box_distance, FAR};
use crate::search_config::{SearchConfig, MAX_DEPTH};
use crate::search_profiles::Profiles;
use crate::search_tree::{ln_table, Tree, OUT};
use crate::turn_diff::{infer_action, same_round};
use std::time::Instant;

#[cfg(feature = "profile")]
#[path = "search_probe.rs"]
pub mod probe;

/// `timed!(k, expr)`: with `--features profile`, adds the cycles of `expr` to section `k`
/// of `probe::NAMES`; otherwise just `expr`.
macro_rules! timed {
    ($k:expr, $e:expr) => {{
        #[cfg(feature = "profile")]
        let t = probe::now();
        let r = $e;
        #[cfg(feature = "profile")]
        probe::add($k, t);
        r
    }};
}

pub struct SearchResult {
    /// Best action per player id (most visited at the root).
    pub actions: [usize; P],
    pub iterations: u32,
}

/// How long a search may run.
#[derive(Clone, Copy)]
pub enum Budget {
    /// Wall clock (the real bot).
    Until(Instant),
    /// Fixed iteration count (the local arena: reproducible, load-independent).
    #[allow(dead_code)] // used by the arena binary
    Iterations(u32),
}

pub struct Search {
    trees: [Tree; P],
    rng: Rng,
    profiles: Profiles,
    /// The profile of the current `run` (chosen from its root).
    cfg: SearchConfig,
    /// With `tree_reuse`: the last root and who was in the game there.
    prev: Option<(State, [bool; P])>,
    /// Actions returned by the last `run`.
    last: [usize; P],
    /// With `rollout_boxes`: each player's `box_distance` map at the root.
    box_dist: [[u8; N]; P],
    /// Our player id (for `box_who`); 0 until `set_me`.
    me: usize,
    /// `search_tree::ln_table`, shared by the trees.
    ln: Vec<f32>,
}

/// Where each player stands in its tree during one iteration.
struct Walk {
    /// Current node, `OUT` without a tree or once out of it.
    node: [u32; P],
    expanded: [bool; P],
    /// (node, action) pairs to back the reward up to.
    path: [[(u32, u8); MAX_DEPTH]; P],
    len: [usize; P],
}

impl Search {
    pub fn new(seed: u64, profiles: Profiles) -> Search {
        let trees = std::array::from_fn(|_| Tree::new());
        Search { trees, rng: Rng::new(seed), profiles, cfg: profiles.crowd, prev: None, last: [0; P], box_dist: [[FAR; N]; P], me: 0, ln: ln_table() }
    }

    /// Tells the search which player is ours (only `box_who` uses it).
    pub fn set_me(&mut self, me: usize) {
        self.me = me;
    }

    /// Searches from `root`. Every living player gets a tree, so the result holds our
    /// best move and the predicted move of every opponent alike.
    pub fn run(&mut self, root: &State, budget: Budget) -> SearchResult {
        let cfg = self.profiles.for_root(root);
        let in_game: [bool; P] = std::array::from_fn(|p| root.players[p].alive);
        // Computed first so that their cost comes out of the budget.
        let reused = cfg.tree_reuse && self.reroot(root, &in_game, &cfg);
        if !reused {
            for tree in &mut self.trees {
                tree.reset();
            }
        }
        self.cfg = cfg;
        self.prev = cfg.tree_reuse.then(|| (root.clone(), in_game));
        if cfg.rollout_boxes {
            let danger = danger_map(root);
            for p in (0..P).filter(|&p| in_game[p]) {
                self.box_dist[p] = box_distance(root, root.players[p].range, &danger);
            }
        }
        let sealed: [u16; P] = std::array::from_fn(|p| if cfg.seal_veto && in_game[p] { sealed_mask(root, p, cfg.seal_trade) } else { 0 });

        let mut iterations = 0u32;
        loop {
            let done = match budget {
                // Check the clock every 32 iterations. (`is_multiple_of` is too new for CodinGame's rustc.)
                #[allow(clippy::manual_is_multiple_of)]
                Budget::Until(deadline) => iterations % 32 == 0 && Instant::now() >= deadline,
                Budget::Iterations(n) => iterations >= n,
            };
            if done {
                break;
            }
            timed!(10, self.iterate(root, &in_game));
            iterations += 1;
        }
        let mut actions: [usize; P] = std::array::from_fn(|p| self.trees[p].choose_root_action(sealed[p], self.cfg.pick_share));
        // `trap_veto`, ours only (a few ms, after the search so that the others' predicted
        // moves are known for `trap_predicted`).
        let me = self.me;
        if cfg.trap_veto && in_game[me] {
            let predicted = cfg.trap_predicted.then_some(actions);
            let trapped = trapped_mask(root, me, cfg.trap_reach, predicted);
            actions[me] = self.trees[me].choose_root_action(sealed[me] | trapped, self.cfg.pick_share);
        }        self.last = actions;
        SearchResult { actions, iterations }
    }

    /// Moves every tree to the subtree of the action its player really played since the
    /// last `run`, when `root` is the round that followed it (same profile, same players
    /// in the game, and the simulator replays the inferred moves into `root`).
    fn reroot(&mut self, root: &State, in_game: &[bool; P], cfg: &SearchConfig) -> bool {
        let Some((before, was_in)) = &self.prev else { return false };
        if was_in != in_game || self.cfg != *cfg {
            return false;
        }
        let acts: [usize; P] = std::array::from_fn(|p| if in_game[p] { infer_action(before, root, p) } else { 0 });
        let mut sim = before.clone();
        sim.step(acts);
        if !same_round(&sim, root) {
            return false;
        }
        // A tree's statistics hold for the others' predicted moves (their most played
        // ones): keep it only when everyone else played those.
        let predicted = |q: usize| !in_game[q] || acts[q] == self.last[q];
        for p in 0..P {
            if in_game[p] && (0..P).filter(|&q| q != p).all(predicted) {
                self.trees[p].reroot(acts[p], root.legal_mask(p), cfg.reuse_keep);
            } else {
                self.trees[p].reset();
            }
        }
        true
    }

    /// Root statistics of player `p` after `run`: (visits, mean reward) per action slot.
    #[allow(dead_code)] // used by the replay binary
    pub fn root_stats(&self, p: usize) -> [(u32, f32); ACTIONS] {
        self.trees[p].root_stats()
    }

    /// One iteration; players with `in_game[p] == false` (dead at the root) get no
    /// tree and no reward.
    fn iterate(&mut self, root: &State, in_game: &[bool; P]) {
        let cfg = self.cfg;
        let (mut s, mut walk) = timed!(0, {
            let walk = Walk {
                node: std::array::from_fn(|p| if in_game[p] { 0 } else { OUT }),
                expanded: [false; P],
                path: [[(0u32, 0u8); MAX_DEPTH]; P],
                len: [0; P],
            };
            (root.clone(), walk)
        });
        let mut tally = Tally::new();
        // See `SearchConfig::play_on`.
        let play_on = cfg.play_on && root.alive_count() <= 2;
        let mut game_over = false;
        // With `tree_reuse`: rewards so far at the start of each round and its discount.
        // A node of round k is credited what was earned from round k on, undiscounted to
        // round k, so its value still holds once it becomes the root of the next search.
        let mut before = [([0f32; P], 1f32); MAX_DEPTH];
        let mut discount = 1f32;
        for round in 0..cfg.depth {
            if let Some(slot) = before.get_mut(round).filter(|_| cfg.tree_reuse && round > 0) {
                *slot = (tally.rewards(&cfg, in_game), discount);
            }
            discount *= cfg.gamma;
            let was_alive: [bool; P] = std::array::from_fn(|p| s.players[p].alive);
            let gains = timed!(1, s.explode());
            timed!(2, tally.explosions(&cfg, &s, &was_alive, &gains, round));
            let alive = s.alive_count();
            if alive == 0 || (alive == 1 && !play_on) {
                game_over = true; // last one standing wins; ties decided by boxes
                break;
            }
            let acts = self.choose_actions(&s, &mut walk);
            let picked = timed!(6, s.act(acts));
            timed!(7, {
                tally.items(&cfg, &s, &picked);
                tally.end_round(&cfg);
            });
        }
        if !game_over {
            timed!(8, tally.leaf(&cfg, s));
        }
        #[cfg(feature = "profile")]
        let t_backup = probe::now();
        let rewards = tally.rewards(&cfg, in_game);
        for p in (0..P).filter(|&p| in_game[p]) {
            let path = &walk.path[p][..walk.len[p]];
            if cfg.tree_reuse {
                for (k, &(n, a)) in path.iter().enumerate() {
                    let (earned, d) = before[k];
                    self.trees[p].add(n, a, (rewards[p] - earned[p]) / d);
                }
            } else {
                self.trees[p].backup(path, rewards[p]);
            }
        }
        #[cfg(feature = "profile")]
        probe::add(9, t_backup);
    }

    /// Everyone's action for this round of an iteration: by UCB for players still in
    /// their tree (recorded on `walk`), by the rollout policy once out of it.
    /// Players dead in the simulation stand still.
    fn choose_actions(&mut self, s: &State, walk: &mut Walk) -> [usize; P] {
        let cfg = self.cfg;
        let mut acts = [0usize; P];
        // Only the rollout policy of a living player needs the danger map (players out of
        // the game have no tree either, so `OUT` alone would compute it every round).
        let danger = (0..P).any(|p| walk.node[p] == OUT && s.players[p].alive).then(|| timed!(3, danger_map(s)));
        for p in 0..P {
            if walk.node[p] == OUT {
                acts[p] = match &danger {
                    Some(d) if s.players[p].alive => {
                        let seeks = match cfg.box_who {
                            1 => p != self.me,
                            2 => p == self.me,
                            _ => true,
                        };
                        let seek = (cfg.rollout_boxes && seeks).then(|| (&self.box_dist[p], cfg.box_odds, cfg.box_share));
                        let policy = Policy { escape: cfg.rollout_escape, bomb_odds: cfg.bomb_odds, seek };
                        timed!(4, rollout_action(s, p, d, &policy, self.rng.next_u64()))
                    }
                    _ => 0,
                };
                continue;
            }
            #[cfg(feature = "profile")]
            let t_select = probe::now();
            let mask = s.legal_mask(p);
            // `opp_noise`: an opponent in its tree sometimes plays a random legal move, so our
            // plan does not bet on a prediction that real opponents follow ~half the time.
            let noisy = p != self.me && cfg.opp_noise > 0.0 && unit(self.rng.next_u64()) < cfg.opp_noise;
            let a = if noisy { self.rng.pick(mask) } else { timed!(14, self.trees[p].select(walk.node[p], mask, cfg.ucb_c, &self.ln, &mut self.rng)) };
            acts[p] = a;
            walk.path[p][walk.len[p]] = (walk.node[p], a as u8);
            walk.len[p] += 1;
            walk.node[p] = self.trees[p].descend(walk.node[p], a, &mut walk.expanded[p]);
            #[cfg(feature = "profile")]
            probe::add(5, t_select);
        }
        acts
    }
}

/// A random u64 as a uniform float in [0, 1).
fn unit(r: u64) -> f32 {
    (r >> 40) as f32 / (1u64 << 24) as f32
}
}

mod search_config {
//! Tunable search parameters. The sets the bot really plays are in
//! `search_profiles.rs`; `Default` here is their common base.

/// Upper bound for `depth` (sizes the per-iteration path buffers).
pub const MAX_DEPTH: usize = 24;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SearchConfig {
    /// Turns simulated per iteration.
    pub depth: usize,
    /// Per-turn discount: earlier gains are worth more.
    pub gamma: f32,
    /// UCB1 exploration constant.
    pub ucb_c: f32,
    /// Value of one picked bomb item, in boxes, while capacity (free bombs + own
    /// bombs on the map) is below `bomb_cap`.
    pub bomb_item: f32,
    /// Capacity from which a bomb item is worth `bomb_item * bomb_extra` (0 = no cap).
    /// Legend: win rate grows with capacity up to ~4, then stays flat.
    pub bomb_cap: u8,
    pub bomb_extra: f32,
    /// The same for range items (`range_cap` compares with the range before pickup).
    /// Legend: range 3 at round 50 wins 16%, 5 and more ~35% whatever the range.
    pub range_item: f32,
    pub range_cap: u8,
    pub range_extra: f32,
    /// Above 0: item values follow the gap between range and bomb upgrades (`reward::item_worth`):
    /// each range upgrade more than bomb upgrades makes a bomb item worth `item_balance` more
    /// (x1 + k * gap) and a range item that much less, within x0.25..x2. 0 = off.
    pub item_balance: f32,
    /// true: diminishing item values, x1/capacity for a bomb item and x3/range for a range item
    /// (values before the pickup; the caps still apply after).
    pub item_curve: bool,
    /// Above 0: items lose value as boxes run out, x(boxes left / 20)^p below 20 boxes. 0 = off.
    pub item_scarcity: f32,
    /// Extra penalty, in boxes, for dying in the same round as a player with more boxes.
    pub mutual_value: f32,
    /// Penalty for being eliminated, in boxes.
    pub death_value: f32,
    /// true: a player eliminated in a simulation loses the value of the items it picked
    /// in it (`reward::Tally`), so items no longer pay for a death.
    pub item_void: bool,
    /// false: a player's reward ignores the death penalty of opponents eliminated in
    /// the same round, so dying to take someone along is never worth it (crowded
    /// boards: a third player wins, game 929472188). true: lives can be traded.
    pub trade: bool,
    /// Bonus for the last player standing when the simulated game ends with
    /// eliminations, in boxes. Elimination order decides the real ranking whatever
    /// the boxes, and without it dying ends the simulation and freezes the
    /// opponent's score, which can make suicide look good when behind on boxes.
    pub win_value: f32,
    /// true, with at most 2 players alive at the root: the simulation goes on after
    /// the last elimination while anyone is alive, so the survivor keeps scoring.
    /// Without it the survivor's score is frozen, which made suicide look good when
    /// behind on boxes (game 928445002). Arena: 2 players 85-59 outright wins over
    /// 160 games, deaths 0.28 vs 0.50 per seat; with 4 players at the root it was
    /// slightly worse on average rank, hence the 2-player gate.
    pub play_on: bool,
    /// Extra value of a box per player alive beyond 2 (`reward::box_value`); 0 = a box is
    /// worth 1 whatever the player count.
    pub box_slope: f32,
    /// Weight of the gap to the best other player in a box's value (`reward::box_value`):
    /// above 0, boxes are worth more when behind; 0 = ignored.
    pub box_lead: f32,
    /// Weight of the leaf "bombing potential" heuristic.
    pub potential_weight: f32,
    /// Factor on a leaf bombing spot that a rival reaches strictly sooner (1 = off): with
    /// boxes scarce mid-game, a spot someone else gets to first is not ours.
    pub contest: f32,
    /// Chance that an opponent (not `Search::set_me`'s player) in its tree plays a random legal
    /// move instead of its UCB pick (0 = off). The opponent model predicts real Legend moves only
    /// ~50% of the time and is overconfident (versions/v5/experiments/opponent-model).
    pub opp_noise: f32,
    /// true: a player's root move skips actions that leave it no way out even if the
    /// others stand still (`escape.rs`), when another action keeps one.
    pub seal_veto: bool,
    /// With `seal_veto`: keep a sealing move when the duel opponent is doomed too and we
    /// end with more boxes (`escape::sealed_mask`).
    pub seal_trade: bool,
    /// true: our root move also skips actions after which a nearby opponent's bomb now or next
    /// round leaves us no way out (`escape::trapped_mask`), when another action is safe.
    pub trap_veto: bool,
    /// With `trap_veto`: opponents within this Manhattan distance are checked.
    pub trap_reach: i32,
    /// With `trap_veto`: only an opponent's predicted move (its most visited root action).
    pub trap_predicted: bool,
    /// Above 0: the root move is the best mean among the actions with at least this share
    /// of the top visit count (`Tree::choose_root_action`). 0 = most visited.
    pub pick_share: f32,
    /// true: a rollout player in danger with no safe neighbor steps toward the nearest
    /// safe cell (`rollout::escape_moves`) instead of at random.
    pub rollout_escape: bool,
    /// true: a rollout player out of danger walks toward a cell whose blast hits a box no
    /// bomb targets yet, and bombs there 1 time in `box_odds` (`rollout_targets.rs`).
    pub rollout_boxes: bool,
    pub box_odds: u64,
    /// With `rollout_boxes`: a nearer step is taken `box_share` times in 4 (0..=4).
    pub box_share: u64,
    /// With `rollout_boxes`: who seeks boxes. 0 = everyone, 1 = the opponents only,
    /// 2 = our player only (`Search::set_me`).
    pub box_who: u8,
    /// true: the next search starts from the subtree of the moves really played
    /// (`Tree::reroot`), and tree nodes keep the reward earned from their round on.
    pub tree_reuse: bool,
    /// Share of the reused visit counts kept (`Tree::reroot`).
    pub reuse_keep: f32,
    /// Rollouts place a bomb 1 time in `bomb_odds` (when legal).
    pub bomb_odds: u64,
}

impl Default for SearchConfig {
    fn default() -> SearchConfig {
        SearchConfig {
            depth: 15, // GA (logs/ga), was 16
            gamma: 0.975, // GA, was 0.95
            ucb_c: 0.618, // GA, was 0.8
            bomb_item: 1.344, // GA, was 1.5 (one value for both items)
            bomb_cap: 0,
            bomb_extra: 0.25,
            range_item: 1.344,
            range_cap: 0,
            range_extra: 0.25,
            item_balance: 0.0,
            item_curve: false,
            item_scarcity: 0.0,
            mutual_value: 0.0,
            death_value: 5.0, // Legend deaths with the GA's 3.291 (logs/battles): 4p 4% -> 18%
            item_void: false,
            trade: false,
            win_value: 0.0,
            play_on: true,
            box_slope: 0.0,
            box_lead: 0.0,
            potential_weight: 0.768, // GA, was 0.5
            contest: 1.0,
            opp_noise: 0.0,
            seal_veto: false,
            seal_trade: false,
            trap_veto: false,
            trap_reach: 6,
            trap_predicted: false,
            rollout_escape: false,
            rollout_boxes: false,
            box_odds: 2,
            box_share: 3,
            box_who: 0,
            tree_reuse: false,
            reuse_keep: 1.0,
            pick_share: 0.0,
            bomb_odds: 12, // GA, was 8
        }
    }
}

#[allow(dead_code)] // used by the arena and replay binaries
pub fn num<T: std::str::FromStr>(key: &str, value: &str) -> Result<T, String> {
    value.parse().map_err(|_| format!("bad value for {key}: `{value}`"))
}

#[allow(dead_code)] // used by the arena and replay binaries
impl SearchConfig {
    /// Sets one field by its spec name (`depth`, `death`, `opp_trees`, ...).
    pub fn set(&mut self, key: &str, value: &str) -> Result<(), String> {
        let c = self;
        match key {
            "depth" => c.depth = num(key, value)?,
            "gamma" => c.gamma = num(key, value)?,
            "ucb" => c.ucb_c = num(key, value)?,
            "item" => {
                c.bomb_item = num(key, value)?;
                c.range_item = c.bomb_item;
            }
            "bomb_item" => c.bomb_item = num(key, value)?,
            "bomb_cap" => c.bomb_cap = num(key, value)?,
            "bomb_extra" => c.bomb_extra = num(key, value)?,
            "range_item" => c.range_item = num(key, value)?,
            "range_cap" => c.range_cap = num(key, value)?,
            "range_extra" => c.range_extra = num(key, value)?,
            "item_balance" => c.item_balance = num(key, value)?,
            "item_curve" => c.item_curve = num(key, value)?,
            "item_scarcity" => c.item_scarcity = num(key, value)?,
            "mutual" => c.mutual_value = num(key, value)?,
            "death" => c.death_value = num(key, value)?,
            "item_void" => c.item_void = num(key, value)?,
            "trade" => c.trade = num(key, value)?,
            "play_on" => c.play_on = num(key, value)?,
            "win" => c.win_value = num(key, value)?,
            "potential" => c.potential_weight = num(key, value)?,
            "contest" => c.contest = num(key, value)?,
            "opp_noise" => c.opp_noise = num(key, value)?,
            "box_slope" => c.box_slope = num(key, value)?,
            "box_lead" => c.box_lead = num(key, value)?,
            "seal_veto" => c.seal_veto = num(key, value)?,
            "seal_trade" => c.seal_trade = num(key, value)?,
            "trap_veto" => c.trap_veto = num(key, value)?,
            "trap_reach" => c.trap_reach = num(key, value)?,
            "trap_predicted" => c.trap_predicted = num(key, value)?,
            "rollout_escape" => c.rollout_escape = num(key, value)?,
            "rollout_boxes" => c.rollout_boxes = num(key, value)?,
            "box_odds" => c.box_odds = num(key, value)?,
            "box_share" => c.box_share = num(key, value)?,
            "box_who" => c.box_who = num(key, value)?,
            "tree_reuse" => c.tree_reuse = num(key, value)?,
            "reuse_keep" => c.reuse_keep = num(key, value)?,
            "pick_share" => c.pick_share = num(key, value)?,
            "bomb_odds" => c.bomb_odds = num(key, value)?,
            _ => return Err(format!("unknown key `{key}`")),
        }
        Ok(())
    }

    /// Limits the search relies on (buffer sizes, divisions).
    pub fn check(&self) -> Result<(), String> {
        if self.depth == 0 || self.depth > MAX_DEPTH {
            return Err(format!("depth must be 1..={MAX_DEPTH}"));
        }
        if self.bomb_odds == 0 || self.box_odds == 0 {
            return Err("bomb_odds and box_odds must be >= 1".into());
        }
        if !(0.0..=1.0).contains(&self.contest) || !(0.0..=1.0).contains(&self.opp_noise) {
            return Err("contest and opp_noise must be 0..=1".into());
        }
        if !(0.0..=2.0).contains(&self.item_balance) {
            return Err("item_balance must be 0..=2".into());
        }
        if !(0.0..=4.0).contains(&self.item_scarcity) {
            return Err("item_scarcity must be 0..=4".into());
        }
        if self.box_share > 4 || self.box_who > 2 {
            return Err("box_share must be 0..=4 and box_who 0..=2".into());
        }
        Ok(())
    }
}
}

mod search_profiles {
//! The bot's search configs: one per game phase. `Default` is what the submitted bot
//! plays; the arena and replay tools override fields from `key=value` lists.

use crate::game::State;
use crate::search_config::{num, SearchConfig};

/// The config used depends on how many players are alive at the root: duels reward
/// other trade-offs than crowded boards (Legend: risk wins duels, loses 4p games).
#[derive(Clone, Copy, Debug)]
pub struct Profiles {
    /// 3 or more players alive.
    pub crowd: SearchConfig,
    /// 2 or fewer players alive (from the start of a 2p game, or late in a 3-4p one).
    pub duel: SearchConfig,
    /// Also play `duel` once no box is left: boxes can no longer change, only
    /// eliminations can (the game ends 20 turns later).
    pub duel_no_boxes: bool,
}

impl Default for Profiles {
    fn default() -> Profiles {
        // Experiment (versions/v2/experiments/rollout-escape): rollout players in danger step
        // toward safety. Arena 2p vs v2 +0.23..+0.25 on 3 seeds. Seal veto/trade (seal-veto,
        // seal-trade) stay off: they cost most of that 2p gain in self-play.
        let base = SearchConfig { rollout_escape: true, ..SearchConfig::default() };
        // GA (logs/ga-crowd, 3p+4p): +0.207 on 5 fresh seeds; with death=5 kept it was -0.06,
        // so the gain is the lower death penalty. Self-play favours risk: check Legend deaths.
        let crowd = SearchConfig {
            // Experiment (versions/v5/experiments/fast-depth15): 15 with the faster search (4p
            // iterations x2 on CodinGame). Depth 15 alone won the arena 6/6 runs, ranked 332 on
            // Legend (v5 itself: 308 / 346, versions/v5/experiments/depth-sweep).
            depth: 15,
            gamma: 0.994,
            ucb_c: 0.791,
            bomb_item: 1.165,
            range_item: 1.165,
            death_value: 2.0,
            win_value: 0.753,
            potential_weight: 1.003,
            bomb_odds: 7,
            // Experiment (versions/v3/experiments/box-value): a box is worth 1.25 with 3
            // players alive, 1.5 with 4. Arena vs v3: 4p +0.32..+0.43, 3p -0.04..+0.21, more
            // deaths. (crowd-seal-veto lost the arena everywhere: off.)
            box_slope: 0.25,
            contest: 0.75,
            // Experiment (versions/v3/experiments/item-void): items of a player that dies in
            // the simulation are void. Arena vs 41838816: 3p +0.01..+0.17, 4p +0.08..+0.21,
            // fewer deaths; 2p mixed, so the duel profile keeps it off.
            item_void: true,
            // Off on Legend: opp_noise 0.3 (rank 360 vs v5's 294), item_curve with caps 4/5 and
            // item_scarcity (41847719, 347 at 60%), seal_veto (41848501, 336 vs 308).
            ..base
        };
        // GA (logs/ga): death 3.291 won duels 43% -> 68% on Legend. The logs/ga-duel best
        // (depth 13, gamma 0.99, item 0.389, death 2.662, ...) ranked ~460 on Legend (41828857).
        let duel = SearchConfig {
            bomb_item: 1.5,
            range_item: 1.5,
            death_value: 3.291,
            // Trading lives in a duel is fine, but the one with fewer total boxes
            // loses the tie: as bad as dying alone.
            trade: true,
            mutual_value: 3.291,
            // Items past 4 bombs / range 5 are worth a quarter: arena 2p +0.19/+0.30 (seeds 7/11),
            // +0.062 over 5 fresh seeds; 4p unchanged (logs/validate-duel-item-caps.txt).
            bomb_cap: 4,
            range_cap: 5,
            // Experiment (versions/v4/experiments/contest): leaf bombing spots the opponent
            // reaches first are worth 0.75. Arena 2p vs v4: 7 ahead, 1 even over 8 seeds
            // (+0.062 on 5 fresh ones); crowd within noise, so off there.
            contest: 0.75,
            ..base
        };
        // Arena 3p/4p, 3 seeds each: +0.18/+0.02/+0.06 and +0.04/+0.13/+0.18 avg rank, fewer deaths.
        Profiles { crowd, duel, duel_no_boxes: true }
    }
}

impl Profiles {
    /// The profile for a search from `root`.
    pub fn for_root(&self, root: &State) -> SearchConfig {
        let no_boxes = self.duel_no_boxes && !root.boxes.iter().any(|&b| b);
        if root.alive_count() <= 2 || no_boxes {
            self.duel
        } else {
            self.crowd
        }
    }

    /// Default profiles with overrides like `death=15,duel.depth=12,crowd.ucb=0.5`:
    /// a bare key sets both profiles, a `duel.` or `crowd.` prefix only that one.
    #[allow(dead_code)] // used by the arena and replay binaries
    pub fn parse(spec: &str) -> Result<Profiles, String> {
        let mut pr = Profiles::default();
        for pair in spec.split(',').map(str::trim).filter(|p| !p.is_empty()) {
            let (key, value) = pair.split_once('=').ok_or(format!("expected key=value, got `{pair}`"))?;
            if key == "duel_no_boxes" {
                pr.duel_no_boxes = num(key, value)?;
            } else if let Some(k) = key.strip_prefix("duel.") {
                pr.duel.set(k, value)?;
            } else if let Some(k) = key.strip_prefix("crowd.") {
                pr.crowd.set(k, value)?;
            } else {
                pr.duel.set(key, value)?;
                pr.crowd.set(key, value)?;
            }
        }
        pr.duel.check()?;
        pr.crowd.check()?;
        Ok(pr)
    }
}
}

mod search_tree {
//! Per-player Smitsimax tree. A node only knows its own player's actions: the child
//! for action `a` is reached whatever the others played.

use crate::game::ACTIONS;
use crate::rng::Rng;

const MAX_NODES: usize = 100_000;
/// Node id of a player that has no tree or has left it for this iteration.
pub const OUT: u32 = u32::MAX;

#[derive(Clone, Copy, Default)]
struct Node {
    visits: [u32; ACTIONS],
    value: [f32; ACTIONS],
    child: [u32; ACTIONS], // 0 = not expanded (root is never a child)
    total: u32,
}

/// `(t as f32).ln()` for t below 8192: `Tree::select` takes one per call, most totals are small.
pub fn ln_table() -> Vec<f32> {
    (0..8192u32).map(|t| (t as f32).ln()).collect()
}

/// Node 0 is the root.
pub struct Tree {
    nodes: Vec<Node>,
    /// Buffer `reroot` copies the kept subtree into (swapped with `nodes`).
    spare: Vec<Node>,
}

impl Tree {
    /// Empty and grown on demand: the arena runs many searches with small trees.
    pub fn new() -> Tree {
        Tree { nodes: Vec::new(), spare: Vec::new() }
    }

    /// Makes the child of root action `a` the new root, keeping its subtree, and forgets
    /// the root actions outside `legal` (they may differ from the ones the child was
    /// reached with: the others' moves were not fixed). Visit counts are scaled by `keep`
    /// (means unchanged): they were gathered over the others' possible moves, not the
    /// ones really played. Resets the tree and returns false when that child was never
    /// expanded or `keep <= 0`.
    pub fn reroot(&mut self, a: usize, legal: u16, keep: f32) -> bool {
        let child = self.nodes.first().map_or(0, |n| n.child[a]) as usize;
        if child == 0 || keep <= 0.0 {
            self.reset();
            return false;
        }
        let mut kept = std::mem::take(&mut self.spare);
        kept.clear();
        kept.push(self.nodes[child]);
        // Breadth-first copy: every node has one parent, so each is copied once.
        let mut i = 0;
        while i < kept.len() {
            for k in 0..ACTIONS {
                let c = kept[i].child[k] as usize;
                if c != 0 {
                    kept.push(self.nodes[c]);
                    kept[i].child[k] = (kept.len() - 1) as u32;
                }
            }
            if keep < 1.0 {
                let n = &mut kept[i];
                for k in 0..ACTIONS {
                    let v = (n.visits[k] as f32 * keep).round();
                    n.value[k] = if n.visits[k] > 0 { n.value[k] / n.visits[k] as f32 * v } else { 0.0 };
                    n.visits[k] = v as u32;
                    if v == 0.0 {
                        // A child without visits would be walked by uniform UCB picks
                        // instead of the rollout policy: cut it.
                        n.child[k] = 0;
                    }
                }
                n.total = n.visits.iter().sum();
            }
            i += 1;
        }
        let root = &mut kept[0];
        for k in (0..ACTIONS).filter(|&k| legal & (1 << k) == 0) {
            root.total -= root.visits[k];
            root.visits[k] = 0;
            root.value[k] = 0.0;
            root.child[k] = 0; // its subtree stays allocated until the next reset
        }
        self.spare = std::mem::replace(&mut self.nodes, kept);
        true
    }

    /// A fresh root, nothing else.
    pub fn reset(&mut self) {
        self.nodes.clear();
        self.nodes.push(Node::default());
    }

    /// UCB1 choice at `node` among the actions of `mask`; unvisited ones first, at random.
    /// `ln[t]` = `(t as f32).ln()` for small totals (`ln_table`), the same values as computing it.
    pub fn select(&self, node: u32, mask: u16, ucb_c: f32, ln: &[f32], rng: &mut Rng) -> usize {
        let n = &self.nodes[node as usize];
        let unvisited = (0..ACTIONS).filter(|&a| mask & (1 << a) != 0 && n.visits[a] == 0);
        let unvisited_mask = unvisited.fold(0u16, |m, a| m | (1 << a));
        if unvisited_mask != 0 {
            return rng.pick(unvisited_mask);
        }
        let t = n.total.max(1);
        let log_total = ln.get(t as usize).copied().unwrap_or_else(|| (t as f32).ln());
        // Each score once; ties go to the last action, as `Iterator::max_by` with `total_cmp`.
        let (mut best, mut best_score) = (0, f32::NEG_INFINITY);
        for a in (0..ACTIONS).filter(|&a| mask & (1 << a) != 0) {
            let v = n.visits[a] as f32;
            let score = n.value[a] / v + ucb_c * (log_total / v).sqrt();
            if score.total_cmp(&best_score).is_ge() {
                (best, best_score) = (a, score);
            }
        }
        best
    }

    /// Child of `node` for action `a`. A missing child is created at most once per
    /// iteration (`expanded`), and the walk then leaves the tree (`OUT`).
    pub fn descend(&mut self, node: u32, a: usize, expanded: &mut bool) -> u32 {
        let child = self.nodes[node as usize].child[a];
        if child != 0 {
            return child;
        }
        if !*expanded && self.nodes.len() < MAX_NODES {
            *expanded = true;
            self.nodes.push(Node::default());
            self.nodes[node as usize].child[a] = (self.nodes.len() - 1) as u32;
        }
        OUT
    }

    /// Adds reward `r` to every (node, action) of `path`.
    pub fn backup(&mut self, path: &[(u32, u8)], r: f32) {
        for &(n, a) in path {
            self.add(n, a, r);
        }
    }

    /// Adds reward `r` to action `a` of node `n`.
    pub fn add(&mut self, n: u32, a: u8, r: f32) {
        let node = &mut self.nodes[n as usize];
        node.visits[a as usize] += 1;
        node.value[a as usize] += r;
        node.total += 1;
    }

    /// Root statistics: (visits, mean reward) per action slot.
    pub fn root_stats(&self) -> [(u32, f32); ACTIONS] {
        let n = &self.nodes[0];
        std::array::from_fn(|a| (n.visits[a], n.value[a] / n.visits[a].max(1) as f32))
    }

    /// Most visited root action (the last one on ties).
    pub fn best_root_action(&self) -> usize {
        (0..ACTIONS).max_by_key(|&a| self.nodes[0].visits[a]).unwrap_or(0)
    }

    /// The root action to play, among the visited ones outside `banned` (all of them
    /// when that leaves none): the most visited, or with `pick_share > 0` the best mean
    /// among those with at least `pick_share` of the top visit count. Visits alone can
    /// trail the mean: a fatal bomb drop with -0.80 still had more visits than the same
    /// step without the bomb at -0.03 (game 929599238, turn 58).
    pub fn choose_root_action(&self, banned: u16, pick_share: f32) -> usize {
        let stats = self.root_stats();
        let visited = |a: &usize| stats[*a].0 > 0;
        let allowed: Vec<usize> = match (0..ACTIONS).filter(visited).filter(|a| banned & (1 << a) == 0).collect::<Vec<_>>() {
            v if v.is_empty() => (0..ACTIONS).filter(visited).collect(),
            v => v,
        };
        let Some(&most) = allowed.iter().max_by_key(|&&a| stats[a].0) else { return self.best_root_action() };
        if pick_share <= 0.0 {
            return most;
        }
        let floor = stats[most].0 as f32 * pick_share;
        allowed.into_iter().filter(|&a| stats[a].0 as f32 >= floor).max_by(|&a, &b| stats[a].1.total_cmp(&stats[b].1)).unwrap_or(most)
    }
}
}

mod sync_check {
//! Debug aid (stderr only): checks the simulator against the real game and
//! measures how often the opponent prediction was right.
//!
//! Each turn we remember (state, my action, predicted opponent action). Next
//! turn we infer the opponent's real action from the new input, replay the
//! round in the simulator and compare with what the referee sent.

use crate::game::{State, P};
use crate::turn_diff::{infer_action, living, sorted_bombs};

pub struct SyncCheck {
    my_id: usize,
    /// Last turn: state, my action, predicted action of every player.
    prev: Option<(State, usize, [usize; P])>,
    pub predictions: u32,
    pub hits: u32,
    pub desyncs: u32,
    /// Boxes destroyed so far per player, replayed from the real moves.
    pub scored: [i32; P],
}

impl SyncCheck {
    pub fn new(my_id: usize) -> SyncCheck {
        SyncCheck { my_id, prev: None, predictions: 0, hits: 0, desyncs: 0, scored: [0; P] }
    }

    pub fn observe(&mut self, now: &State) {
        let Some((before, mine, predicted)) = self.prev.take() else { return };
        let mut acts = [0; P];
        for p in (0..P).filter(|&p| p != self.my_id && before.players[p].alive) {
            acts[p] = infer_action(&before, now, p);
            self.predictions += 1;
            self.hits += (acts[p] == predicted[p]) as u32;
        }
        acts[self.my_id] = mine;
        let mut sim = before;
        sim.step(acts);
        self.scored = sim.scored;
        let mut diffs = Vec::new();
        if sim.boxes != now.boxes {
            diffs.push("boxes".to_string());
        }
        if sim.items != now.items {
            let cells: Vec<usize> = (0..sim.items.len()).filter(|&c| sim.items[c] != now.items[c]).collect();
            diffs.push(format!("items at {cells:?}"));
        }
        // Eliminated players vanish from the input: compare the living ones only.
        if living(&sim) != living(now) {
            diffs.push(format!("players sim={:?} real={:?}", living(&sim), living(now)));
        }
        if sorted_bombs(&sim) != sorted_bombs(now) {
            diffs.push(format!("bombs sim={:?} real={:?}", sorted_bombs(&sim), sorted_bombs(now)));
        }
        if !diffs.is_empty() {
            self.desyncs += 1;
            eprintln!("DESYNC {}", diffs.join(" | "));
        }
    }

    pub fn record(&mut self, state: State, mine: usize, predicted: [usize; P]) {
        self.prev = Some((state, mine, predicted));
    }
}
}

mod turn_diff {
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
}

mod turn_input {
//! Parses the referee's stdin into a `State`.

use crate::game::{idx, Bomb, State, H, P, W};

pub fn read_ints(line: &str) -> Vec<i32> {
    line.split_whitespace().filter_map(|t| t.parse().ok()).collect()
}

/// Reads one turn (grid rows, entity count, entities). `None` at end of input.
pub fn read_turn(lines: &mut impl Iterator<Item = String>) -> Option<State> {
    let mut s = State::empty();
    // Only players listed this turn are in the game.
    for p in &mut s.players {
        p.alive = false;
    }
    for y in 0..H {
        let row = lines.next()?;
        // '.' floor, 'X' wall, digit = box holding that item (0 = empty box).
        for (x, ch) in row.trim().bytes().enumerate() {
            let c = idx(x as i32, y) as usize;
            s.walls[c] = ch == b'X';
            if ch.is_ascii_digit() {
                s.boxes[c] = true;
                s.items[c] = ch - b'0';
            }
        }
    }
    let count: usize = lines.next()?.trim().parse().ok()?;
    for _ in 0..count {
        let e = read_ints(&lines.next()?);
        if e.len() < 6 {
            continue;
        }
        let (etype, owner, pos) = (e[0], e[1] as usize, idx(e[2], e[3]));
        match etype {
            0 if owner < P => {
                let p = &mut s.players[owner];
                p.alive = true;
                p.pos = pos;
                p.bombs_left = e[4] as u8;
                p.range = e[5] as u8;
            }
            1 => s.add_bomb(Bomb { pos, owner: owner as u8, timer: e[4] as u8, range: e[5] as u8 }),
            2 => s.items[pos as usize] = e[4] as u8,
            _ => {}
        }
    }
    Some(s)
}

/// The grid back as input-style rows (`.`, `X`, box digits) for debug dumps.
pub fn grid_rows(s: &State) -> Vec<String> {
    (0..H)
        .map(|y| {
            (0..W)
                .map(|x| {
                    let c = idx(x, y) as usize;
                    match (s.walls[c], s.boxes[c]) {
                        (true, _) => 'X',
                        (_, true) => (b'0' + s.items[c]) as char,
                        _ => '.',
                    }
                })
                .collect()
        })
        .collect()
}
}

use game::{neighbor, xy, State};
use search::{Budget, Search};
use search_profiles::Profiles;
use std::io::{self, BufRead, Write};
use std::time::{Duration, Instant};
use sync_check::SyncCheck;

/// The referee allows 1000 ms for the first turn.
const FIRST_TURN_MS: u64 = 900;
/// Kept well under 100 ms: CodinGame machines are noisy (85 ms timed out once, and
/// some Legend games still timed out at 80 ms).
/// 65: the speedup build (41833589) timed out twice in 21 games at 75 ms on a busy
/// evening, with the search itself stopping on time: the margin must cover I/O delays.
const TURN_MS: u64 = 65;

/// Short label of an action for the viewer message, e.g. `R+B` = bomb then go right.
fn label(a: usize) -> String {
    let dir = ["S", "R", "L", "D", "U"][a % 5];
    if a >= 5 { format!("{dir}+B") } else { dir.to_string() }
}

/// Referee command for action slot `a` of player `p`: target the adjacent cell.
fn command(s: &State, p: usize, a: usize) -> String {
    let pos = s.players[p].pos;
    let (x, y) = xy(neighbor(pos, a % 5).unwrap_or(pos));
    let verb = if a >= 5 { "BOMB" } else { "MOVE" };
    format!("{verb} {x} {y}")
}

fn main() {
    let stdin = io::stdin();
    let mut lines = stdin.lock().lines().map_while(Result::ok);
    let Some(init) = lines.next() else { return };
    let my_id = turn_input::read_ints(&init).get(2).copied().unwrap_or(0) as usize;
    let profiles = Profiles::default();
    let mut search = Search::new(0x9E37_79B9_7F4A_7C15, profiles);
    search.set_me(my_id);
    let mut sync = SyncCheck::new(my_id);
    let mut out = io::stdout();
    let mut turn = 0usize;

    while let Some(mut state) = turn_input::read_turn(&mut lines) {
        let start = Instant::now();
        let deadline = start + Duration::from_millis(if turn == 0 { FIRST_TURN_MS } else { TURN_MS });
        if turn == 0 {
            // First turn: dump the map and player spots (used to model maps in the arena).
            let spots: Vec<_> = state.players.iter().filter(|p| p.alive).map(|p| xy(p.pos)).collect();
            eprintln!("MAP {} players={spots:?}", turn_input::grid_rows(&state).join("/"));
        }
        sync.observe(&state);
        state.scored = sync.scored; // not in the input
        let res = search.run(&state, Budget::Until(deadline));
        let mine = res.actions[my_id];
        turn += 1;
        // Predicted move of each living opponent, e.g. `P:1R+B,2S`.
        let predictions: Vec<String> = (0..game::P)
            .filter(|&p| p != my_id && state.players[p].alive)
            .map(|p| format!("{p}{}", label(res.actions[p])))
            .collect();
        eprintln!(
            "iters={} ms={} pred_hits={}/{} desyncs={}",
            res.iterations,
            start.elapsed().as_millis(),
            sync.hits,
            sync.predictions,
            sync.desyncs
        );
        writeln!(out, "{} P:{}", command(&state, my_id, mine), predictions.join(",")).unwrap();
        out.flush().unwrap();
        sync.record(state, mine, res.actions);
    }
}
