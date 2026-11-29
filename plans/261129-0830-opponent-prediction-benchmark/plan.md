---
title: Opponent prediction benchmark
status: pending
created: 2026-11-29
brainstorm: ../reports/brainstorm-261129-0830-opponent-prediction-benchmark.md
---

# Opponent prediction benchmark

Goal: an offline, objective score of how well our search predicts real Legend opponents, so
opponent-model ideas can be compared without self-play bias or a Legend submission each.

Metric: mean log-probability of the opponent's real move under its root visit distribution
(floor 1e-3), plus top-1 accuracy and a uniform-guess reference, per player count / turn bucket /
move vs bomb.

## Phases

| # | Phase | Status | Effort |
|---|---|---|---|
| 1 | [`replay <dir> predict` mode](phase-01-predict-mode.md) | done | 1-1.5 h |
| 2 | [Baseline v5 + noise](phase-02-baseline-v5.md) | done | 20 min |
| 3 | [Score opponent-model variants](phase-03-score-variants.md) | done: no knob helps | 30-60 min |
| 4 | [Arena + Legend for the best variant](phase-04-arena-legend.md) | no candidate from phase 3 | hours (Legend) |

## Key dependencies
- `src/bin/replay/`: `game_log::parse`, `rebuild` logic, `action_of`, `Search::root_stats(p)`.
- Battle logs in `logs/battles/<submission>/*.log` (v5 = 41841564, v4 = 41839337).
- No change to the bot (`src/` modules other than `bin/replay`) until phase 4.

## Out of scope
- Per-seat configs (our tree vs opponent trees): only if phase 3 finds a clear signal.
- Viewer integration of the scores.
