mod beam {
use std::collections::HashSet;
use std::hash::{BuildHasherDefault, Hasher};
use crate::beam_config::BeamConfig;
use crate::beam_eval::{Eval, DEAD};
use crate::game::{State, ACTIONS, N, P};
use crate::search::Budget;
pub const MAX_LEVEL: usize = 40;
const CLOCK_EVERY: u64 = 64;
pub struct Plan {
pub first: usize,
pub line: Vec<usize>,
pub score: f32,
pub levels: usize,
pub nodes: u64,
}
#[derive(Clone)]
struct Node {
state: State,
score: f32,
hash: u64,
line: [u8; MAX_LEVEL],
}
#[derive(Default)]
struct PassThrough(u64);
impl Hasher for PassThrough {
fn finish(&self) -> u64 {
self.0
}
fn write(&mut self, _: &[u8]) {
unreachable!("only u64 keys")
}
fn write_u64(&mut self, v: u64) {
self.0 = v;
}
}
type HashSet64 = HashSet<u64, BuildHasherDefault<PassThrough>>;
fn mix(mut z: u64) -> u64 {
z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
z ^ (z >> 31)
}
fn state_hash(s: &State) -> u64 {
let mut h = 0u64;
for (p, pl) in s.players.iter().enumerate() {
let packed = (pl.pos as u64) | (pl.bombs_left as u64) << 8 | (pl.range as u64) << 16 | (pl.alive as u64) << 24;
h = mix(h ^ packed ^ (s.scored[p] as u64) << 32 ^ (p as u64) << 60);
}
s.bombs().iter().fold(h, |acc, b| {
acc.wrapping_add(mix((b.pos as u64) | (b.timer as u64) << 8 | (b.owner as u64) << 16 | (b.range as u64) << 24 | 1 << 40))
})
}
struct Clock {
budget: Budget,
nodes: u64,
}
impl Clock {
fn spent(&self) -> bool {
match self.budget {
Budget::Iterations(n) => self.nodes >= n as u64,
Budget::Until(t) => self.nodes & (CLOCK_EVERY - 1) == 0 && std::time::Instant::now() >= t,
}
}
}
pub fn plan(root: &State, me: usize, allowed: u16, opponents: &[Vec<usize>; P], cfg: &BeamConfig, budget: Budget) -> Plan {
let mut clock = Clock { budget, nodes: 0 };
let eval = Eval::new(cfg, root);
let mut answer = Plan { first: 0, line: vec![0], score: DEAD, levels: 0, nodes: 0 };
if !root.players[me].alive {
return answer;
}
let mut level = vec![Node { state: root.clone(), score: 0.0, hash: state_hash(root), line: [0; MAX_LEVEL] }];
let mut children: Vec<Node> = Vec::new();
let mut seen = HashSet64::default();
let mut order: Vec<u32> = Vec::new();
let mut per_cell = [0u16; N];
for depth in 0..MAX_LEVEL {
children.clear();
let mut acts = [0usize; P];
for (q, line) in opponents.iter().enumerate() {
acts[q] = line.get(depth).copied().unwrap_or(0);
}
let mut out_of_budget = false;
'expand: for node in &level {
let legal = node.state.legal_mask(me);
let mask = if depth == 0 && legal & allowed != 0 { legal & allowed } else { legal };
for a in (0..ACTIONS).filter(|&a| mask & (1 << a) != 0) {
if clock.spent() && (answer.levels > 0 || !children.is_empty()) {
out_of_budget = true;
break 'expand;
}
let mut state = node.state.clone();
acts[me] = a;
state.step(acts);
clock.nodes += 1;
let mut line = node.line;
line[depth] = a as u8;
let score = eval.evaluate(cfg, &state, me);
children.push(Node { hash: state_hash(&state), state, score, line });
}
}
if children.is_empty() {
break;
}
order.clear();
order.extend(0..children.len() as u32);
order.sort_unstable_by(|&i, &j| {
let (a, b) = (&children[i as usize], &children[j as usize]);
b.score.total_cmp(&a.score).then(a.hash.cmp(&b.hash))
});
let next = select(&mut children, &order, &eval, cfg, me, &mut seen, &mut per_cell);
answer.levels = depth + 1;
let best = next.first().unwrap_or(&children[order[0] as usize]);
answer.line = best.line[..=depth].iter().map(|&a| a as usize).collect();
answer.first = answer.line[0];
answer.score = best.score;
if out_of_budget || next.is_empty() {
break;
}
level = next;
}
answer.nodes = clock.nodes;
answer
}
fn select(children: &mut [Node], order: &[u32], eval: &Eval, cfg: &BeamConfig, me: usize, seen: &mut HashSet64, per_cell: &mut [u16; N]) -> Vec<Node> {
seen.clear();
per_cell.fill(0);
let mut next = Vec::with_capacity(cfg.width);
let mut trapped: Vec<u32> = Vec::new();
for &i in order {
let c = &mut children[i as usize];
let cell = c.state.players[me].pos as usize;
if !c.state.players[me].alive || per_cell[cell] as usize >= cfg.local || !seen.insert(c.hash) {
continue;
}
if eval.trapped(cfg, &c.state, me) {
c.score -= cfg.unsafe_cost;
trapped.push(i);
continue;
}
per_cell[cell] += 1;
next.push(c.clone());
if next.len() == cfg.width {
return next;
}
}
let room = cfg.width - next.len();
next.extend(trapped.iter().take(room).map(|&i| children[i as usize].clone()));
next
}
}
mod beam_config {
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BeamConfig {
pub enabled: bool,
pub leaf: bool,
pub width: usize,
pub local: usize,
pub decay: f32,
pub range_a: f32,
pub range_b: f32,
pub bomb_a: f32,
pub bomb_b: f32,
pub bomb_c: f32,
pub spread: f32,
pub centre: f32,
pub box_dist: f32,
pub unsafe_cost: f32,
pub opp_ms: u64,
pub opp_width: usize,
pub kill_cap: u32,
}
impl Default for BeamConfig {
fn default() -> BeamConfig {
BeamConfig {
enabled: false,
leaf: false,
width: 500,
local: 12,
decay: 0.95,
range_a: 0.9,
range_b: 0.4,
bomb_a: 3.4,
bomb_b: 1.7,
bomb_c: 0.7,
spread: 0.05,
centre: 0.04,
box_dist: 0.1,
unsafe_cost: 500.0,
opp_ms: 5,
opp_width: 100,
kill_cap: 3000,
}
}
}
#[allow(dead_code)]
impl BeamConfig {
pub fn set(&mut self, key: &str, value: &str) -> Result<(), String> {
use crate::search_config::num;
let c = self;
match key {
"beam_leaf" => c.leaf = num(key, value)?,
"beam_width" => c.width = num(key, value)?,
"beam_local" => c.local = num(key, value)?,
"beam_decay" => c.decay = num(key, value)?,
"beam_range_a" => c.range_a = num(key, value)?,
"beam_range_b" => c.range_b = num(key, value)?,
"beam_bomb_a" => c.bomb_a = num(key, value)?,
"beam_bomb_b" => c.bomb_b = num(key, value)?,
"beam_bomb_c" => c.bomb_c = num(key, value)?,
"beam_spread" => c.spread = num(key, value)?,
"beam_centre" => c.centre = num(key, value)?,
"beam_box_dist" => c.box_dist = num(key, value)?,
"beam_unsafe" => c.unsafe_cost = num(key, value)?,
"beam_opp_ms" => c.opp_ms = num(key, value)?,
"beam_opp_width" => c.opp_width = num(key, value)?,
"beam_kill_cap" => c.kill_cap = num(key, value)?,
_ => return Err(format!("unknown key `{key}`")),
}
Ok(())
}
pub fn check(&self) -> Result<(), String> {
if self.width == 0 || self.local == 0 || self.opp_width == 0 {
return Err("beam_width, beam_local and beam_opp_width must be >= 1".into());
}
if !(0.0..=1.0).contains(&self.decay) {
return Err("beam_decay must be 0..=1".into());
}
Ok(())
}
}
}
mod beam_eval {
use crate::beam_config::BeamConfig;
use crate::bitboard::Bits;
use crate::escape::can_escape;
use crate::game::{xy, State, MAX_BOMBS, N, P};
pub const DEAD: f32 = -1000.0;
const BASE_RANGE: i32 = 3;
const BASE_BOMBS: i32 = 1;
const CROWDED_BOXES: usize = 20;
const CENTRE: (i32, i32) = (6, 5);
fn manhattan(a: u8, b: u8) -> i32 {
let ((ax, ay), (bx, by)) = (xy(a), xy(b));
(ax - bx).abs() + (ay - by).abs()
}
pub fn future_boxes(cfg: &BeamConfig, s: &State, me: usize) -> f32 {
let bombs = s.bombs();
if !bombs.iter().any(|b| b.owner as usize == me) {
return 0.0;
}
let mut order = [0u8; MAX_BOMBS];
for (i, o) in order.iter_mut().enumerate().take(bombs.len()) {
*o = i as u8;
}
let order = &mut order[..bombs.len()];
order.sort_unstable_by_key(|&i| (bombs[i as usize].timer, i));
let mut claimed = Bits::EMPTY;
let mut value = 0.0;
for b in order.iter().map(|&i| &bombs[i as usize]) {
let worth = cfg.decay.powi(b.timer as i32);
s.for_blast(b.pos, b.range, |c| {
if s.boxes[c as usize] && !claimed.has(c) {
claimed.set(c);
if b.owner as usize == me {
value += worth;
}
}
});
}
value
}
pub fn items(cfg: &BeamConfig, s: &State, me: usize) -> f32 {
let pl = s.players[me];
let on_map = s.bombs().iter().filter(|b| b.owner as usize == me).count() as i32;
let range = (pl.range as i32 - BASE_RANGE).max(0) as f32;
let bombs = (pl.bombs_left as i32 + on_map - BASE_BOMBS).max(0) as f32;
cfg.range_a * range.min(5.0) + cfg.range_b * range + cfg.bomb_a * bombs.min(2.0) + cfg.bomb_b * bombs.min(4.0) + cfg.bomb_c * bombs
}
pub struct Eval {
root_scored: [i32; P],
place: [f32; N],
}
impl Eval {
pub fn new(cfg: &BeamConfig, root: &State) -> Eval {
let boxes: Vec<u8> = (0..N).filter(|&c| root.boxes[c]).map(|c| c as u8).collect();
let place = std::array::from_fn(|c| {
let c = c as u8;
if boxes.len() > CROWDED_BOXES {
let (x, y) = xy(c);
cfg.centre * ((x - CENTRE.0).abs() + (y - CENTRE.1).abs()) as f32
} else if boxes.is_empty() {
0.0
} else {
cfg.box_dist * boxes.iter().map(|&b| manhattan(c, b)).sum::<i32>() as f32 / boxes.len() as f32
}
});
Eval { root_scored: root.scored, place }
}
pub fn position(&self, cfg: &BeamConfig, s: &State, me: usize) -> f32 {
let pos = s.players[me].pos;
let spread: i32 = (0..P).filter(|&q| q != me && s.players[q].alive).map(|q| manhattan(pos, s.players[q].pos)).sum();
cfg.spread * spread as f32 - self.place[pos as usize]
}
pub fn evaluate(&self, cfg: &BeamConfig, s: &State, me: usize) -> f32 {
if !s.players[me].alive {
return DEAD;
}
let gained = (s.scored[me] - self.root_scored[me]) as f32;
gained + future_boxes(cfg, s, me) + items(cfg, s, me) + self.position(cfg, s, me)
}
pub fn trapped(&self, cfg: &BeamConfig, s: &State, me: usize) -> bool {
cfg.unsafe_cost > 0.0 && in_danger(s, me) && !can_escape(s.clone(), me)
}
pub fn leaf_rewards(&self, cfg: &BeamConfig, s: &State, in_game: &[bool; P], death: f32) -> [f32; P] {
std::array::from_fn(|p| match (in_game[p], s.players[p].alive) {
(false, _) => 0.0,
(true, false) => (s.scored[p] - self.root_scored[p]) as f32 - death,
(true, true) => self.evaluate(cfg, s, p),
})
}
}
fn in_danger(s: &State, me: usize) -> bool {
let pos = s.players[me].pos;
s.bombs().iter().any(|b| s.blast(b.pos, b.range).has(pos))
}
}
mod beam_opponents {
use crate::beam::plan;
use crate::beam_config::BeamConfig;
use crate::escape::{can_escape, sealed_mask};
use crate::game::{xy, State, ACTIONS, P};
use crate::search::Budget;
const MAX_TRAPPERS: usize = 2;
pub fn predict(root: &State, me: usize, cfg: &BeamConfig, budget_for: impl Fn() -> Budget) -> [Vec<usize>; P] {
let still: [Vec<usize>; P] = std::array::from_fn(|_| Vec::new());
let opp_cfg = BeamConfig { width: cfg.opp_width, ..*cfg };
std::array::from_fn(|q| {
if q == me || !root.players[q].alive || cfg.opp_ms == 0 {
return Vec::new();
}
plan(root, q, u16::MAX, &still, &opp_cfg, budget_for()).line
})
}
pub fn root_mask(root: &State, me: usize, cfg: &BeamConfig) -> u16 {
let legal = root.legal_mask(me);
let open = legal & !sealed_mask(root, me, false);
if open == 0 {
return legal;
}
let safe = open & !killable_mask(root, me, open, cfg.kill_cap);
if safe == 0 {
open
} else {
safe
}
}
fn manhattan(a: u8, b: u8) -> i32 {
let ((ax, ay), (bx, by)) = (xy(a), xy(b));
(ax - bx).abs() + (ay - by).abs()
}
fn bomb_lines(root: &State, q: usize) -> Vec<[usize; 2]> {
let legal = root.legal_mask(q);
let mut lines = vec![[0, 0], [5, 0]];
for dir in (0..5).filter(|&d| legal & (1 << d) != 0) {
lines.push([dir, 5]);
lines.push([dir + 5, 5]);
}
lines
}
pub fn killable_mask(root: &State, me: usize, candidates: u16, cap: u32) -> u16 {
let pos = root.players[me].pos;
let mut near: Vec<(i32, usize)> = (0..P)
.filter(|&q| q != me && root.players[q].alive && root.players[q].bombs_left > 0)
.map(|q| (manhattan(pos, root.players[q].pos), q))
.filter(|&(d, q)| d <= root.players[q].range as i32 + 2)
.collect();
near.sort_unstable();
near.truncate(MAX_TRAPPERS);
if near.is_empty() || cap == 0 {
return 0;
}
let options: Vec<Vec<[usize; 2]>> = near.iter().map(|&(_, q)| bomb_lines(root, q)).collect();
let combos: usize = options.iter().map(Vec::len).product();
let mut checks = 0u32;
let mut killable = 0u16;
for a in (0..ACTIONS).filter(|&a| candidates & (1 << a) != 0) {
for combo in 0..combos {
let mut lines = [[0usize; 2]; P];
let mut rest = combo;
for (k, &(_, q)) in near.iter().enumerate() {
lines[q] = options[k][rest % options[k].len()];
rest /= options[k].len();
}
match escapes(root, me, a, &lines, &mut checks, cap) {
Some(true) => {}
Some(false) => {
killable |= 1 << a;
break;
}
None => return killable,
}
}
}
killable
}
fn escapes(root: &State, me: usize, a: usize, lines: &[[usize; 2]; P], checks: &mut u32, cap: u32) -> Option<bool> {
let mut first = root.clone();
let mut acts: [usize; P] = std::array::from_fn(|q| lines[q][0]);
acts[me] = a;
first.step(acts);
if !first.players[me].alive {
return Some(false);
}
let legal = first.legal_mask(me);
for b in (0..ACTIONS).filter(|&b| legal & (1 << b) != 0) {
if *checks >= cap {
return None;
}
let mut second = first.clone();
let mut acts: [usize; P] = std::array::from_fn(|q| lines[q][1]);
acts[me] = b;
second.step(acts);
*checks += 1;
if second.players[me].alive && can_escape(second, me) {
return Some(true);
}
}
Some(false)
}
}
mod beam_turn {
use std::time::{Duration, Instant};
use crate::beam::plan;
use crate::beam_config::BeamConfig;
use crate::beam_opponents::{predict, root_mask};
use crate::game::{State, P};
use crate::search::Budget;
const NODES_PER_ITERATION: u32 = 3;
const FINISH_MARGIN: Duration = Duration::from_millis(12);
pub fn decide(root: &State, me: usize, cfg: &BeamConfig, budget: Budget) -> ([usize; P], u32) {
let lines = match budget {
Budget::Until(_) => predict(root, me, cfg, || Budget::Until(Instant::now() + Duration::from_millis(cfg.opp_ms))),
Budget::Iterations(n) => {
let nodes = n.saturating_mul(NODES_PER_ITERATION) as u64 * cfg.opp_ms / 65;
predict(root, me, cfg, || Budget::Iterations(nodes.max(1) as u32))
}
};
let mask = root_mask(root, me, cfg);
let ours = match budget {
Budget::Iterations(n) => Budget::Iterations(n.saturating_mul(NODES_PER_ITERATION)),
Budget::Until(deadline) => Budget::Until(deadline - FINISH_MARGIN),
};
let best = plan(root, me, mask, &lines, cfg, ours);
let mut actions: [usize; P] = std::array::from_fn(|q| lines[q].first().copied().unwrap_or(0));
actions[me] = best.first;
(actions, best.nodes.min(u32::MAX as u64) as u32)
}
}
mod bitboard {
use crate::game::{N, W};
use std::ops::{BitAnd, BitOr, BitOrAssign};
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Bits([u64; 3]);
const fn column(x: usize) -> Bits {
let mut b = [0u64; 3];
let mut c = x;
while c < N {
b[c / 64] |= 1 << (c % 64);
c += W as usize;
}
Bits(b)
}
pub const ALL: Bits = {
let mut b = [u64::MAX; 3];
b[2] = (1 << (N - 128)) - 1;
Bits(b)
};
const NOT_FIRST_COL: Bits = column(0).not_in(ALL);
const NOT_LAST_COL: Bits = column(W as usize - 1).not_in(ALL);
impl Bits {
pub const EMPTY: Bits = Bits([0; 3]);
const fn not_in(self, all: Bits) -> Bits {
Bits([all.0[0] & !self.0[0], all.0[1] & !self.0[1], all.0[2] & !self.0[2]])
}
pub fn is_empty(&self) -> bool {
self.0 == [0; 3]
}
pub fn count(&self) -> u32 {
self.0.iter().map(|w| w.count_ones()).sum()
}
pub fn minus(self, o: Bits) -> Bits {
Bits([self.0[0] & !o.0[0], self.0[1] & !o.0[1], self.0[2] & !o.0[2]])
}
fn up_by(self, k: u32) -> Bits {
let w = self.0;
Bits([w[0] << k, w[1] << k | w[0] >> (64 - k), w[2] << k | w[1] >> (64 - k)]) & ALL
}
fn down_by(self, k: u32) -> Bits {
let w = self.0;
Bits([w[0] >> k | w[1] << (64 - k), w[1] >> k | w[2] << (64 - k), w[2] >> k])
}
pub fn pull(self, d: usize) -> Bits {
match d {
1 => self.down_by(1) & NOT_LAST_COL,
2 => self.up_by(1) & NOT_FIRST_COL,
3 => self.down_by(W as u32),
_ => self.up_by(W as u32),
}
}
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
use crate::game::{neighbor, State, ACTIONS, P};
const HORIZON: usize = 9;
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
pub fn can_escape(mut world: State, p: usize) -> bool {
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
probe.players[p].alive = true;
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
use crate::bitboard::Bits;
pub const W: i32 = 13;
pub const H: i32 = 11;
pub const N: usize = (W * H) as usize;
pub const BOMB_TIMER: u8 = 8;
pub const P: usize = 4;
pub const ACTIONS: usize = 10;
pub const DIRS: [(i32, i32); 5] = [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)];
pub const ITEM_RANGE: u8 = 1;
pub const ITEM_BOMB: u8 = 2;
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
pub items: [u8; N],
bombs: [Bomb; MAX_BOMBS],
bomb_count: usize,
bomb_cells: Bits,
pub players: [Player; P],
pub scored: [i32; P],
doomed: Bits,
}
pub fn idx(x: i32, y: i32) -> u8 {
(y * W + x) as u8
}
pub fn xy(pos: u8) -> (i32, i32) {
(pos as i32 % W, pos as i32 / W)
}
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
#[inline]
pub fn neighbor(pos: u8, dir: usize) -> Option<u8> {
let n = NEIGHBORS[pos as usize][dir];
(n != OFF_GRID).then_some(n)
}
impl State {
pub fn empty() -> State {
let p = Player { pos: 0, bombs_left: 1, range: 3, alive: true };
let gone = Player { alive: false, ..p };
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
pub fn blast(&self, pos: u8, range: u8) -> Bits {
let mut area = Bits::EMPTY;
self.for_blast(pos, range, |c| area.set(c));
area
}
pub fn legal_mask(&self, p: usize) -> u16 {
let pl = self.players[p];
if !pl.alive {
return 1;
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
let mut hit = [Bits::EMPTY; P];
while sp > 0 {
sp -= 1;
let b = self.bombs[stack[sp]];
let area = self.blast(b.pos, b.range);
hit[b.owner as usize] |= area;
for (j, other) in self.bombs[..n].iter().enumerate() {
if exploded & (1 << j) == 0 && area.has(other.pos) {
exploded |= 1 << j;
stack[sp] = j;
sp += 1;
}
}
}
let all = hit[0] | hit[1] | hit[2] | hit[3];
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
self.items[c as usize] = 0;
}
}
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
self.boxes[c as usize] = false;
}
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
pub fn step(&mut self, actions: [usize; P]) -> [i32; P] {
let gains = self.explode();
self.act(actions);
gains
}
}
}
mod free_quadrant {
use crate::bitboard::Bits;
use crate::game::{State, N, P, W};
use crate::heuristic::BoxRays;
use std::sync::OnceLock;
const HOMES: [(bool, bool); P] = [(false, false), (true, true), (true, false), (false, true)];
const MAX_STEPS: u32 = 40;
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
pub fn free_cells(s: &State) -> Bits {
let q = quadrants();
(0..P).filter(|&p| !s.players[p].alive).fold(Bits::EMPTY, |acc, p| acc | q[p])
}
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
}
mod heuristic {
use crate::bitboard::{Bits, ALL};
use crate::game::{State, P, W};
#[cfg(test)]
pub const FAR: u8 = u8::MAX;
const MAX_STEPS: usize = W as usize - 1;
pub struct BoxRays {
pub walkable: Bits,
pub boxes: Bits,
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
let longest = s.players.iter().filter(|p| p.alive).map(|p| p.range as usize).max().unwrap_or(1);
let mut hit = [[Bits::EMPTY; 4]; MAX_STEPS + 1];
for k in 1..longest.clamp(1, MAX_STEPS + 1) {
for d in 0..4 {
hit[k][d] = (boxes | (open & hit[k - 1][d])).pull(d + 1);
}
}
BoxRays { walkable, boxes, hit }
}
pub fn boxes_hit(&self, c: u8, range: u8) -> i32 {
let k = (range as usize).saturating_sub(1).min(MAX_STEPS);
self.boxes.has(c) as i32 + self.hit[k].iter().filter(|m| m.has(c)).count() as i32
}
}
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
use crate::free_quadrant;
use crate::game::{State, H, ITEM_BOMB, P, W};
use crate::heuristic::{potentials, BoxRays};
use crate::search_config::SearchConfig;
const REWARD_SCALE: f32 = 0.2;
const ALIVE: u8 = u8::MAX;
pub const BOXES: usize = 0;
pub const DEATH: usize = 1;
pub const WIN: usize = 2;
pub const ITEMS: usize = 3;
pub const LEAF_BOXES: usize = 4;
pub const POTENTIAL: usize = 5;
pub const FREE: usize = 6;
pub const PRESS: usize = 7;
#[allow(dead_code)]
pub const TRADED: usize = 8;
#[allow(dead_code)]
pub const PARTS: [&str; 9] = ["boxes", "death", "win", "items", "leaf_box", "potential", "free", "press", "traded"];
const MAX_DIST: f32 = (W - 1 + H - 1) as f32;
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chase {
pub me: usize,
pub target: usize,
}
impl Chase {
pub fn at(root: &State, me: usize) -> Option<Chase> {
if !root.players[me].alive {
return None;
}
let left = root.boxes.iter().filter(|&&b| b).count() as i32;
let rivals = || (0..P).filter(move |&q| q != me && root.players[q].alive);
if rivals().any(|q| root.scored[q] - root.scored[me] <= left) {
return None;
}
let target = rivals().min_by_key(|&q| distance(root.players[me].pos, root.players[q].pos))?;
Some(Chase { me, target })
}
}
fn distance(a: u8, b: u8) -> i32 {
let (a, b) = (a as i32, b as i32);
(a % W - b % W).abs() + (a / W - b / W).abs()
}
pub struct Tally {
score: [f32; P],
#[cfg(feature = "breakdown")]
parts: [[f32; P]; TRADED],
chase: Option<Chase>,
died_at: [u8; P],
penalty: [f32; P],
picked: [f32; P],
discount: f32,
}
impl Tally {
pub fn new() -> Tally {
Tally {
score: [0.0; P],
#[cfg(feature = "breakdown")]
parts: [[0.0; P]; TRADED],
chase: None,
died_at: [ALIVE; P],
penalty: [0.0; P],
picked: [0.0; P],
discount: 1.0,
}
}
pub fn with_chase(mut self, chase: Option<Chase>) -> Tally {
self.chase = chase;
self
}
fn spared(&self, cfg: &SearchConfig, p: usize) -> bool {
cfg.fearless && matches!(self.chase, Some(c) if c.me == p)
}
#[inline(always)]
fn credit(&mut self, _part: usize, p: usize, v: f32) {
self.score[p] += v;
#[cfg(feature = "breakdown")]
{
self.parts[_part][p] += v;
}
}
pub fn explosions(&mut self, cfg: &SearchConfig, s: &State, was_alive: &[bool; P], gains: &[i32; P], round: usize) {
let discount = self.discount;
let died = |p: &usize| was_alive[*p] && !s.players[*p].alive;
let alive = was_alive.iter().filter(|&&a| a).count();
let before: [i32; P] = std::array::from_fn(|p| s.scored[p] - gains[p]);
let spared: [bool; P] = std::array::from_fn(|p| self.spared(cfg, p));
for p in 0..P {
if gains[p] != 0 {
let per_box = box_value(cfg, alive, behind_leader(&before, was_alive, p));
self.credit(BOXES, p, discount * per_box * gains[p] as f32);
}
if died(&p) {
let penalty = if spared[p] { 0.0 } else { discount * cfg.death_value };
self.credit(DEATH, p, -penalty);
self.died_at[p] = round as u8;
self.penalty[p] = penalty;
if cfg.item_void {
self.credit(ITEMS, p, -self.picked[p]);
self.picked[p] = 0.0;
}
}
}
if cfg.mutual_value > 0.0 && (0..P).filter(died).count() > 1 {
let best = (0..P).filter(died).map(|p| s.scored[p]).max().unwrap_or(0);
for p in (0..P).filter(died).filter(|&p| s.scored[p] < best && !spared[p]) {
self.credit(DEATH, p, -(discount * cfg.mutual_value));
}
}
let spared_died = (0..P).filter(died).any(|p| spared[p]);
if s.alive_count() <= 1 && was_alive.iter().filter(|&&a| a).count() > 1 && !spared_died {
for p in (0..P).filter(|&p| s.players[p].alive) {
self.credit(WIN, p, discount * cfg.win_value);
}
}
}
pub fn items(&mut self, cfg: &SearchConfig, s: &State, picked: &[u8; P]) {
for p in (0..P).filter(|&p| picked[p] != 0) {
let worth = self.discount * item_worth(cfg, s, p, picked[p]);
self.credit(ITEMS, p, worth);
self.picked[p] += worth;
}
}
pub fn end_round(&mut self, cfg: &SearchConfig) {
self.discount *= cfg.gamma;
}
pub fn leaf(&mut self, cfg: &SearchConfig, mut s: State) {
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
self.credit(LEAF_BOXES, p, self.discount * per_box[p] * gains[p] as f32);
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
let potential = potentials(&s, &rays, cfg.contest);
for p in (0..P).filter(|&p| s.players[p].alive) {
self.credit(POTENTIAL, p, self.discount * per_box[p] * cfg.potential_weight * potential[p]);
}
if cfg.free_weight > 0.0 {
let reach = free_quadrant::reach(&s, &rays, cfg.door_cost, cfg.contest);
for p in (0..P).filter(|&p| s.players[p].alive) {
self.credit(FREE, p, self.discount * per_box[p] * cfg.free_weight * reach[p]);
}
}
if let Some(c) = self.chase.filter(|c| cfg.press > 0.0 && s.players[c.me].alive && s.players[c.target].alive) {
let gap = distance(s.players[c.me].pos, s.players[c.target].pos) as f32;
self.credit(PRESS, c.me, -self.discount * cfg.press * gap / MAX_DIST);
}
#[cfg(feature = "profile")]
crate::search::probe::add(13, t);
}
pub fn rewards(&self, cfg: &SearchConfig, in_game: &[bool; P]) -> [f32; P] {
let players = in_game.iter().filter(|&&g| g).count().max(2) as f32;
let total: f32 = (0..P).filter(|&p| in_game[p]).map(|p| self.score[p]).sum();
std::array::from_fn(|p| {
if !in_game[p] {
return 0.0;
}
let traded: f32 = if cfg.trade || self.died_at[p] == ALIVE {
0.0
} else {
(0..P).filter(|&q| q != p && in_game[q] && self.died_at[q] == self.died_at[p]).map(|q| self.penalty[q]).sum()
};
REWARD_SCALE * (self.score[p] - (total + traded - self.score[p]) / (players - 1.0))
})
}
#[cfg(feature = "breakdown")]
pub fn reward_parts(&self, cfg: &SearchConfig, in_game: &[bool; P], me: usize) -> [f32; PARTS.len()] {
let others = in_game.iter().filter(|&&g| g).count().max(2) as f32 - 1.0;
let mut out = [0.0; PARTS.len()];
for (k, part) in self.parts.iter().enumerate() {
let rest: f32 = (0..P).filter(|&q| q != me && in_game[q]).map(|q| part[q]).sum();
out[k] = REWARD_SCALE * (part[me] - rest / others);
}
let reward = self.rewards(cfg, in_game)[me];
out[TRADED] = reward - out[..TRADED].iter().sum::<f32>();
out
}
}
const LEAD_SPAN: i32 = 5;
pub fn box_value(cfg: &SearchConfig, alive: usize, behind: i32) -> f32 {
let lead = cfg.box_lead * behind.clamp(-LEAD_SPAN, LEAD_SPAN) as f32 / LEAD_SPAN as f32;
(1.0 + cfg.box_slope * alive.saturating_sub(2) as f32 + lead).max(0.1)
}
fn behind_leader(scored: &[i32; P], alive: &[bool; P], p: usize) -> i32 {
(0..P).filter(|&q| q != p && alive[q]).map(|q| scored[q] - scored[p]).max().unwrap_or(0)
}
const START_RANGE: i32 = 3;
const START_BOMBS: i32 = 1;
const BALANCE_MIN: f32 = 0.25;
const BALANCE_MAX: f32 = 2.0;
const SCARCITY_BOXES: f32 = 20.0;
fn item_worth(cfg: &SearchConfig, s: &State, p: usize, kind: u8) -> f32 {
let pl = &s.players[p];
let on_map = s.bombs().iter().filter(|b| b.owner as usize == p).count() as i32;
let (capacity, range) = (pl.bombs_left as i32 + on_map, pl.range as i32);
let (cap_before, range_before) = if kind == ITEM_BOMB { (capacity - 1, range) } else { (capacity, range - 1) };
let lean = ((range_before - START_RANGE) - (cap_before - START_BOMBS)) as f32;
let (value, cap, extra, before, sign) = if kind == ITEM_BOMB {
(cfg.bomb_item, cfg.bomb_cap, cfg.bomb_extra, cap_before, 1.0)
} else {
(cfg.range_item, cfg.range_cap, cfg.range_extra, range_before, -1.0)
};
let balance = (1.0 + sign * cfg.item_balance * lean).clamp(BALANCE_MIN, BALANCE_MAX);
let mut value = if cfg.item_balance > 0.0 { value * balance } else { value };
if cfg.item_curve {
let have = if kind == ITEM_BOMB { cap_before as f32 / START_BOMBS as f32 } else { range_before as f32 / START_RANGE as f32 };
value /= have.max(1.0);
}
if cfg.item_scarcity > 0.0 {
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
pub struct Rng(u64);
impl Rng {
pub fn new(seed: u64) -> Rng {
Rng(seed | 1)
}
pub fn next_u64(&mut self) -> u64 {
self.0 ^= self.0 << 13;
self.0 ^= self.0 >> 7;
self.0 ^= self.0 << 17;
self.0
}
pub fn pick(&mut self, mask: u16) -> usize {
let k = (self.next_u64() % mask.count_ones() as u64) as u32;
nth_set_bit(mask, k)
}
}
pub fn nth_set_bit(mask: u16, k: u32) -> usize {
let mut m = mask;
for _ in 0..k {
m &= m - 1;
}
m.trailing_zeros() as usize
}
}
mod rollout {
use crate::bitboard::Bits;
use crate::game::{neighbor, State, N};
use crate::rng::nth_set_bit;
use crate::rollout_targets::hits_fresh_box;
pub fn danger_map(s: &State) -> Bits {
s.bombs().iter().fold(Bits::EMPTY, |acc, b| acc | s.blast(b.pos, b.range))
}
pub fn escape_moves(s: &State, pos: u8, moves: u16, danger: &Bits) -> u16 {
let mut first = [0u16; N];
let mut depth = [u8::MAX; N];
let mut layer = [0u8; N];
let mut len = 0;
for dir in (0..5).filter(|&d| moves & (1 << d) != 0) {
let Some(n) = neighbor(pos, dir) else { continue };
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
pub struct Policy<'a> {
pub escape: bool,
pub bomb_odds: u64,
pub seek: Option<(&'a [u8; N], u64, u64)>,
}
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
if nearer != 0 && (rnd >> 48) & 3 >= 4u64.saturating_sub(share) {
pool = nearer;
}
if hits_fresh_box(s, pos, s.players[p].range, danger) {
odds = box_odds;
}
}
let dir = nth_set_bit(pool, ((rnd >> 8) % pool.count_ones() as u64) as u32);
let legal = mask & (1 << (dir + 5)) != 0;
#[allow(clippy::manual_is_multiple_of)]
let bomb = legal && rnd % odds == 0;
dir + if bomb { 5 } else { 0 }
}
}
mod rollout_targets {
use crate::bitboard::Bits;
use crate::game::{neighbor, State, N};
pub const FAR: u8 = u8::MAX;
pub fn hits_fresh_box(s: &State, pos: u8, range: u8, danger: &Bits) -> bool {
let mut hit = false;
s.for_blast(pos, range, |c| hit |= s.boxes[c as usize] && !danger.has(c));
hit
}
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
use crate::beam_eval::Eval;
use crate::beam_turn;
use crate::escape::sealed_mask;
use crate::game::{State, ACTIONS, N, P};
use crate::heuristic::BoxRays;
use crate::reward::{Chase, Tally};
#[cfg(feature = "breakdown")]
use crate::reward::PARTS;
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
pub actions: [usize; P],
pub iterations: u32,
}
#[derive(Clone, Copy)]
pub enum Budget {
Until(Instant),
#[allow(dead_code)]
Iterations(u32),
}
pub struct Search {
trees: [Tree; P],
rng: Rng,
profiles: Profiles,
cfg: SearchConfig,
prev: Option<(State, [bool; P])>,
last: [usize; P],
box_dist: [[u8; N]; P],
me: usize,
chase: Option<Chase>,
leaf_eval: Option<Eval>,
ln: Vec<f32>,
#[cfg(feature = "breakdown")]
breakdown: [([f64; PARTS.len()], u32); ACTIONS],
#[cfg(feature = "breakdown")]
force: Option<usize>,
}
struct Walk {
node: [u32; P],
expanded: [bool; P],
path: [[(u32, u8); MAX_DEPTH]; P],
len: [usize; P],
}
impl Search {
pub fn new(seed: u64, profiles: Profiles) -> Search {
let trees = std::array::from_fn(|_| Tree::new());
Search {
trees,
rng: Rng::new(seed),
profiles,
cfg: profiles.quad,
prev: None,
last: [0; P],
box_dist: [[FAR; N]; P],
me: 0,
chase: None,
leaf_eval: None,
ln: ln_table(),
#[cfg(feature = "breakdown")]
breakdown: [([0.0; PARTS.len()], 0); ACTIONS],
#[cfg(feature = "breakdown")]
force: None,
}
}
pub fn set_me(&mut self, me: usize) {
self.me = me;
}
pub fn run(&mut self, root: &State, budget: Budget) -> SearchResult {
let cfg = self.profiles.for_root(root);
let in_game: [bool; P] = std::array::from_fn(|p| root.players[p].alive);
if cfg.beam.enabled {
for tree in &mut self.trees {
tree.reset();
}
self.cfg = cfg;
self.prev = None;
let (actions, iterations) = beam_turn::decide(root, self.me, &cfg.beam, budget);
self.last = actions;
return SearchResult { actions, iterations };
}
let reused = cfg.tree_reuse && self.reroot(root, &in_game, &cfg);
if !reused {
for tree in &mut self.trees {
tree.reset();
}
}
self.cfg = cfg;
self.chase = if cfg.fearless || cfg.press > 0.0 { Chase::at(root, self.me) } else { None };
self.prev = cfg.tree_reuse.then(|| (root.clone(), in_game));
self.leaf_eval = cfg.beam.leaf.then(|| Eval::new(&cfg.beam, root));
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
if cfg.spare_margin > 0.0 && in_game[self.me] {
actions[self.me] = self.spare_empty_bomb(root, actions[self.me], sealed[self.me]);
}
self.last = actions;
SearchResult { actions, iterations }
}
fn spare_empty_bomb(&self, root: &State, a: usize, banned: u16) -> usize {
const BOMB: usize = 5;
if a < BOMB {
return a;
}
let twin = a - BOMB;
let pl = &root.players[self.me];
if root.legal_mask(self.me) & !banned & (1 << twin) == 0 || BoxRays::new(root).boxes_hit(pl.pos, pl.range) > 0 {
return a;
}
let stats = self.trees[self.me].root_stats();
let ((twin_visits, twin_mean), (_, mean)) = (stats[twin], stats[a]);
if twin_visits > 0 && twin_mean >= mean - self.cfg.spare_margin {
twin
} else {
a
}
}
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
#[allow(dead_code)]
pub fn root_stats(&self, p: usize) -> [(u32, f32); ACTIONS] {
self.trees[p].root_stats()
}
#[cfg(feature = "breakdown")]
pub fn force_root(&mut self, action: Option<usize>) {
self.force = action;
}
#[cfg(feature = "breakdown")]
pub fn reward_parts(&self) -> [Option<[f64; PARTS.len()]>; ACTIONS] {
self.breakdown.map(|(sum, n)| (n > 0).then(|| sum.map(|v| v / n as f64)))
}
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
let mut tally = Tally::new().with_chase(self.chase);
let play_on = cfg.play_on && root.alive_count() <= 2;
let mut game_over = false;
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
game_over = true;
break;
}
let acts = self.choose_actions(&s, &mut walk);
let picked = timed!(6, s.act(acts));
timed!(7, {
tally.items(&cfg, &s, &picked);
tally.end_round(&cfg);
});
}
let rewards = if let Some(eval) = &self.leaf_eval {
eval.leaf_rewards(&cfg.beam, &s, in_game, cfg.death_value)
} else {
if !game_over {
timed!(8, tally.leaf(&cfg, s));
}
tally.rewards(&cfg, in_game)
};
#[cfg(feature = "profile")]
let t_backup = probe::now();
#[cfg(feature = "breakdown")]
if in_game[self.me] && walk.len[self.me] > 0 {
let slot = &mut self.breakdown[walk.path[self.me][0].1 as usize];
for (sum, part) in slot.0.iter_mut().zip(tally.reward_parts(&cfg, in_game, self.me)) {
*sum += part as f64;
}
slot.1 += 1;
}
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
fn choose_actions(&mut self, s: &State, walk: &mut Walk) -> [usize; P] {
let cfg = self.cfg;
let mut acts = [0usize; P];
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
#[cfg(feature = "breakdown")]
let mask = match self.force {
Some(f) if p == self.me && walk.len[p] == 0 && mask & (1 << f) != 0 => 1 << f,
_ => mask,
};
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
fn unit(r: u64) -> f32 {
(r >> 40) as f32 / (1u64 << 24) as f32
}
}
mod search_config {
use crate::beam_config::BeamConfig;
pub const MAX_DEPTH: usize = 24;
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SearchConfig {
pub depth: usize,
pub gamma: f32,
pub ucb_c: f32,
pub bomb_item: f32,
pub bomb_cap: u8,
pub bomb_extra: f32,
pub range_item: f32,
pub range_cap: u8,
pub range_extra: f32,
pub item_balance: f32,
pub item_curve: bool,
pub item_scarcity: f32,
pub mutual_value: f32,
pub death_value: f32,
pub item_void: bool,
pub trade: bool,
pub win_value: f32,
pub play_on: bool,
pub box_slope: f32,
pub box_lead: f32,
pub potential_weight: f32,
pub contest: f32,
pub free_weight: f32,
pub door_cost: u8,
pub opp_noise: f32,
pub seal_veto: bool,
pub seal_trade: bool,
pub pick_share: f32,
pub spare_margin: f32,
pub fearless: bool,
pub press: f32,
pub rollout_escape: bool,
pub rollout_boxes: bool,
pub box_odds: u64,
pub box_share: u64,
pub box_who: u8,
pub tree_reuse: bool,
pub reuse_keep: f32,
pub bomb_odds: u64,
pub beam: BeamConfig,
}
impl Default for SearchConfig {
fn default() -> SearchConfig {
SearchConfig {
depth: 15,
gamma: 0.975,
ucb_c: 0.618,
bomb_item: 1.344,
bomb_cap: 0,
bomb_extra: 0.25,
range_item: 1.344,
range_cap: 0,
range_extra: 0.25,
item_balance: 0.0,
item_curve: false,
item_scarcity: 0.0,
mutual_value: 0.0,
death_value: 5.0,
item_void: false,
trade: false,
win_value: 0.0,
play_on: true,
box_slope: 0.0,
box_lead: 0.0,
potential_weight: 0.768,
contest: 1.0,
free_weight: 0.0,
door_cost: 3,
opp_noise: 0.0,
seal_veto: false,
seal_trade: false,
rollout_escape: false,
rollout_boxes: false,
box_odds: 2,
box_share: 3,
box_who: 0,
tree_reuse: false,
reuse_keep: 1.0,
pick_share: 0.0,
spare_margin: 0.0,
fearless: false,
press: 0.0,
bomb_odds: 12,
beam: BeamConfig::default(),
}
}
}
#[allow(dead_code)]
pub fn num<T: std::str::FromStr>(key: &str, value: &str) -> Result<T, String> {
value.parse().map_err(|_| format!("bad value for {key}: `{value}`"))
}
#[allow(dead_code)]
impl SearchConfig {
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
"free" => c.free_weight = num(key, value)?,
"door" => c.door_cost = num(key, value)?,
"opp_noise" => c.opp_noise = num(key, value)?,
"box_slope" => c.box_slope = num(key, value)?,
"box_lead" => c.box_lead = num(key, value)?,
"seal_veto" => c.seal_veto = num(key, value)?,
"seal_trade" => c.seal_trade = num(key, value)?,
"rollout_escape" => c.rollout_escape = num(key, value)?,
"rollout_boxes" => c.rollout_boxes = num(key, value)?,
"box_odds" => c.box_odds = num(key, value)?,
"box_share" => c.box_share = num(key, value)?,
"box_who" => c.box_who = num(key, value)?,
"tree_reuse" => c.tree_reuse = num(key, value)?,
"reuse_keep" => c.reuse_keep = num(key, value)?,
"pick_share" => c.pick_share = num(key, value)?,
"spare" => c.spare_margin = num(key, value)?,
"fearless" => c.fearless = num(key, value)?,
"press" => c.press = num(key, value)?,
"bomb_odds" => c.bomb_odds = num(key, value)?,
"beam" => c.beam.enabled = num(key, value)?,
k if k.starts_with("beam_") => c.beam.set(k, value)?,
_ => return Err(format!("unknown key `{key}`")),
}
Ok(())
}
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
if self.spare_margin < 0.0 || self.press < 0.0 {
return Err("spare and press must be >= 0".into());
}
if self.free_weight < 0.0 || self.door_cost > 20 {
return Err("free must be >= 0 and door 0..=20".into());
}
if self.box_share > 4 || self.box_who > 2 {
return Err("box_share must be 0..=4 and box_who 0..=2".into());
}
self.beam.check()
}
}
}
mod search_profiles {
use crate::beam_config::BeamConfig;
use crate::game::State;
use crate::search_config::{num, SearchConfig};
#[derive(Clone, Copy, Debug)]
pub struct Profiles {
pub trio: SearchConfig,
pub quad: SearchConfig,
pub duel: SearchConfig,
pub duel_no_boxes: bool,
}
impl Default for Profiles {
fn default() -> Profiles {
let base = SearchConfig { rollout_escape: true, beam: BeamConfig { enabled: true, ..BeamConfig::default() }, ..SearchConfig::default() };
let crowd = SearchConfig {
depth: 15,
gamma: 0.994,
ucb_c: 0.791,
bomb_item: 1.165,
range_item: 1.165,
death_value: 2.0,
win_value: 0.753,
potential_weight: 1.003,
bomb_odds: 7,
box_slope: 0.25,
item_void: true,
contest: 0.75,
..base
};
let duel = SearchConfig {
depth: 14,
gamma: 0.976,
ucb_c: 0.589,
bomb_item: 0.749,
range_item: 0.749,
death_value: 1.746,
win_value: 0.907,
potential_weight: 0.671,
bomb_odds: 10,
box_slope: 0.229,
box_lead: -0.257,
trade: true,
mutual_value: 3.291,
bomb_cap: 4,
range_cap: 5,
contest: 0.866,
..base
};
let trio = SearchConfig {
depth: 18,
gamma: 0.976,
ucb_c: 0.489,
bomb_item: 0.742,
range_item: 0.742,
death_value: 1.112,
win_value: 2.808,
potential_weight: 1.319,
bomb_odds: 7,
box_slope: 0.02,
box_lead: -0.254,
contest: 0.789,
free_weight: 0.5,
door_cost: 6,
..crowd
};
Profiles { trio, quad: crowd, duel, duel_no_boxes: true }
}
}
impl Profiles {
pub fn for_root(&self, root: &State) -> SearchConfig {
let no_boxes = self.duel_no_boxes && !root.boxes.iter().any(|&b| b);
match root.alive_count() {
_ if no_boxes => self.duel,
0..=2 => self.duel,
3 => self.trio,
_ => self.quad,
}
}
#[allow(dead_code)]
pub fn parse(spec: &str) -> Result<Profiles, String> {
let mut pr = Profiles::default();
for pair in spec.split(',').map(str::trim).filter(|p| !p.is_empty()) {
let (key, value) = pair.split_once('=').ok_or(format!("expected key=value, got `{pair}`"))?;
if key == "duel_no_boxes" {
pr.duel_no_boxes = num(key, value)?;
} else if let Some(k) = key.strip_prefix("duel.") {
pr.duel.set(k, value)?;
} else if let Some(k) = key.strip_prefix("trio.") {
pr.trio.set(k, value)?;
} else if let Some(k) = key.strip_prefix("quad.") {
pr.quad.set(k, value)?;
} else if let Some(k) = key.strip_prefix("crowd.") {
pr.trio.set(k, value)?;
pr.quad.set(k, value)?;
} else {
pr.duel.set(key, value)?;
pr.trio.set(key, value)?;
pr.quad.set(key, value)?;
}
}
pr.duel.check()?;
pr.trio.check()?;
pr.quad.check()?;
Ok(pr)
}
}
}
mod search_tree {
use crate::game::ACTIONS;
use crate::rng::Rng;
const MAX_NODES: usize = 100_000;
pub const OUT: u32 = u32::MAX;
#[derive(Clone, Copy, Default)]
struct Node {
visits: [u32; ACTIONS],
value: [f32; ACTIONS],
child: [u32; ACTIONS],
total: u32,
}
pub fn ln_table() -> Vec<f32> {
(0..8192u32).map(|t| (t as f32).ln()).collect()
}
pub struct Tree {
nodes: Vec<Node>,
spare: Vec<Node>,
}
impl Tree {
pub fn new() -> Tree {
Tree { nodes: Vec::new(), spare: Vec::new() }
}
pub fn reroot(&mut self, a: usize, legal: u16, keep: f32) -> bool {
let child = self.nodes.first().map_or(0, |n| n.child[a]) as usize;
if child == 0 || keep <= 0.0 {
self.reset();
return false;
}
let mut kept = std::mem::take(&mut self.spare);
kept.clear();
kept.push(self.nodes[child]);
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
root.child[k] = 0;
}
self.spare = std::mem::replace(&mut self.nodes, kept);
true
}
pub fn reset(&mut self) {
self.nodes.clear();
self.nodes.push(Node::default());
}
pub fn select(&self, node: u32, mask: u16, ucb_c: f32, ln: &[f32], rng: &mut Rng) -> usize {
let n = &self.nodes[node as usize];
let unvisited = (0..ACTIONS).filter(|&a| mask & (1 << a) != 0 && n.visits[a] == 0);
let unvisited_mask = unvisited.fold(0u16, |m, a| m | (1 << a));
if unvisited_mask != 0 {
return rng.pick(unvisited_mask);
}
let t = n.total.max(1);
let log_total = ln.get(t as usize).copied().unwrap_or_else(|| (t as f32).ln());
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
pub fn backup(&mut self, path: &[(u32, u8)], r: f32) {
for &(n, a) in path {
self.add(n, a, r);
}
}
pub fn add(&mut self, n: u32, a: u8, r: f32) {
let node = &mut self.nodes[n as usize];
node.visits[a as usize] += 1;
node.value[a as usize] += r;
node.total += 1;
}
pub fn root_stats(&self) -> [(u32, f32); ACTIONS] {
let n = &self.nodes[0];
std::array::from_fn(|a| (n.visits[a], n.value[a] / n.visits[a].max(1) as f32))
}
pub fn best_root_action(&self) -> usize {
(0..ACTIONS).max_by_key(|&a| self.nodes[0].visits[a]).unwrap_or(0)
}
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
use crate::game::{State, P};
use crate::turn_diff::{infer_action, living, sorted_bombs};
pub struct SyncCheck {
my_id: usize,
prev: Option<(State, usize, [usize; P])>,
pub predictions: u32,
pub hits: u32,
pub desyncs: u32,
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
use crate::game::{neighbor, Bomb, State, BOMB_TIMER};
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
pub fn living(s: &State) -> Vec<crate::game::Player> {
s.players.iter().filter(|p| p.alive).copied().collect()
}
pub fn same_round(sim: &State, real: &State) -> bool {
sim.boxes == real.boxes && sim.items == real.items && living(sim) == living(real) && sorted_bombs(sim) == sorted_bombs(real)
}
}
mod turn_input {
use crate::game::{idx, Bomb, State, H, P, W};
pub fn read_ints(line: &str) -> Vec<i32> {
line.split_whitespace().filter_map(|t| t.parse().ok()).collect()
}
pub fn read_turn(lines: &mut impl Iterator<Item = String>) -> Option<State> {
let mut s = State::empty();
for p in &mut s.players {
p.alive = false;
}
for y in 0..H {
let row = lines.next()?;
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
const FIRST_TURN_MS: u64 = 900;
const TURN_MS: u64 = 65;
fn label(a: usize) -> String {
let dir = ["S", "R", "L", "D", "U"][a % 5];
if a >= 5 { format!("{dir}+B") } else { dir.to_string() }
}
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
let spots: Vec<_> = state.players.iter().filter(|p| p.alive).map(|p| xy(p.pos)).collect();
eprintln!("MAP {} players={spots:?}", turn_input::grid_rows(&state).join("/"));
}
sync.observe(&state);
state.scored = sync.scored;
let res = search.run(&state, Budget::Until(deadline));
let mine = res.actions[my_id];
turn += 1;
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
