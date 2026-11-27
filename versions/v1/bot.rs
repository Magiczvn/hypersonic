//! Hypersonic bot: Smitsimax search with opponent prediction.
//!
//! Source is split in modules; `scripts/bundle-rust.py` inlines them into the
//! single file CodinGame needs (`submission/hypersonic-bot.rs`).

mod bitboard {
//! 143-cell bitboard (13 x 11 grid, bit `c` = cell `c` in row-major order).
//!
//! Three 64-bit words: membership tests, unions and blast masks become a few
//! integer operations instead of scans over the bomb list.

use std::ops::{BitOr, BitOrAssign};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Bits([u64; 3]);

impl Bits {
    pub const EMPTY: Bits = Bits([0; 3]);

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

impl BitOrAssign for Bits {
    fn bitor_assign(&mut self, o: Bits) {
        *self = *self | o;
    }
}

#[cfg(test)]
mod tests {
    use super::Bits;

    #[test]
    fn set_has_iter_across_words() {
        let mut b = Bits::EMPTY;
        for c in [0u8, 63, 64, 127, 128, 142] {
            b.set(c);
        }
        assert_eq!(b.iter().collect::<Vec<_>>(), vec![0, 63, 64, 127, 128, 142]);
        assert!(b.has(64) && !b.has(65) && b.has(142));
        let mut u = Bits::EMPTY;
        u.set(5);
        assert_eq!((b | u).iter().collect::<Vec<_>>(), vec![0, 5, 63, 64, 127, 128, 142]);
    }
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
    /// Bombs on the map; written only through `add_bomb` / `act` to keep `bomb_cells` in sync.
    bombs: Vec<Bomb>,
    /// Cells holding at least one bomb (players sharing a cell can each drop one).
    bomb_cells: Bits,
    pub players: [Player; P],
    /// Boxes destroyed so far per player (the referee's score; ties are ranked by it).
    pub scored: [i32; P],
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
        State { walls: [false; N], boxes: [false; N], items: [0; N], bombs: Vec::new(), bomb_cells: Bits::EMPTY, players: [p, p, gone, gone], scored: [0; P], doomed: Vec::new() }
    }

    pub fn bombs(&self) -> &[Bomb] {
        &self.bombs
    }

    /// Puts a bomb on the map (input parsing, tests, `act`).
    pub fn add_bomb(&mut self, b: Bomb) {
        self.bomb_cells.set(b.pos);
        self.bombs.push(b);
    }

