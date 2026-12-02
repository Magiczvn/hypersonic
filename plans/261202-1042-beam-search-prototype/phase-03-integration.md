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
- [ ] key + dispatch
- [ ] bins + bundle
- [ ] off = base, smoke games

## Success
All bins build, tests green, bundled bot compiles, off = base.

## Risks
- Tree reuse state in `Search` across turns when switching planner mid-game (4p -> 2p): beam is stateless; reset
  the tree when the planner changes.

## Security
None.

## Next
Phase 4.
