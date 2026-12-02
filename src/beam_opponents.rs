//! What the beam planner needs about the opponents (arXiv 2203.09608 section 4):
//! - OP: each opponent's likely line, from a short beam of its own (the others standing still);
//! - FMP: root actions to avoid, our own seals (`escape::sealed_mask`) and the ones an
//!   opponent can punish within 2 rounds (`killable_mask`, the paper's can_kill).

use crate::beam::plan;
use crate::beam_config::BeamConfig;
use crate::escape::{can_escape, sealed_mask};
use crate::game::{xy, State, ACTIONS, P};
use crate::search::Budget;

/// Opponents considered by the trap check: the nearest ones within reach, at most this many.
const MAX_TRAPPERS: usize = 2;

/// Predicted action line per player (empty for `me`, the dead, or with `opp_ms` 0).
/// `budget_for` is called once per predicted opponent, when its search starts.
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

/// Root actions the beam may start with: legal, not sealing us in, and not punishable
/// by a nearby opponent within 2 rounds. Each filter is dropped when it leaves nothing.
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

/// Two-round sequences of `q` that differ in where its bombs land (players never block
/// each other, so only bombs can trap): no bomb, a bomb now, or a bomb next round after
/// one move (with or without a bomb now).
fn bomb_lines(root: &State, q: usize) -> Vec<[usize; 2]> {
    let legal = root.legal_mask(q);
    let mut lines = vec![[0, 0], [5, 0]];
    for dir in (0..5).filter(|&d| legal & (1 << d) != 0) {
        lines.push([dir, 5]);
        lines.push([dir + 5, 5]);
    }
    lines
}

/// Root actions among `candidates` after which some 2-round bomb play of the nearest
/// opponents (`MAX_TRAPPERS`, within their range + 2) leaves us no escape whatever we do
/// in round 2. At most `cap` escape checks; actions not reached count as safe.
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

/// Whether we can still escape after playing `a` then some round-2 action while the
/// opponents play `lines`. `None` once `cap` escape checks are spent.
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