    #[inline]
    pub fn bomb_at(&self, pos: u8) -> bool {
        self.bomb_cells.has(pos)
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
    /// Whether a bomb dropped now by player `p` would reach a box that is still
    /// standing and not already in `targeted` (the blast of the bombs on the map).
    pub fn bomb_has_fresh_box(&self, p: usize, targeted: &Bits) -> bool {
        let pl = self.players[p];
        self.blast(pl.pos, pl.range).iter().any(|c| self.boxes[c as usize] && !targeted.has(c) && !self.doomed.contains(&c))
    }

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
        // hit[k] = cells hit by an explosion of player k's bombs.
        let mut hit = [Bits::EMPTY; P];
        while sp > 0 {
            sp -= 1;
            let b = self.bombs[stack[sp]];
            let area = self.blast(b.pos, b.range);
            hit[b.owner as usize] |= area;
            // Chain: every bomb inside the blast goes off this round too.
            for (j, other) in self.bombs.iter().enumerate() {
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
                self.doomed.push(c);
            } else {
                self.items[c as usize] = 0; // floor item destroyed
            }
        }
        // Exploded bombs (timer 0) keep their cell until the end of `act()`.
        for (i, b) in self.bombs.iter_mut().enumerate() {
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
        for c in self.doomed.drain(..) {
            self.boxes[c as usize] = false; // its item (if any) now lies on the floor
        }
        // Exploded bombs leave and go back to their owner only now.
        let players = &mut self.players;
        let before = self.bombs.len();
        self.bombs.retain(|b| {
            if b.timer == 0 {
                players[b.owner as usize].bombs_left += 1;
            }
            b.timer > 0
        });
        if self.bombs.len() != before {
            // Rebuilt rather than cleared bit by bit: a cell may still hold another bomb.
            self.bomb_cells = self.bombs.iter().fold(Bits::EMPTY, |mut acc, b| {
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

use crate::game::{neighbor, State, N};

/// max over reachable cells of `boxes_hit / (distance + 2)` for player `p`.
/// Counts every box, so call it after pending bombs are resolved.
pub fn bombing_potential(s: &State, p: usize) -> f32 {
    let start = s.players[p].pos;
    let range = s.players[p].range;
    let mut dist = [u8::MAX; N];
    let mut queue = [0u8; N];
    let (mut head, mut tail) = (0, 1);
    queue[0] = start;
    dist[start as usize] = 0;
    let mut best = 0.0f32;
    while head < tail {
        let c = queue[head];
        head += 1;
        let d = dist[c as usize];
        let mut boxes = 0;
        s.for_blast(c, range, |h| boxes += s.boxes[h as usize] as i32);
        best = best.max(boxes as f32 / (d as f32 + 2.0));
        for dir in 1..5 {
            if let Some(n) = neighbor(c, dir) {
                if dist[n as usize] == u8::MAX && s.walkable(n) {
                    dist[n as usize] = d + 1;
                    queue[tail] = n;
                    tail += 1;
                }
            }
        }
    }
    best
}
}

mod opening {
//! Opening plan: on the first turn (1000 ms) a deep search for us alone, with the
//! opponents standing still (they start in other corners), finds a route of box
//! bombing and item pickups longer than the normal search horizon. Later turns play
//! the planned move while it stays close to the normal search's best and nobody is near.

use crate::game::{xy, State, ACTIONS, P};
use crate::search::{Budget, Search};
use crate::search_config::{Profiles, SearchConfig};
use std::time::Instant;

/// Turns planned. A single search's most visited line thins out after ~4 turns, so
/// the plan is built one turn at a time, each with a share of the budget.
const PLAN_TURNS: usize = 15;

pub struct Opening {
    /// (our cell before the move, planned action) per turn from the first one.
    steps: Vec<(u8, usize)>,
    active: bool,
}

impl Opening {
    pub fn none() -> Opening {
        Opening { steps: Vec::new(), active: false }
    }

    /// Deep solo searches from the first state (`cfg.plan_depth` turns per iteration),
    /// one per planned turn, sharing `budget`.
    pub fn plan(root: &State, me: usize, cfg: &SearchConfig, budget: Budget, seed: u64) -> Opening {
        // radius 1: only opponents next to us are simulated, the rest stand still.
        let solo = SearchConfig { depth: cfg.plan_depth, radius: 1, ..*cfg };
        let mut search = Search::new(seed, Profiles { crowd: solo, duel: solo, duel_no_boxes: false });
        let start = Instant::now();
        let mut s = root.clone();
        let mut steps = Vec::new();
        for k in 0..PLAN_TURNS {
            if !s.players[me].alive {
                break;
            }
            let step = match budget {
                Budget::Until(end) => {
                    let total = end.saturating_duration_since(start);
                    Budget::Until(start + total * (k as u32 + 1) / PLAN_TURNS as u32)
                }
                Budget::Iterations(n) => Budget::Iterations(n / PLAN_TURNS as u32),
            };
            let a = search.run(&s, me, step).actions[me];
            steps.push((s.players[me].pos, a));
            let mut acts = [0usize; P];
            acts[me] = a;
            s.step(acts);
        }
        Opening { active: !steps.is_empty(), steps }
    }

    pub fn len(&self) -> usize {
        if self.active { self.steps.len() } else { 0 }
    }

    /// The planned action for `turn` if the plan still holds: we are where it expects,
    /// no opponent is within `cfg.plan_far`, the action is legal, and its mean reward
    /// (`stats` from the normal search) is within `cfg.plan_margin` of `chosen`'s.
    /// Once the plan is left it stays off.
    pub fn follow(&mut self, turn: usize, s: &State, me: usize, chosen: usize, stats: &[(u32, f32); ACTIONS], cfg: &SearchConfig) -> Option<usize> {
        let a = self.check(turn, s, me, chosen, stats, cfg);
        if a.is_none() {
            self.active = false;
        }
        a
    }

    fn check(&self, turn: usize, s: &State, me: usize, chosen: usize, stats: &[(u32, f32); ACTIONS], cfg: &SearchConfig) -> Option<usize> {
        let &(pos, a) = self.steps.get(turn).filter(|_| self.active)?;
        let (mx, my) = xy(s.players[me].pos);
        let near = (0..P).filter(|&p| p != me && s.players[p].alive).any(|p| {
            let (x, y) = xy(s.players[p].pos);
            (x - mx).abs() + (y - my).abs() <= cfg.plan_far
        });
        let legal = s.legal_mask(me) & (1 << a) != 0;
        let close = stats[a].0 > 0 && stats[a].1 >= stats[chosen].1 - cfg.plan_margin;
        (pos == s.players[me].pos && !near && legal && close).then_some(a)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::idx;

    #[test]
    fn plan_starts_at_our_cell_and_is_left_once_an_opponent_is_near() {
        let mut s = State::empty();
        s.players[0].pos = idx(0, 0);
        s.players[1].pos = idx(12, 10);
        for x in [2, 4, 6] {
            s.boxes[idx(x, 0) as usize] = true;
        }
        let cfg = SearchConfig { plan_depth: 20, ..Default::default() };
        let mut plan = Opening::plan(&s, 0, &cfg, Budget::Iterations(60_000), 7);
        assert!(plan.len() >= 5, "plan of {} turns", plan.len());
        assert_eq!(plan.steps[0].0, s.players[0].pos);
        let a = plan.steps[0].1;
        let mut stats = [(0u32, 0.0f32); ACTIONS];
        stats[a] = (10, 1.0);
        assert_eq!(plan.follow(0, &s, 0, a, &stats, &cfg), Some(a));
        s.players[1].pos = idx(1, 0); // opponent next to us: the plan is dropped for good
        assert_eq!(plan.follow(1, &s, 0, a, &stats, &cfg), None);
        assert_eq!(plan.len(), 0);
    }
}
}

mod rollout {
//! Rollout policy used once a player is out of its search tree.
//!
//! Pure random play is suicidal once bombs hurt their owner: half the random
//! actions place a bomb and random walks rarely leave its blast. This policy
//! steps out of every bomb's blast when it can and only bombs occasionally.

use crate::bitboard::Bits;
use crate::game::{neighbor, State};

/// Cells inside the blast of any bomb on the map (whatever its timer).
pub fn danger_map(s: &State) -> Bits {
    s.bombs().iter().fold(Bits::EMPTY, |acc, b| acc | s.blast(b.pos, b.range))
}

/// Picks a rollout action for player `p`: a random legal move whose target cell
/// is out of danger (any legal move if none is), plus a bomb 1 time in `bomb_odds`,
/// or 1 time in `fresh_odds` (when > 0) if the bomb would reach a box no bomb targets yet.
pub fn rollout_action(s: &State, p: usize, danger: &Bits, bomb_odds: u64, fresh_odds: u64, rnd: u64) -> usize {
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
    let pool = if safe != 0 { safe } else { moves };
    let k = ((rnd >> 8) % pool.count_ones() as u64) as u32;
    let mut m = pool;
    for _ in 0..k {
        m &= m - 1;
    }
    let dir = m.trailing_zeros() as usize;
    let legal = mask & (1 << (dir + 5)) != 0;
    let odds = if legal && fresh_odds > 0 && s.bomb_has_fresh_box(p, danger) { fresh_odds } else { bomb_odds };
    #[allow(clippy::manual_is_multiple_of)] // `is_multiple_of` is too new for CodinGame's rustc
    let bomb = legal && rnd % odds == 0;
    dir + if bomb { 5 } else { 0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::idx;

    #[test]
    fn rollout_bombs_fresh_boxes_with_fresh_odds() {
        let mut s = State::empty();
        s.players[0].pos = idx(0, 0);
        s.players[1].pos = idx(12, 10);
        let bombs = |s: &State| (0..64u64).filter(|&r| rollout_action(s, 0, &danger_map(s), 1000, 1, r << 8) >= 5).count();
        assert_eq!(bombs(&s), 1, "no box in reach: only the plain odds (r = 0)");
        s.boxes[idx(2, 0) as usize] = true;
        assert_eq!(bombs(&s), 64, "fresh box in reach: always bomb with fresh_odds = 1");
    }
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

use crate::game::{xy, State, ACTIONS, ITEM_BOMB, P};
use crate::heuristic::bombing_potential;
use crate::rollout::{danger_map, rollout_action};
use crate::search_config::{Profiles, SearchConfig, MAX_DEPTH};
use crate::search_tree::{keep_subtree, Node, MAX_NODES};
use std::time::Instant;

const REWARD_SCALE: f32 = 0.2;
const NONE: u32 = u32::MAX;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// Uniform pick among the set bits of a non-empty mask.
    fn pick(&mut self, mask: u16) -> usize {
        let k = (self.next() % mask.count_ones() as u64) as u32;
        let mut m = mask;
        for _ in 0..k {
            m &= m - 1;
        }
        m.trailing_zeros() as usize
    }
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
    trees: [Vec<Node>; P],
    rng: Rng,
    profiles: Profiles,
    /// The profile of the current `run` (chosen by the players alive at its root).
    cfg: SearchConfig,
    /// `trees[p]` was rebased by `advance` and is the right root for the next `run`.
    reusable: [bool; P],
}

impl Search {
    pub fn new(seed: u64, profiles: Profiles) -> Search {
        // Grown on demand: the arena runs many searches with small trees.
        let trees = std::array::from_fn(|_| Vec::new());
        Search { trees, rng: Rng(seed | 1), profiles, cfg: profiles.crowd, reusable: [false; P] }
    }

    /// Players the search simulates: everyone alive, or only `me` and the
    /// `cfg.nearest` nearest living opponents (Manhattan distance, lowest id on ties).
    fn simulated(&self, root: &State, me: usize) -> [bool; P] {
        let alive: [bool; P] = std::array::from_fn(|p| root.players[p].alive);
        if self.cfg.nearest == 0 && self.cfg.radius <= 0 {
            return alive;
        }
        let (mx, my) = xy(root.players[me].pos);
        let dist = |p: usize| {
            let (x, y) = xy(root.players[p].pos);
            (x - mx).abs() + (y - my).abs()
        };
        let mut opponents: Vec<usize> = (0..P).filter(|&p| p != me && alive[p]).collect();
        opponents.sort_by_key(|&p| (dist(p), p));
        let mut sim = [false; P];
        sim[me] = true;
        if self.cfg.radius > 0 {
            opponents.retain(|&p| dist(p) <= self.cfg.radius);
        } else {
            opponents.truncate(self.cfg.nearest);
        }
        for &p in &opponents {
            sim[p] = true;
        }
        sim
    }

    /// Searches from `root` for player `me` (whose tree always exists).
    pub fn run(&mut self, root: &State, me: usize, budget: Budget) -> SearchResult {
        self.cfg = self.profiles.for_root(root);
        let sim = self.simulated(root, me);
        for (t, reuse) in self.trees.iter_mut().zip(&mut self.reusable) {
            if !std::mem::take(reuse) {
                t.clear();
                t.push(Node::default());
            }
        }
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
            self.iterate(root, me, &sim);
            iterations += 1;
        }
        let best = |t: &Vec<Node>| (0..ACTIONS).max_by_key(|&a| t[0].visits[a]).unwrap_or(0);
        SearchResult { actions: std::array::from_fn(|p| best(&self.trees[p])), iterations }
    }

    /// After a real turn (`actions` = what everyone played), keeps each player's
    /// subtree under its own action as the root of the next search (`cfg.reuse_tree`).
    pub fn advance(&mut self, actions: [usize; P]) {
        if !self.cfg.reuse_tree {
            return;
        }
        for p in 0..P {
            let child = self.trees[p].first().map_or(0, |n| n.child[actions[p]]);
            self.reusable[p] = child != 0;
            if child != 0 {
                keep_subtree(&mut self.trees[p], child, self.cfg.reuse_keep);
            }
        }
    }

    /// Root statistics of player `p` after `run`: (visits, mean reward) per action slot.
    pub fn root_stats(&self, p: usize) -> [(u32, f32); ACTIONS] {
        let n = &self.trees[p][0];
        std::array::from_fn(|a| (n.visits[a], n.value[a] / n.visits[a].max(1) as f32))
    }

    fn select(&mut self, p: usize, node: u32, mask: u16) -> usize {
        let n = &self.trees[p][node as usize];
        let unvisited = (0..ACTIONS).filter(|&a| mask & (1 << a) != 0 && n.visits[a] == 0);
        let unvisited_mask = unvisited.fold(0u16, |m, a| m | (1 << a));
        if unvisited_mask != 0 {
            return self.rng.pick(unvisited_mask);
        }
        let log_total = (n.total.max(1) as f32).ln();
        let ucb = |a: usize| {
            let v = n.visits[a] as f32;
            n.value[a] / v + self.cfg.ucb_c * (log_total / v).sqrt()
        };
        (0..ACTIONS)
            .filter(|&a| mask & (1 << a) != 0)
            .max_by(|&a, &b| ucb(a).total_cmp(&ucb(b)))
            .unwrap_or(0)
    }

    /// One iteration; players with `sim[p] == false` get no tree and no reward, and
    /// stand still unless `far_rollout`.
    fn iterate(&mut self, root: &State, me: usize, sim: &[bool; P]) {
        let cfg = self.cfg;
        let mut s = root.clone();
        let in_game = *sim;
        let has_tree = |p: usize| in_game[p] && (p == me || cfg.opponent_trees);
        let mut node: [u32; P] = std::array::from_fn(|p| if has_tree(p) { 0 } else { NONE });
        let mut expanded = [false; P];
        let mut path = [[(0u32, 0u8); MAX_DEPTH]; P];
        let mut path_len = [0usize; P];
        // Per-player score in boxes: boxes + items - death penalty, discounted by turn.
        let mut score = [0.0f32; P];
        // Round of elimination (u8::MAX = alive) and its discounted penalty, for `cfg.trade`.
        let mut died_at = [u8::MAX; P];
        let mut penalty = [0.0f32; P];
        let mut discount = 1.0f32;

        let duel = root.alive_count() <= 2;
        let play_on = cfg.play_on && duel;
        let mut game_over = false;
        for round in 0..cfg.depth {
            let was_alive: [bool; P] = std::array::from_fn(|p| s.players[p].alive);
            let gains = s.explode();
            for p in 0..P {
                score[p] += discount * gains[p] as f32;
                if was_alive[p] && !s.players[p].alive {
                    score[p] -= discount * cfg.death_value;
                    died_at[p] = round as u8;
                    penalty[p] = discount * cfg.death_value;
                }
            }
            if cfg.mutual_value > 0.0 {
                // Players eliminated in the same round are ranked by boxes: without this
                // their death penalties cancel out and trading lives looks free when behind.
                let died = |p: &usize| was_alive[*p] && !s.players[*p].alive;
                if (0..P).filter(died).count() > 1 {
                    let best = (0..P).filter(died).map(|p| s.scored[p]).max().unwrap_or(0);
                    for p in (0..P).filter(died).filter(|&p| s.scored[p] < best) {
                        score[p] -= discount * cfg.mutual_value;
                    }
                }
            }
            let alive = s.alive_count();
            if alive <= 1 && was_alive.iter().filter(|&&a| a).count() > 1 {
                // The last elimination: the one left standing wins the real game.
                for p in (0..P).filter(|&p| s.players[p].alive) {
                    score[p] += discount * cfg.win_value;
                }
            }
            if alive == 0 || (alive == 1 && !play_on) {
                game_over = true; // last one standing wins; ties decided by boxes
                break;
            }
            let mut acts = [0usize; P];
            // Players without a tree play the rollout policy: simulated ones always,
            // far opponents (outside `nearest`) only with `far_rollout`, else they stand still.
            let moves = |p: usize| in_game[p] || cfg.far_rollout;
            let danger = (0..P).any(|p| moves(p) && node[p] == NONE).then(|| danger_map(&s));
            for p in 0..P {
                let mask = s.legal_mask(p);
                if node[p] == NONE {
                    acts[p] = match &danger {
                        Some(d) if moves(p) && s.players[p].alive => rollout_action(&s, p, d, cfg.bomb_odds, cfg.fresh_odds, self.rng.next()),
                        _ => 0,
                    };
                    continue;
                }
                let a = self.select(p, node[p], mask);
                acts[p] = a;
                path[p][path_len[p]] = (node[p], a as u8);
                path_len[p] += 1;
                node[p] = self.descend(p, node[p], a, &mut expanded[p]);
            }
            if cfg.waste_value > 0.0 && acts.iter().any(|&a| a >= 5) {
                // A bomb that reaches no box left untargeted wastes a slot for 8 turns.
                let targeted = danger.unwrap_or_else(|| danger_map(&s));
                let scarce = |p: usize| !cfg.waste_last_only || s.players[p].bombs_left == 1;
                for p in (0..P).filter(|&p| acts[p] >= 5 && scarce(p) && !s.bomb_has_fresh_box(p, &targeted)) {
                    score[p] -= discount * cfg.waste_value;
                }
            }
            let picked = s.act(acts);
            for p in (0..P).filter(|&p| picked[p] != 0) {
                score[p] += discount * item_worth(&cfg, &s, p, picked[p]);
            }
            discount *= cfg.gamma;
        }
        if !game_over {
            // Let bombs still ticking go off so their boxes are credited. Players stand
            // still here, so deaths are ignored (they could still dodge in reality).
            for _ in 0..8 {
                if s.bombs().is_empty() {
                    break;
                }
                let gains = s.explode();
                for p in 0..P {
                    score[p] += discount * gains[p] as f32;
                }
                s.act([0; P]);
            }
            for p in (0..P).filter(|&p| s.players[p].alive) {
                score[p] += discount * cfg.potential_weight * bombing_potential(&s, p);
            }
        }

        // Reward of p = own score - mean score of the other players in the game
        // (zero-sum with two players).
        let players = in_game.iter().filter(|&&g| g).count().max(2) as f32;
        let total: f32 = (0..P).filter(|&p| in_game[p]).map(|p| score[p]).sum();
        for p in (0..P).filter(|&p| in_game[p]) {
            // Without trades, opponents eliminated with p don't count as dead for p.
            let traded: f32 = if cfg.trade || died_at[p] == u8::MAX {
                0.0
            } else {
                (0..P).filter(|&q| q != p && in_game[q] && died_at[q] == died_at[p]).map(|q| penalty[q]).sum()
            };
            let r = REWARD_SCALE * (score[p] - (total + traded - score[p]) / (players - 1.0));
            for &(n, a) in &path[p][..path_len[p]] {
                let node = &mut self.trees[p][n as usize];
                node.visits[a as usize] += 1;
                node.value[a as usize] += r;
                node.total += 1;
            }
        }
    }

    /// Child of `node` for action `a`; creates it once per iteration, else leaves the tree.
    fn descend(&mut self, p: usize, node: u32, a: usize, expanded: &mut bool) -> u32 {
        let child = self.trees[p][node as usize].child[a];
        if child != 0 {
            return child;
        }
        let tree = &mut self.trees[p];
        if !*expanded && tree.len() < MAX_NODES {
            *expanded = true;
            tree.push(Node::default());
            let id = (tree.len() - 1) as u32;
            tree[node as usize].child[a] = id;
        }
        NONE
    }
}

/// Value of the item of kind `kind` that `p` just picked (its effect already applied).
fn item_worth(cfg: &SearchConfig, s: &State, p: usize, kind: u8) -> f32 {
    let pl = &s.players[p];
    let (value, cap, extra, before) = if kind == ITEM_BOMB {
        let on_map = s.bombs().iter().filter(|b| b.owner as usize == p).count();
        (cfg.bomb_item, cfg.bomb_cap, cfg.bomb_extra, pl.bombs_left as usize + on_map - 1)
    } else {
        (cfg.range_item, cfg.range_cap, cfg.range_extra, pl.range as usize - 1)
    };
    if cap > 0 && before >= cap as usize {
        value * extra
    } else {
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::ITEM_RANGE;

    #[test]
    fn items_past_the_cap_are_worth_less() {
        let cfg = SearchConfig { bomb_item: 2.0, bomb_cap: 4, bomb_extra: 0.25, range_cap: 5, range_extra: 0.5, ..Default::default() };
        let mut s = State::empty();
        s.players[0].bombs_left = 4; // just picked: capacity 3 -> 4
        assert_eq!(item_worth(&cfg, &s, 0, ITEM_BOMB), 2.0);
        s.players[0].bombs_left = 5; // capacity 4 -> 5
        assert_eq!(item_worth(&cfg, &s, 0, ITEM_BOMB), 0.5);
        s.players[0].range = 6; // range 5 -> 6
        assert_eq!(item_worth(&cfg, &s, 0, ITEM_RANGE), cfg.range_item * 0.5);
        let off = SearchConfig::default();
        assert_eq!(item_worth(&off, &s, 0, ITEM_BOMB), off.bomb_item, "no cap by default");
    }
}
}

mod search_config {
//! Tunable search parameters, one set per game phase (`Profiles`). `Default` is what
//! the submitted bot plays; the local arena overrides fields from `key=value` lists.

use crate::game::State;

/// Upper bound for `depth` (sizes the per-iteration path buffers).
pub const MAX_DEPTH: usize = 32;

#[derive(Clone, Copy, Debug)]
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
    /// Extra penalty, in boxes, for dying in the same round as a player with more boxes.
    pub mutual_value: f32,
    /// Penalty for being eliminated, in boxes.
    pub death_value: f32,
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
    /// Penalty (in boxes) for dropping a bomb whose blast reaches no box that is
    /// not already targeted by a bomb on the map. 0 = off.
    pub waste_value: f32,
    /// Apply `waste_value` only when the bomb is the player's last free one.
    pub waste_last_only: bool,
    /// Weight of the leaf "bombing potential" heuristic.
    pub potential_weight: f32,
    /// Rollouts place a bomb 1 time in `bomb_odds` (when legal).
    pub bomb_odds: u64,
    /// Rollout bomb odds when the blast reaches a box no bomb targets yet (0 = use `bomb_odds`).
    pub fresh_odds: u64,
    /// Keep each player's subtree under its real move for the next turn's search.
    pub reuse_tree: bool,
    /// Share of the reused visit counts kept (see `search_tree::keep_subtree`).
    pub reuse_keep: f32,
    /// true: every player gets a UCB tree (Smitsimax, predicts opponents).
    /// false: only we get a tree, opponents play the rollout policy.
    pub opponent_trees: bool,
    /// k > 0: only we and the k nearest opponents are simulated; the other
    /// opponents stand still (their bombs already on the map still go off) and are
    /// left out of the reward. 0 = simulate everyone.
    pub nearest: usize,
    /// r > 0: only opponents within Manhattan distance r of us are simulated
    /// (overrides `nearest`); the rest are handled as `nearest` leaves them. 0 = off.
    pub radius: i32,
    /// Opponents left out by `nearest` or `radius` play the rollout policy instead of standing still.
    pub far_rollout: bool,
    /// First-turn opening plan (`opening.rs`): depth of its solo search, 0 = off.
    pub plan_depth: usize,
    /// Follow the plan only while every opponent is farther than this (Manhattan).
    pub plan_far: i32,
    /// Play the planned move if its mean reward is at most this below the search's choice.
    pub plan_margin: f32,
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
            mutual_value: 0.0,
            death_value: 5.0, // Legend deaths with the GA's 3.291 (logs/battles): 4p 4% -> 18%
            trade: false,
            win_value: 0.0,
            play_on: true,
            waste_value: 0.0,
            waste_last_only: false,
            potential_weight: 0.768, // GA, was 0.5
            bomb_odds: 12, // GA, was 8
            fresh_odds: 0,
            reuse_tree: false,
            reuse_keep: 0.2,
            opponent_trees: true,
            nearest: 0,
            radius: 0,
            far_rollout: false,
            plan_depth: 0,
            plan_far: 6,
            plan_margin: 0.1,
        }
    }
}

#[allow(dead_code)] // used by the arena binary
fn num<T: std::str::FromStr>(key: &str, value: &str) -> Result<T, String> {
    value.parse().map_err(|_| format!("bad value for {key}: `{value}`"))
}

#[allow(dead_code)] // used by the arena and replay binaries
impl SearchConfig {
    /// Sets one field by its spec name (`depth`, `death`, `opp_trees`, ...).
    fn set(&mut self, key: &str, value: &str) -> Result<(), String> {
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
            "mutual" => c.mutual_value = num(key, value)?,
            "death" => c.death_value = num(key, value)?,
            "trade" => c.trade = num(key, value)?,
            "play_on" => c.play_on = num(key, value)?,
            "win" => c.win_value = num(key, value)?,
            "waste_last" => c.waste_last_only = num(key, value)?,
            "waste" => c.waste_value = num(key, value)?,
            "potential" => c.potential_weight = num(key, value)?,
            "bomb_odds" => c.bomb_odds = num(key, value)?,
            "fresh_odds" => c.fresh_odds = num(key, value)?,
            "reuse" => c.reuse_tree = num(key, value)?,
            "reuse_keep" => c.reuse_keep = num(key, value)?,
            "opp_trees" => c.opponent_trees = num(key, value)?,
            "nearest" => c.nearest = num(key, value)?,
            "radius" => c.radius = num(key, value)?,
            "far_rollout" => c.far_rollout = num(key, value)?,
            "plan_depth" => c.plan_depth = num(key, value)?,
            "plan_far" => c.plan_far = num(key, value)?,
            "plan_margin" => c.plan_margin = num(key, value)?,
                _ => return Err(format!("unknown key `{key}`")),
        }
        Ok(())
    }

    fn check(&self) -> Result<(), String> {
        if self.depth == 0 || self.depth > MAX_DEPTH || self.plan_depth > MAX_DEPTH {
            return Err(format!("depth and plan_depth must be <= {MAX_DEPTH}"));
        }
        if self.bomb_odds == 0 {
            return Err("bomb_odds must be >= 1".into());
        }
        Ok(())
    }
}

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
        let base = SearchConfig::default();
        // GA (logs/ga-crowd, 3p+4p): +0.207 on 5 fresh seeds; with death=5 kept it was -0.06,
        // so the gain is the lower death penalty. Self-play favours risk: check Legend deaths.
        let crowd = SearchConfig {
            depth: 13,
            gamma: 0.994,
            ucb_c: 0.791,
            bomb_item: 1.165,
            range_item: 1.165,
            death_value: 2.0,
            win_value: 0.753,
            potential_weight: 1.003,
            bomb_odds: 7,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefixes_pick_the_profile() {
        let pr = Profiles::parse("depth=12,duel.death=2.5,crowd.ucb=0.5").unwrap();
        assert_eq!((pr.duel.depth, pr.crowd.depth), (12, 12), "bare key sets both");
        assert_eq!((pr.duel.death_value, pr.crowd.death_value), (2.5, 2.0));
        assert_eq!((pr.duel.ucb_c, pr.crowd.ucb_c), (0.618, 0.5));
        let mut s = State::empty();
        s.boxes[0] = true;
        for pl in s.players.iter_mut().skip(2) {
            pl.alive = false;
        }
        assert_eq!(pr.for_root(&s).death_value, 2.5, "2 alive: duel");
        s.players[2].alive = true;
        assert_eq!(pr.for_root(&s).death_value, 2.0, "3 alive: crowd");
        s.boxes[0] = false;
        assert_eq!(pr.for_root(&s).death_value, 2.5, "no box left: duel");
        let pr = Profiles::parse("duel.death=2.5,duel_no_boxes=false").unwrap();
        assert_eq!(pr.for_root(&s).death_value, 2.0, "no box left, flag off: crowd");
        assert!(Profiles::parse("duel.nope=1").is_err());
    }
}
}

mod search_tree {
//! Per-player Smitsimax tree, and its reuse from one turn to the next.
//!
//! A node only knows its own player's actions: the child for action `a` is reached
//! whatever the others played. After a real turn, the child for the action this
//! player really took is therefore the right root for the next search.

use crate::game::ACTIONS;

pub const MAX_NODES: usize = 100_000;

#[derive(Clone, Copy, Default)]
pub struct Node {
    pub visits: [u32; ACTIONS],
    pub value: [f32; ACTIONS],
    pub child: [u32; ACTIONS], // 0 = not expanded (root is never a child)
    pub total: u32,
}

/// Keeps only the subtree under `root`, renumbered so that `root` becomes node 0.
/// Visit counts are scaled by `keep` (means unchanged): old statistics were gathered
/// before the opponents' real moves, so fresh iterations must be able to outvote them.
/// Children whose action is left with no visit are dropped.
pub fn keep_subtree(tree: &mut Vec<Node>, root: u32, keep: f32) {
    let mut kept = vec![tree[root as usize]];
    let mut i = 0;
    while i < kept.len() {
        let n = &mut kept[i];
        for a in 0..ACTIONS {
            let v = (n.visits[a] as f32 * keep) as u32;
            n.value[a] = if n.visits[a] > 0 { n.value[a] / n.visits[a] as f32 * v as f32 } else { 0.0 };
            n.visits[a] = v;
        }
        n.total = n.visits.iter().sum();
        for a in 0..ACTIONS {
            let c = kept[i].child[a];
            // A child left without visits would make the search play its subtree at
            // random (the tree policy is blind until visited), worse than a rollout.
            kept[i].child[a] = 0;
            if c != 0 && kept[i].visits[a] > 0 {
                kept[i].child[a] = kept.len() as u32;
                kept.push(tree[c as usize]);
            }
        }
        i += 1;
    }
    *tree = kept;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keep_subtree_renumbers_the_kept_branch() {
        // 0 -a1-> 1 -a2-> 3 -a0-> 4, 0 -a0-> 2 (not under 1).
        let mut tree = vec![Node::default(); 5];
        tree[0].child[1] = 1;
        tree[0].child[0] = 2;
        tree[1].child[2] = 3;
        tree[1].visits[2] = 8;
        tree[1].value[2] = 4.0;
        tree[3].visits[0] = 1;
        tree[3].child[0] = 4;
        keep_subtree(&mut tree, 1, 0.5);
        assert_eq!(tree.len(), 2);
        assert_eq!((tree[0].child[2], tree[0].visits[2], tree[0].value[2], tree[0].total), (1, 4, 2.0, 4));
        assert_eq!((tree[1].visits[0], tree[1].value[0], tree[1].total), (0, 0.0, 0), "one visit scaled to none");
        assert_eq!(tree[1].child[0], 0, "node 4 is dropped: its action has no visit left");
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

use crate::game::{neighbor, Bomb, State, BOMB_TIMER, P};

pub struct SyncCheck {
    my_id: usize,
    /// Last turn: state, my action, predicted action of every player.
    prev: Option<(State, usize, [usize; P])>,
    pub predictions: u32,
    pub hits: u32,
    pub desyncs: u32,
    /// Boxes destroyed so far per player, replayed from the real moves.
    pub scored: [i32; P],
    /// What every player really played last turn (opponents inferred), once known.
    pub last_actions: Option<[usize; P]>,
}

/// Opponent action that explains the move from `before` to `after`.
fn infer_action(before: &State, after: &State, p: usize) -> usize {
    let (from, to) = (before.players[p].pos, after.players[p].pos);
    let dir = (0..5).find(|&d| neighbor(from, d) == Some(to)).unwrap_or(0);
    let placed = !before.bomb_at(from)
        && after.bombs().iter().any(|b| b.pos == from && b.owner as usize == p && b.timer == BOMB_TIMER);
    dir + if placed { 5 } else { 0 }
}

fn sorted_bombs(s: &State) -> Vec<Bomb> {
    let mut v = s.bombs().to_vec();
    v.sort_by_key(|b| (b.pos, b.owner));
    v
}

impl SyncCheck {
    pub fn new(my_id: usize) -> SyncCheck {
        SyncCheck { my_id, prev: None, predictions: 0, hits: 0, desyncs: 0, scored: [0; P], last_actions: None }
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
        self.last_actions = Some(acts);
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
        let living = |s: &State| s.players.iter().filter(|p| p.alive).copied().collect::<Vec<_>>();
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
use opening::Opening;
use search::{Budget, Search};
use search_config::Profiles;
use std::io::{self, BufRead, Write};
use std::time::{Duration, Instant};
use sync_check::SyncCheck;

const FIRST_TURN_MS: u64 = 900;
/// Part of the first turn given to the opening plan (when `plan_depth > 0`).
const OPENING_MS: u64 = 650;
/// Kept well under 100 ms: CodinGame machines are noisy (85 ms timed out once, and
/// some Legend games still timed out at 80 ms).
const TURN_MS: u64 = 75;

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
    let mut search = Search::new(0x9E37_79B9_7F4A_7C15, Profiles::default());
    let mut sync = SyncCheck::new(my_id);
    let mut out = io::stdout();
    let mut budget = Duration::from_millis(FIRST_TURN_MS);
    let profiles = Profiles::default();
    let mut opening = Opening::none();
    let mut turn = 0usize;

    while let Some(mut state) = turn_input::read_turn(&mut lines) {
        let start = Instant::now();
        if turn == 0 {
            // First turn: dump the map and player spots (used to model maps in the arena).
            let spots: Vec<_> = state.players.iter().filter(|p| p.alive).map(|p| xy(p.pos)).collect();
            eprintln!("MAP {} players={spots:?}", turn_input::grid_rows(&state).join("/"));
        }
        sync.observe(&state);
        state.scored = sync.scored; // not in the input
        if let Some(acts) = sync.last_actions {
            search.advance(acts);
        }
        let cfg = profiles.for_root(&state);
        if turn == 0 && cfg.plan_depth > 0 {
            let until = Budget::Until(start + Duration::from_millis(OPENING_MS));
            opening = Opening::plan(&state, my_id, &cfg, until, 0x5851_F42D_4C95_7F2D);
            eprintln!("opening plan: {} turns", opening.len());
        }
        let res = search.run(&state, my_id, Budget::Until(start + budget));
        budget = Duration::from_millis(TURN_MS);
        let chosen = res.actions[my_id];
        let planned = opening.follow(turn, &state, my_id, chosen, &search.root_stats(my_id), &cfg);
        let mine = planned.unwrap_or(chosen);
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
