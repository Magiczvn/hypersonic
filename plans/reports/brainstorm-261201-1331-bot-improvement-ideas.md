# Brainstorm: next improvements after v8

## Problem
v2..v8 and ~30 experiments: Legend rank 296-346 of 816. The same bot swings 40 ranks between submissions (v5: 308,
346). Gauntlet 30 pairs: sd 0.19 avg position. Most tested effects are smaller than the measurement.

What worked: a GA per profile against past versions (trio: 3p win 27% -> 50%, v8). What did not: hand-written leaf
or veto terms (box mass, bomb_cost, trap_veto, seal_veto, opp_noise, higher death), all noise or worse.
Open: free-corner on Legend (41865068, 31%, rank 338 so far).

## Options weighed
| # | Idea | Why | Cost | Risk |
|---|---|---|---|---|
| A | GA `--profile quad`, then `duel`, vs v8..v2 | quad still has the joint 3p+4p config; duel tuned long ago; recipe validated once on Legend | one night of CPU each, no code | overfit to our own family (old duel GA vs one opponent ranked ~460) |
| B | Bigger gauntlets (100+ pairs over days, 600 test games/day), no submission replaced before 100% | sd 0.19 -> ~0.10 | small script change, CG quota | slower verdicts |
| C | Source of the empty-bomb premium | search prices a bomb hitting no box +0.025 over the same move without it (cause unknown); we place 50% more bombs than opponents and stand in a blast 43% of rounds; a sim/reward bug would pay in 2p/3p/4p | hours: per-component reward at a few positions | may be correct play (blocking) |
| D | Endgame when behind on boxes | 2p 37% and 4p 46% lost alive by a few boxes; with no boxes left only a kill wins, when ahead only survival matters; reward is box difference only | log analysis first (rounds after the last box, kill chances), then code | more deaths; `trap-check` (v1) was rejected for being too cautious |
| E | Win rate by opponent rank | consistency vs strength: different work | ~1 h, logs + leaderboard | low |
| F | 3p diagonal seat | 1/3 of 3p games, v8 22% over 9 games; winners score in opponents' homes | analysis, then a term like free-corner | small sample |

Not proposed: opponent model rework (three rejected attempts, high cost).

## Decision (user, 2026-12-01)
A, C and D. Order: A runs on the CPU overnight (quad first); C and D are diagnostics beside it (replay only);
code for C/D only after their findings. B applies to every test from now on. E and F parked.

## Success
- A: GA candidate ahead of v8 on fresh seeds, then 4p (duel: 2p) avg rank better on Legend at 100%.
- C: the premium explained per reward component; if a bug, fixed with identical-or-better arena and fewer empty bombs
  on Legend logs.
- D: share of lost-alive games with rounds left after the last box and a kill line; go/no-go for an endgame mode.

## Risks
- Never edit main's src while a GA runs (it rebuilds from src): C/D code in a git worktree.
- GA `--profile crowd` would overwrite the v8 trio profile: use `quad`.

## Unresolved
- Whether the referee ends the game 20 rounds after the last box (docs section 6): decides how much room D has.
- free-corner Legend result pending; if adopted, the GA base for trio changes.
