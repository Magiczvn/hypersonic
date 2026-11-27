//! Plays one full game between search configs with the rules simulator.

use crate::game::{State, P};
use crate::map_gen;
use crate::opening::{plan_ms, Opening};
use crate::search::{Budget, Search};
use crate::search_profiles::Profiles;

const MAX_TURNS: usize = 200;
/// The game stops this many turns after the last box is destroyed.
const TURNS_AFTER_LAST_BOX: usize = 20;

pub struct GameResult {
    /// 1 = best. Equal outcomes share a rank.
    pub rank: [usize; P],
    pub boxes: [i32; P],
    pub died: [bool; P],
    pub turns: usize,
}

fn budget(iters: u32, ms: u64) -> Budget {
    if ms > 0 {
        Budget::Until(std::time::Instant::now() + std::time::Duration::from_millis(ms))
    } else {
        Budget::Iterations(iters)
    }
}

/// `iters[p]`: search iterations per move for seat `p`; `ms > 0` replaces them with
/// a wall-clock budget per move (so a variant that searches faster gets more iterations).
/// `first_ms > 0`: wall-clock budget of the first move, shared with the opening plan
/// like the real bot (`opening::plan_ms`).
pub fn play(seed: u64, players: usize, configs: &[Profiles; P], iters: &[u32; P], ms: u64, first_ms: u64) -> GameResult {
    let mut s: State = map_gen::generate(seed, players);
    let mut searches: Vec<Search> =
        (0..players).map(|p| Search::new(seed ^ (p as u64 + 1).wrapping_mul(0xA24B_AED4_963E_E407), configs[p])).collect();
    let mut boxes = [0i32; P];
    // Turn of elimination; survivors keep usize::MAX (they outlived everyone dead).
    let mut death_turn = [usize::MAX; P];
    let mut no_box_since: Option<usize> = None;
    let mut openings: Vec<Opening> = (0..players).map(|_| Opening::none()).collect();
    let mut turn = 0;
    while turn < MAX_TURNS {
        // Every bot sees the state the referee would send, then all act at once.
        let mut acts = [0usize; P];
        for (p, search) in searches.iter_mut().enumerate() {
            if !s.players[p].alive {
                continue;
            }
            let cfg = configs[p].for_root(&s);
            let mut b = budget(iters[p], ms);
            if turn == 0 && first_ms > 0 {
                if cfg.plan_depth > 0 {
                    let until = budget(0, plan_ms(first_ms));
                    openings[p] = Opening::plan(&s, p, &cfg, until, seed ^ 0x5851_F42D_4C95_7F2D ^ p as u64);
                    b = budget(0, first_ms - plan_ms(first_ms));
                } else {
                    b = budget(0, first_ms);
                }
            }
            let chosen = search.run(&s, p, b).actions[p];
            acts[p] = openings[p].follow(turn, &s, p, chosen, &search.root_stats(p), &cfg).unwrap_or(chosen);
        }
        for search in &mut searches {
            search.advance(acts);
        }
        let was_alive: [bool; P] = std::array::from_fn(|p| s.players[p].alive);
        let gains = s.explode();
        for p in 0..P {
            boxes[p] += gains[p];
            if was_alive[p] && !s.players[p].alive {
                death_turn[p] = turn;
            }
        }
        turn += 1;
        if s.alive_count() <= 1 {
            break;
        }
        s.act(acts);
        if !s.boxes.iter().any(|&b| b) {
            let since = *no_box_since.get_or_insert(turn);
            if turn - since >= TURNS_AFTER_LAST_BOX {
                break;
            }
        }
    }
    let key = |p: usize| (death_turn[p], boxes[p]);
    let rank = std::array::from_fn(|p| 1 + (0..players).filter(|&q| key(q) > key(p)).count());
    let died = std::array::from_fn(|p| p < players && death_turn[p] != usize::MAX);
    GameResult { rank, boxes, died, turns: turn }
}
