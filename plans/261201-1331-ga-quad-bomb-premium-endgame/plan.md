---
status: pending
---
# After v8: GA per profile, empty-bomb premium, endgame when behind

Context: plans/reports/brainstorm-261201-1331-bot-improvement-ideas.md (user picked A, C, D). Base: v8 (41860970,
tag v8, rank 296/816) when written; v9 since 2026-12-01 (free-corner 41865068, rank 306/817): experiments now go
in versions/v9/experiments/ and are compared with versions/v9/bot.rs.

## Phases
| # | Phase | Status | CPU | File |
|---|---|---|---|---|
| 1 | GA `quad`, then `duel`, vs v8..v2 | completed: quad-ga not adopted (Legend 358); duel-ga adopted as v10 (41869569) | 12 threads, overnight each | [phase-01](phase-01-ga-quad-then-duel.md) |
| 2 | Source of the empty-bomb premium | pending | replay only | [phase-02](phase-02-empty-bomb-premium.md) |
| 3 | Endgame when behind on boxes | pending | replay only, then worktree | [phase-03](phase-03-endgame-when-behind.md) |

Phase 1 runs alone on the CPU; phases 2 and 3 are diagnostics beside it and are independent of each other.

## Rules for every phase
- Never edit main's src while a GA or arena run is in progress (they rebuild from src): code goes in a git
  worktree; snapshots are built there.
- Off by default and identical play when off (48 replay positions + arena 2p/3p/4p, scratchpad `same-as-main.py`).
- Screening order: arena (3 seeds) -> CodinGame gauntlet for the player count concerned -> Legend.
- No submission is replaced before it reaches 100%: one Legend test at a time, queue the rest.
- Gauntlet: 30 pairs first (sd ~0.19); when the result is within one sd and the idea still matters, extend the same
  run to 60-90 pairs (the script resumes) before deciding.
- The user decides adoptions and drops; each phase ends with options, not with a merge.
- Heavy local jobs: 6 threads, except the GA (12, as asked for the trio run).

## Dependencies
- If free-corner is adopted (v9), the trio profile changes; quad and duel GA results still apply (separate profiles).
- A duel GA candidate changes 2p and the no-box endgame of every game (`duel_no_boxes`): phase 3's baseline moves
  with it, so phase 3 code is measured against the base current at that time.

## Success
Legend at 100%, judged per player count (rank drifts +-25): 4p avg rank below v8's 0.97 or 2p below 0.35 from
phase 1; fewer empty bombs and no rank loss from phase 2; fewer lost-alive games from phase 3.
