# Phase 1: GA quad, then duel

## Context
- scripts/ga-tune.py (OPPONENTS v8..v2 as configs, START per profile), logs/ga-trio/ga.log (the run that gave v8).
- versions/v7/experiments/trio-ga/info.txt: candidate #3 (+0.097 over 30 batches) -> Legend 3p win 27% -> 50%.

## Overview
Priority high, status pending. Same recipe as the trio GA, for the two profiles not tuned that way.

## Key insights
- quad still has the config one GA tuned on 3p + 4p together; the trio GA moved far from it (depth 18, death 1.1,
  win 2.8, box_slope 0.02), so quad's optimum is probably elsewhere too.
- duel: death 3.291 from an old GA; the later logs/ga-duel best ranked ~460 on Legend (one opponent, self-play).
  Diverse opponents (v8..v2) are the difference this time.
- The most-evaluated candidate (30 batches) held on Legend; the top score on 6 batches was not tried.
- `--profile crowd` would set trio too and overwrite v8's trio: never use it here.

## Requirements
- GA start = current profile (START in ga-tune.py); fitness vs v8,v7,v6,v5,v4,v3,v2; contest in SPACE.
- Candidates validated on fresh seeds before any gauntlet.

## Related files
- Modify: versions/v8/experiments/quad-ga/, duel-ga/ (snapshot + info.txt). No src change until the user adopts.
- Read: scripts/ga-tune.py, logs/ga-quad/, logs/ga-duel-v8/.

## Steps
1. Check nothing else uses the CPU; main's src clean (`git status --short src`).
2. `python scripts/ga-tune.py --profile quad --vs v8,v7,v6,v5,v4,v3,v2 --games 24 --threads 12` (background; resumes
   by rerunning). Output logs/ga-quad/.
3. Top 3 from "top candidates": `--validate "<spec>" --seeds 5`; prefer the candidate with the most batches.
4. Present the top 3 (gain, batches, what moved) to the user; snapshot the pick from a worktree to
   versions/v8/experiments/quad-ga (`rustc --edition 2021 -O` check).
5. Gauntlet `--pairs 90 --only 4` vs versions/v8/bot.rs; then Legend when the queue is free.
6. Same for duel: `--profile duel ... --out logs/ga-duel-v8`, gauntlet `--only 2`, Legend.
7. Adopted profile: into src/search_profiles.rs with a comment, START and OPPONENTS in ga-tune.py, versions/vN.

## Todo
- [ ] GA quad run
- [ ] validate top 3, user picks
- [ ] quad-ga snapshot, gauntlet 4p, Legend
- [ ] GA duel run, validate, user picks
- [ ] duel-ga snapshot, gauntlet 2p, Legend

## Success
Validation gain > 0 on fresh seeds; gauntlet B - A < 0; Legend 4p (duel: 2p) avg rank better than v8 at 100%, deaths
not above v8's (4p 14%, 2p 30%).

## Risks
- Overfit to our own family: mitigated by 7 opponents and the Legend check.
- The duel profile also plays every no-box endgame: a 2p-tuned config can hurt 3p/4p endings. Check 3p/4p stats on
  Legend, not only 2p.
- 12 threads for hours: no arena or replay batch beside it except light replay calls.

## Security
None (local runs; the CodinGame token is never printed or committed).

## Next
Result feeds phase 3's baseline.
