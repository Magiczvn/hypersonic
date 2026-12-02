---
status: pending
branch: feat/beam-search (from feat/endgame-press)
---
# Beam search prototype (3p/4p)

Goal: a beam planner after arXiv 2203.09608 (rank 1 of ~2300 in 2021) for the trio/quad profiles; duels keep
Smitsimax. Off = base. Decided 2026-12-02: opponent prediction = per-rival beam (paper), scope = 3p/4p,
evaluation = the paper's linear eval, branch from feat/endgame-press.

Context: plans/reports/research-261202-0912-current-top-hypersonic-bots.md (paper summary),
plans/reports/research-261202-0903-top-player-beam-search.md (2016 podium),
plans/reports/benchmark-261202-1039-simulator-speed-for-beam.md (engine 12-17 M actions / 500 ms locally).

## Phases
| # | phase | status |
|---|---|---|
| 1 | [Beam core + paper evaluation](phase-01-beam-core-and-evaluation.md) | pending |
| 2 | [Opponent prediction + root pruning](phase-02-opponent-prediction-and-root-pruning.md) | pending |
| 3 | [Integration: config, profiles, bundle](phase-03-integration.md) | pending |
| 4 | [Validation: arena, gauntlet, Legend](phase-04-validation.md) | pending |

## Dependencies
1 -> 2 -> 3 -> 4. Phase 4 needs no GA or arena run on the same src; Legend submit only on the user's OK, and only
after 41874006 reached 100%.

## Success
Arena vs v10 (same branch, beam=false) on 3p and 4p: avg rank ahead on fresh seeds without more deaths; then Legend
3p/4p win share and avg rank vs v10's (3p wins 50%, 4p 52%).

## Out of scope
Duel beam, GA tuning of eval weights (after a first Legend read), bitboard engine work (engine is not the bottleneck).
