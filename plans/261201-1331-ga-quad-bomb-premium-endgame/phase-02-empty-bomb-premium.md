# Phase 2: source of the empty-bomb premium

## Context
- plans/261130-2028-four-player-expansion/plan.md, "Result B": 80 v6/v7 positions, 5000 iterations: a bomb that hits
  no box is priced +0.025 (median) above the same move without it, better in 67-76%. The premium stays with
  death=0,win=0, potential=0, item=0 or bomb_odds=1000.
- plans/reports/analysis-261130-2001-three-player-losses.md: we place ~50% more bombs than opponents, 51% reach no
  fresh box (theirs 27%), we stand in a blast 43% of rounds (32%).
- Code: src/reward.rs (`Tally`: boxes, items, deaths, `leaf`, `rewards`), src/search.rs, src/rollout.rs, src/game.rs.

## Overview
Priority medium, status pending. Diagnostic first; a fix only if the cause is a defect.

## Key insights
- Ruled out already: kills, leaf potential, items, rollout bombing. Left: box credit (shared credit when several
  bombs destroy a box the same round, chains), leaf explosions (bombs go off with players standing still), the
  bomb as a wall for opponents in the simulation, `box_lead` / `box_slope` scaling, discount timing.
- `bomb_cost` (flat penalty) was even on the gauntlet: a symptom patch. This phase looks for the cause.

## Requirements
- A per-component breakdown of the mean reward at the root, per action: boxes (own / others), items, deaths, win,
  leaf explosions, leaf potential. Debug-only output of `replay`, no effect on the bot.

## Architecture
`Tally` keeps one score per player. Add, behind a `#[cfg(feature = "profile")]`-like debug feature or a replay-only
path, per-component sums for the searching player, averaged per root action. Bundle and bot unchanged.

## Related files
- Modify (worktree): src/reward.rs, src/search.rs (root stats), src/bin/replay/main.rs.
- Create: scratchpad script over the 80 positions (list from `worthless-bombs.py` / bombs4.jsonl).

## Steps
1. Rebuild the position list: our bombs with worth 0 and no box in the blast, v8 logs (41860970) plus older ones.
2. Breakdown in `replay` (worktree, feature flag); check totals equal the current mean reward.
3. Per position: components of `X+bomb` minus `X`; aggregate which component carries the premium.
4. Classify: (a) defect (credit without cause, leaf artefact), (b) real value (blocking, chain setup), (c) noise of
   visit counts.
5. Report in plans/reports/; options for the user: fix (a), leave (b), or a targeted term.
6. If a fix: off-equals-base check, arena 2p/3p/4p, gauntlet, Legend (plan rules).

## Todo
- [x] position list
- [x] reward breakdown in replay (feature `breakdown`, plus `--force` to price root actions with equal effort)
- [x] aggregate and classify: (c) search allocation, no reward defect
- [x] report + options: plans/reports/analysis-261202-0316-empty-bomb-premium.md
- [x] option (b) `spare` arena sweep: noise, hurts 2p when always on; dropped by the user (key stays, off)

## Success
The premium is attributed to named components in at least 80% of positions; a go/no-go for a fix.

## Risks
- The breakdown changes float summation order: compare against the base with a tolerance, keep it out of the bot.
- Cause may be legitimate: then the outcome is knowledge only.

## Security
None.

## Next
A fix would change every profile: rerun the off-equals-base checks and re-validate GA candidates of phase 1.
