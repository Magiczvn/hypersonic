//! Report of `replay <dir|log> predict`: score rows per players alive, turn bucket and real move kind.

use std::collections::BTreeMap;

/// Uniform shares mixed into the visit shares for the calibrated score: the best one per row
/// removes the effect of sharpness, so a model is not rewarded just for being flatter.
const MIX: [f64; 8] = [0.02, 0.05, 0.1, 0.15, 0.2, 0.3, 0.5, 0.7];
const BUCKETS: [(usize, &str); 4] = [(20, "turns 0-19"), (60, "turns 20-59"), (100, "turns 60-99"), (usize::MAX, "turns 100+")];

/// One opponent prediction.
#[derive(Clone, Copy)]
pub struct Score {
    pub alive: usize,
    pub turn: usize,
    pub real: usize,
    pub logp: f64,
    pub hit: bool,
    pub uniform: f64,
    /// Visit share of the real move and the number of legal moves (for the calibrated score).
    pub share: f64,
    pub legal: f64,
}

/// ln((1 - mix) * share + mix / legal): the real move's probability after mixing in a uniform guess.
pub fn mixed_logp(share: f64, legal: f64, mix: f64) -> f64 {
    ((1.0 - mix) * share + mix / legal).ln()
}

#[derive(Default)]
struct Row {
    n: usize,
    logp: f64,
    hits: usize,
    uniform: f64,
    mixed: [f64; MIX.len()],
}

impl Row {
    fn add(&mut self, s: &Score) {
        self.n += 1;
        self.logp += s.logp;
        self.hits += s.hit as usize;
        self.uniform += s.uniform;
        for (sum, &mix) in self.mixed.iter_mut().zip(&MIX) {
            *sum += mixed_logp(s.share, s.legal, mix);
        }
    }

    fn print(&self, label: &str) {
        if self.n == 0 {
            return;
        }
        let n = self.n as f64;
        let (mix, best) = MIX.iter().zip(&self.mixed).max_by(|a, b| a.1.total_cmp(b.1)).map_or((0.0, 0.0), |(&m, &s)| (m, s));
        println!(
            "  {label:<16} {:>6}  log-p {:>7.3}  top-1 {:>5.1}%  uniform log-p {:>7.3}  gain {:>+6.3}  cal log-p {:>7.3} (mix {mix:.2})",
            self.n,
            self.logp / n,
            100.0 * self.hits as f64 / n,
            self.uniform / n,
            (self.logp - self.uniform) / n,
            best / n
        );
    }
}

fn kind(a: usize) -> &'static str {
    match a {
        0 => "real: stay",
        1..=4 => "real: move",
        _ => "real: bomb",
    }
}

pub fn report(scores: &[Score]) {
    let mut by_alive: BTreeMap<usize, Vec<&Score>> = BTreeMap::new();
    for s in scores {
        by_alive.entry(s.alive).or_default().push(s);
    }
    let mut all = Row::default();
    scores.iter().for_each(|s| all.add(s));
    all.print("all");
    for (alive, list) in by_alive {
        println!("{alive} players alive at the root");
        let mut rows: BTreeMap<&str, Row> = BTreeMap::new();
        let mut total = Row::default();
        for s in list {
            total.add(s);
            let bucket = BUCKETS.iter().find(|(end, _)| s.turn < *end).map_or("?", |b| b.1);
            rows.entry(bucket).or_default().add(s);
            rows.entry(kind(s.real)).or_default().add(s);
        }
        total.print("all");
        for (_, label) in BUCKETS {
            if let Some(r) = rows.get(label) {
                r.print(label);
            }
        }
        for label in ["real: move", "real: bomb", "real: stay"] {
            if let Some(r) = rows.get(label) {
                r.print(label);
            }
        }
    }
}

