//! Beam search for one player (arXiv 2203.09608): level by level, every legal action of
//! `me` from every kept state, the opponents playing fixed action lines (stay once a line
//! runs out). Each level keeps the `width` best states, at most `local` per cell of `me`,
//! one per state hash. The answer is the first action of the best state of the deepest
//! level reached.

use std::collections::HashSet;
use std::hash::{BuildHasherDefault, Hasher};

use crate::beam_config::BeamConfig;
use crate::beam_eval::{Eval, DEAD};
use crate::game::{State, ACTIONS, N, P};
use crate::search::Budget;

/// Deepest level searched.
pub const MAX_LEVEL: usize = 40;
/// Children evaluated between two clock reads (a power of two).
const CLOCK_EVERY: u64 = 64;

pub struct Plan {
    /// Action for `me` now (0 = stay when nothing is legal or `me` is dead).
    pub first: usize,
    /// Actions of `me` along the best line, `first` included.
    pub line: Vec<usize>,
    pub score: f32,
    /// Levels expanded (the last one may be partial) and children evaluated.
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

/// State hashes are already mixed: hash sets use them as they are.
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

/// Hash of what tells two beam states apart: players, scores and bombs (bomb order
/// ignored). Boxes and floor items follow from those along the lines of one search.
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

/// Best line for `me` from `root`. `allowed` masks the root actions (bit per action slot;
/// ignored when it leaves none legal); `opponents[q]` is the action line of player q.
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
                // Out of budget: a partial level still answers (its parents are the best
                // of the level above); at least one child is always evaluated.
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
        // Best kept state, or the best dying one when every line dies here.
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

/// The next level from `children` sorted best first (`order`): one per hash, `local` per
/// cell of `me`, living only, at most `width`. The survivability check (paper: SC) costs
/// ~3 us, ten times the rest of a node, so it runs only on candidates in that order:
/// states we cannot escape from lose `unsafe_cost` and fill the level only after the
/// safe ones.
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

#[cfg(test)]
#[path = "beam_tests.rs"]
mod tests;
