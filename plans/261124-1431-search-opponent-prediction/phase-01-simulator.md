# Phase 01 — Game simulator

Status: done · Priority: high

## Requirements
Exact Wood 3 round order (statement "Expert Rules"):
1. All bomb timers −1; timer 0 → explode immediately (chain through hit bombs).
2. Ray = center + `range-1` cells per direction, stops on (and includes) box or bomb. *Range convention to verify.*
3. Each hit box: +1 to each distinct owner of an explosion hitting it.
4. Exploded bombs removed, returned to owner.
5. Players act simultaneously: optional bomb on current cell (if bombs left, no bomb there), then move to a neighbor (blocked by box — destroyed boxes still block this round — and by bombs).
6. Destroyed boxes removed; new bombs appear with timer 8.

## Files
- `src/game.rs`: `State`, `step(actions)`, legal actions, blast.
- `src/game_tests.rs`: unit tests (range, chain, block, shared scoring, bomb return, movement).
- `src/turn_input.rs`: parse stdin into `State`.
- `src/sync_check.rs`: next turn, predicted state (prev + my action + inferred opponent action) vs actual → `DESYNC` on stderr; also opponent-prediction hit rate.

## Todo
- [x] game.rs + tests pass (`cargo test`)
- [x] desync check in real test games: 0 desyncs

## Risks
- Range/timer convention wrong → desync log shows it; fix constants.
- Same-cell double bomb edge case: ignored (rare).
