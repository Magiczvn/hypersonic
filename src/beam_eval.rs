//! Evaluation of a beam state for one player, after arXiv 2203.09608 section 5. Computed
//! from the state alone (no per-path accumulation): boxes scored since the root, boxes
//! our ticking bombs will destroy, items held, position.

use crate::beam_config::BeamConfig;
use crate::bitboard::Bits;
use crate::escape::can_escape;
use crate::game::{xy, State, MAX_BOMBS, N, P};

/// Value of a dead player: below any living state.
pub const DEAD: f32 = -1000.0;
/// Range and bomb count every player starts with: items add to these.
const BASE_RANGE: i32 = 3;
const BASE_BOMBS: i32 = 1;
/// More boxes left than this: head for the centre, else for the boxes.
const CROWDED_BOXES: usize = 20;
const CENTRE: (i32, i32) = (6, 5);

fn manhattan(a: u8, b: u8) -> i32 {
    let ((ax, ay), (bx, by)) = (xy(a), xy(b));
    (ax - bx).abs() + (ay - by).abs()
}

/// Boxes still on the map that `me`'s ticking bombs will destroy, each worth `decay^timer`.
/// A box goes to the bomb with the lowest timer that reaches it; chain reactions and
/// boxes uncovered later are ignored.
pub fn future_boxes(cfg: &BeamConfig, s: &State, me: usize) -> f32 {
    let bombs = s.bombs();
    if !bombs.iter().any(|b| b.owner as usize == me) {
        return 0.0;
    }
    // Hot path (every beam node): sort indices on the stack, no allocation.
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

/// Items held, with the paper's diminishing returns.
pub fn items(cfg: &BeamConfig, s: &State, me: usize) -> f32 {
    let pl = s.players[me];
    let on_map = s.bombs().iter().filter(|b| b.owner as usize == me).count() as i32;
    let range = (pl.range as i32 - BASE_RANGE).max(0) as f32;
    let bombs = (pl.bombs_left as i32 + on_map - BASE_BOMBS).max(0) as f32;
    cfg.range_a * range.min(5.0) + cfg.range_b * range + cfg.bomb_a * bombs.min(2.0) + cfg.bomb_b * bombs.min(4.0) + cfg.bomb_c * bombs
}

/// What `evaluate` takes from the root once per search.
pub struct Eval {
    root_scored: [i32; P],
    /// Cost of standing on each cell: distance to the centre while more than
    /// `CROWDED_BOXES` boxes are left, else mean distance to the boxes. Taken from the
    /// root's boxes (the few a line destroys barely move it): a per-node scan of the
    /// grid cost more than the simulation itself.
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

    /// Distance to the opponents (a gain) and to the centre or the boxes (a cost).
    pub fn position(&self, cfg: &BeamConfig, s: &State, me: usize) -> f32 {
        let pos = s.players[me].pos;
        let spread: i32 = (0..P).filter(|&q| q != me && s.players[q].alive).map(|q| manhattan(pos, s.players[q].pos)).sum();
        cfg.spread * spread as f32 - self.place[pos as usize]
    }

    /// Value of `s` for `me`, before the survivability check (`trapped`).
    pub fn evaluate(&self, cfg: &BeamConfig, s: &State, me: usize) -> f32 {
        if !s.players[me].alive {
            return DEAD;
        }
        let gained = (s.scored[me] - self.root_scored[me]) as f32;
        gained + future_boxes(cfg, s, me) + items(cfg, s, me) + self.position(cfg, s, me)
    }

    /// Whether `me` cannot escape the bombs on the map in `s` (paper: SC); always false
    /// with `unsafe_cost` 0.
    pub fn trapped(&self, cfg: &BeamConfig, s: &State, me: usize) -> bool {
        cfg.unsafe_cost > 0.0 && in_danger(s, me) && !can_escape(s.clone(), me)
    }

    /// Smitsimax rewards from this evaluation (key `beam_leaf`): each player's own value of
    /// the last state of the iteration, as the beam scores its states. A dead player keeps its
    /// boxes since the root and loses `death` (the profile's death value: the beam's -1000
    /// would swamp the tree means). No survivability check: ~3 us per player and leaf.
    pub fn leaf_rewards(&self, cfg: &BeamConfig, s: &State, in_game: &[bool; P], death: f32) -> [f32; P] {
        std::array::from_fn(|p| match (in_game[p], s.players[p].alive) {
            (false, _) => 0.0,
            (true, false) => (s.scored[p] - self.root_scored[p]) as f32 - death,
            (true, true) => self.evaluate(cfg, s, p),
        })
    }
}

/// Whether `me` stands in the blast of a bomb on the map (chains ignored): only then can
/// the bombs already placed trap it.
fn in_danger(s: &State, me: usize) -> bool {
    let pos = s.players[me].pos;
    s.bombs().iter().any(|b| s.blast(b.pos, b.range).has(pos))
}
