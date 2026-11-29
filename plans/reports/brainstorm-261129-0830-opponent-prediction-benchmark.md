# Brainstorm: opponent prediction benchmark

Date: 2026-11-29. Status: agreed direction A, metric = probability of the real move.

## Problem
- Legend rank history: v1 347, v2 346, v3 340, v4 345, v5 308. Only one real jump: `contest` (v5), an idea about where *real* opponents get first.
- Self-play arena noise floor: identical bots score +0.043 (GA, 6 batches) / +0.005 (5 fresh seeds); most accepted/rejected ideas sat within it (multi-spot, quad, bomb_cost, box_lead, crowd seal veto...).
- Arena opponents = our own bot, so it cannot judge anything about modelling *other* bots. Legend submissions take hours and rank drifts.
- Need: a cheap, objective, unbiased metric for the opponent model.

## Options considered
| Option | Pros | Cons | Verdict |
|---|---|---|---|
| A. Opponent prediction benchmark on Legend logs | objective, real opponents, no submit, reusable for every opponent-model idea | prediction quality is a proxy for win rate, not the same | **chosen** |
| B. Worthless-bomb breakdown (57% in 4p vs 26%) | concrete, data-first | targets one symptom; fixes tried so far (bomb_cost, multi-spot) failed | later |
| C. Gauntlet arena vs v1..v5 binaries + seat-bias calibration | better decisions for all future tests | 2-3 h infra, no direct bot gain; still not real opponents | later, maybe |
| D. More think time (65 -> 75+ ms) | simple | Legend timeouts at 75-85 ms already seen | measure in arena only if cheap |

## Agreed design
- Input: Legend battle logs (`logs/battles/<submission>/`), opponents' real moves per turn (replay rebuild, `action_of`).
- For each sampled turn: run our search from the logged state (iterations ~ real budget, e.g. 8 000 in 4p; fixed seeds), read each opponent tree's root visit shares.
- Primary metric: mean log-probability of the real move under the opponent's root visit distribution (floor for 0 visits, e.g. 1e-3). Secondary: top-1 accuracy (most visited = real move).
- Report per player count (2p/3p/4p), per game phase (turn buckets), and moves vs bomb split as extra columns.
- Sample: every Nth turn of the latest submissions; parallel threads; deterministic.
- Tool shape: new `replay` mode or small bin reusing replay's log rebuild (`game_log.rs`) + `Search::root_stats(p)`; `--cfg` overrides so variants are compared on the same turns.

## First uses (opponent-model knobs to score offline)
- `rollout_boxes` with `box_who=1` (greedy box-seeking opponents): lost -0.50 in 4p self-play, which says nothing about real opponents.
- Opponent tree exploration (`ucb`), rollout `bomb_odds`, `rollout_escape` for opponents.
- Per-seat config (our tree vs opponent trees) would need a code change: only if a knob shows a clear gain.

## Risks
- Better prediction != more wins: Smitsimax uses opponent trees as a model, but our reward/eval still dominates. Every winner still needs arena (no regression) + Legend.
- Overfitting to the opponent mix in the logs (Legend ~rank 300 bots); use several submissions' logs, hold some games out.
- Log rebuild must stay desync-free (validated: 0 desyncs).
- Search cost: ~65 ms x turns; keep the sample small (minutes, not hours).

## Success criteria
- Baseline numbers for v5 (log-prob, top-1) per player count, reproducible run to run.
- A variant that raises log-prob clearly beyond run-to-run noise (measure it with 2 seeds).
- Then: arena check (no regression) and one Legend submission.

## Next steps
1. Implement the benchmark (plan if wanted).
2. Baseline v5.
3. Score 3-4 opponent-model variants; pick one for arena + Legend.

## Unresolved questions
- Iterations for the benchmark: fixed count (reproducible) vs the logged per-turn count (closer to real play)?
- How many games/turns for a stable number: decide from the baseline's run-to-run spread.
