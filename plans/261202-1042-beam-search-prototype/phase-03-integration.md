# Phase 3: integration

## Context
- `Search::run(root, budget)` is the single entry for the bot (src/main.rs, 65 ms), arena (match_runner.rs) and
  replay. `Profiles::for_root` picks duel/trio/quad.
- scripts/bundle-rust.py builds the single-file submission.

## Overview
Priority high, status pending.

## Requirements
- Config key `beam` (bool, default false). `Search::run`: when the root profile has `beam`, run
  `beam_opponents::predict` + `beam::plan` with the budget's deadline and return a `SearchResult` with our action
  and each opponent's predicted first action (keeps the `P:` predictions and `sync` working). Iteration budgets
  (arena `--iters`) map to a node budget so arena runs stay deterministic.
- Off = base: with beam=false, replay output identical to before on 3 positions.
- Profile defaults stay off on this branch until phase 4; arena turns it on with `crowd.beam=true`.
- Bundle includes the new modules; bundled bot compiles.

## Related files
- Modify: src/search.rs (dispatch only, few lines), src/search_config.rs, src/main.rs (no change expected),
  src/bin/{arena,replay,gauntlet,play} module lists, scripts/bundle-rust.py, scripts/ga-tune.py (OPPONENTS stay).

## Steps
1. Key + dispatch + node budget for `Budget::Iterations`.
2. Module lists in every bin; bundle; `cargo build --release` all bins; clippy.
3. Off = base replay check; on: one arena game per player count runs without panic or timeout.

## Todo
- [x] key + dispatch (`beam=true`, `crowd.beam=true`; src/beam_turn.rs; `Search::run` resets the trees on beam turns)
- [x] bins + bundle (bundled bot compiles, 65 k of 100 k characters)
- [x] off = base, smoke games

## Results (2026-12-02)
- Off = base: replay of 3 positions (`--iters 20000`) byte-identical to feat/endgame-press.
- `Budget::Iterations(n)`: our beam gets 3n nodes, each predicted opponent 3n x opp_ms / 65.
- Smoke arena (4 games each, `--ms 65`, beam=true vs default; noise-level samples): 2p 4/4 wins, 3p avg rank
  1.83 vs 2.17, 4p 2.25 vs 2.62; no panic. Worst-case overrun before the beam starts: prediction + mask ~26 ms.

## Success
All bins build, tests green, bundled bot compiles, off = base.

## Risks
- Tree reuse state in `Search` across turns when switching planner mid-game (4p -> 2p): beam is stateless; reset
  the tree when the planner changes.

## Security
None.

## Next
Phase 4.
