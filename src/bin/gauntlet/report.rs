//! Gauntlet summary: the candidate's rank, wins and deaths overall and per opponent bot.

use crate::{name, Args, GameRecord};
use std::collections::BTreeMap;
use std::time::Duration;

pub fn print(args: &Args, results: &[GameRecord], took: Duration) {
    // Per opponent bot: games together, our avg rank and theirs, our wins, our deaths.
    let mut rows: BTreeMap<String, [f64; 5]> = BTreeMap::new();
    let (mut rank, mut wins, mut died, mut late, mut lost) = (0.0, 0, 0, 0, 0);
    let mut others_late: BTreeMap<String, u32> = BTreeMap::new();
    for (me, names, seats) in results {
        let mine = seats[*me];
        rank += mine.rank as f64;
        wins += (mine.rank == 0) as u32;
        died += mine.died as u32;
        late += mine.late;
        lost += mine.lost as u32;
        for (p, n) in names.iter().enumerate().filter(|&(p, _)| p != *me) {
            let r = rows.entry(n.clone()).or_default();
            r[0] += 1.0;
            r[1] += mine.rank as f64;
            r[2] += seats[p].rank as f64;
            r[3] += (mine.rank == 0) as u32 as f64;
            r[4] += mine.died as u32 as f64;
            *others_late.entry(n.clone()).or_default() += seats[p].late;
        }
    }
    let n = results.len().max(1) as f64;
    println!("{} games, {} players, candidate {}, {:.0}s", results.len(), args.players, name(&args.candidate), took.as_secs_f64());
    println!("candidate: avg rank {:.3} (0 = first) | wins {:.0}% | deaths {:.0}% | late replies {late} | lost {lost}", rank / n, 100.0 * wins as f64 / n, 100.0 * died as f64 / n);
    for (opp, r) in rows {
        println!(
            "  vs {opp:<12} games {:>4}  our rank {:.3}  their rank {:.3}  our wins {:>3.0}%  our deaths {:>3.0}%  their late {}",
            r[0],
            r[1] / r[0],
            r[2] / r[0],
            100.0 * r[3] / r[0],
            100.0 * r[4] / r[0],
            others_late[&opp]
        );
    }
}
