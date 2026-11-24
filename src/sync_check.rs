//! Debug aid (stderr only): checks the simulator against the real game and
//! measures how often the opponent prediction was right.
//!
//! Each turn we remember (state, my action, predicted opponent action). Next
//! turn we infer the opponent's real action from the new input, replay the
//! round in the simulator and compare with what the referee sent.

use crate::game::{neighbor, Bomb, State, BOMB_TIMER};

pub struct SyncCheck {
    my_id: usize,
    prev: Option<(State, usize, usize)>,
    pub predictions: u32,
    pub hits: u32,
    pub desyncs: u32,
}

/// Opponent action that explains the move from `before` to `after`.
fn infer_action(before: &State, after: &State, p: usize) -> usize {
    let (from, to) = (before.players[p].pos, after.players[p].pos);
    let dir = (0..5).find(|&d| neighbor(from, d) == Some(to)).unwrap_or(0);
    let placed = !before.bomb_at(from)
        && after.bombs.iter().any(|b| b.pos == from && b.owner as usize == p && b.timer == BOMB_TIMER);
    dir + if placed { 5 } else { 0 }
}

fn sorted_bombs(s: &State) -> Vec<Bomb> {
    let mut v = s.bombs.clone();
    v.sort_by_key(|b| (b.pos, b.owner));
    v
}

impl SyncCheck {
    pub fn new(my_id: usize) -> SyncCheck {
        SyncCheck { my_id, prev: None, predictions: 0, hits: 0, desyncs: 0 }
    }

    pub fn observe(&mut self, now: &State) {
        let Some((before, mine, predicted)) = self.prev.take() else { return };
        let opp = 1 - self.my_id;
        let real = infer_action(&before, now, opp);
        self.predictions += 1;
        self.hits += (real == predicted) as u32;

        let mut acts = [0; 2];
        acts[self.my_id] = mine;
        acts[opp] = real;
        let mut sim = before;
        sim.step(acts);
        let mut diffs = Vec::new();
        if sim.boxes != now.boxes {
            diffs.push("boxes".to_string());
        }
        if sim.items != now.items {
            let cells: Vec<usize> = (0..sim.items.len()).filter(|&c| sim.items[c] != now.items[c]).collect();
            diffs.push(format!("items at {cells:?}"));
        }
        if sim.players != now.players {
            diffs.push(format!("players sim={:?} real={:?}", sim.players, now.players));
        }
        if sorted_bombs(&sim) != sorted_bombs(now) {
            diffs.push(format!("bombs sim={:?} real={:?}", sorted_bombs(&sim), sorted_bombs(now)));
        }
        if !diffs.is_empty() {
            self.desyncs += 1;
            eprintln!("DESYNC {}", diffs.join(" | "));
        }
    }

    pub fn record(&mut self, state: State, mine: usize, predicted_opp: usize) {
        self.prev = Some((state, mine, predicted_opp));
    }
}
