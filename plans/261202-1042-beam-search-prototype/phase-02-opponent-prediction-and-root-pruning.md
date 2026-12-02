# Phase 2: opponent prediction + root pruning

## Context
- Paper ablation (win/lose vs vanilla beam): +OP 44.8/19.6, +FMP 45.0/29.2, all + SC 59.4/23.4.
- Have: `escape::sealed_mask(root, p, allow_won_trades)` (root actions leaving no way out).

## Overview
Priority high, status pending.

## Requirements
- OP: each turn, for every living opponent q, `beam::plan(root, q, stay_plans, cfg, now + beam_opp_ms)`
  (default 5 ms, smaller width e.g. 100); its `line` becomes `opp_plans[q]` for our beam.
- FMP: our root actions in `sealed_mask(root, me, false)` are removed (unless all are).
- `can_kill` (paper, 2 rounds): our root action a is unsafe if some joint 2-round sequence of the opponents
  (each: legal actions incl. bombs) leaves us with no escape (`escape::can_escape` after the 2 rounds).
  Unsafe actions removed unless all are. Cost: 10^(2k) for k opponents near us; limit to opponents within
  Manhattan 4 (others stand still) and cap the enumeration; skip when the cap is exceeded.

## Architecture
- `src/beam_opponents.rs`: `predict(root, me, cfg, deadline) -> [Vec<usize>; P]`, `unsafe_mask(root, me) -> u16`.
- Our beam's root expansion takes an allowed-action mask.

## Related files
- Create: src/beam_opponents.rs (+ tests in src/beam_tests.rs).
- Modify: src/beam.rs (root mask, opp plans).

## Steps
1. OP via the phase-1 beam; test: a rival next to a box bombs it in its predicted line.
2. Root mask from sealed_mask + can_kill; tests: action walking into a 2-move trap is removed; all-unsafe keeps all.
3. Time split in 65 ms: OP k x 5 ms, can_kill bounded (measure), our beam the rest.

## Todo
- [x] opponent prediction (`beam_opponents::predict`, keys `beam_opp_ms` 5, `beam_opp_width` 100)
- [x] sealed_mask + can_kill root mask (`root_mask`, `killable_mask`, key `beam_kill_cap` 3000)
- [x] time split measured on bench positions

## Results (2026-12-02, local)
- can_kill enumerates, per nearby opponent (<= 2, within range + 2), only the 2-round lines that differ in where
  its bombs land (<= 12): players never block each other, so only bombs trap. We get every round-2 reply.
- Bug found and fixed in `escape::can_escape`: the world's player stayed on the start cell; an early blast there
  killed it and every probe inherited `alive = false`, so any position with two bomb timers where the first
  blast hits the start cell read as no escape. Live bot unaffected (only `seal_veto`, off everywhere, calls it);
  it may explain why seal_veto looked over-cautious. Regression test in escape.rs.
- 153 positions of logs/battles/41869569 (every 12th turn): prediction 5.1 / 10.5 / 15.8 ms for 1 / 2 / 3
  opponents; root mask mean 0.2-1.1 ms, p95 6.5 ms, max 10.4 ms (cap 3000 checks); it removed actions on 25.
- With the 65 ms turn, the beam itself gets ~40 ms in 4p: 28 levels at 50 ms on the 4p bench position.

## Success
Tests green; 4p turn stays under 55 ms of search at p99 locally.

## Risks
- can_kill blow-up in 4p crowds: capped, measured. Paper used it with the same 100 ms limit.
- Predicted lines are only as good as the rival's eval: ours differs from Legend bots'.

## Security
None.

## Next
Phase 3 wires it into the bot.
