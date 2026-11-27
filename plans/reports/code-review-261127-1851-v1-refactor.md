# Code review + refactor on the v1 base (2026-11-27)

Scope: all of `src/` (bot, arena, replay) and `scripts/`. Goal: cleaner structure with **no change in play**.

## Verification (all pass)
- `cargo test --release`: 28 tests (25 before; 3 new). `cargo clippy --release --all-targets`: no warning.
- Arena fingerprint, fixed iterations (deterministic): 2p/3p/4p × 4 configs (default; all experiment keys on; `nearest`+`far_rollout`+`play_on=false`; `radius`+`opp_trees=false`), 16 games each. Output before = after, byte for byte (`logs/fingerprint-before.txt`, `-after.txt`).
- Replay fingerprint: root visits and mean rewards at 30 000 iterations on 6 real positions × 4 configs + one timeline. Before = after (`logs/replay-fp-*.txt`).
- Same positions, default config, against the binary built from tag `v1`: identical (`logs/v1-stats.txt` = `logs/head-stats.txt`). So today's `src/` with defaults plays as v1.
- The bundled single file compiles with plain `rustc` and answers a sample turn.

## Fixed
| # | Finding | Fix |
|---|---|---|
| 1 | `search.rs` 363 lines; `iterate()` 130 lines mixed tree walking, scoring rules and leaf heuristics | `search_tree.rs` (`Tree`: select, descend, backup, root stats, reuse), `reward.rs` (`Tally`: boxes, items, death / mutual / win, leaf, rewards), `rng.rs`. `search.rs` is now 201 lines, `iterate()` 37 |
| 2 | `search_config.rs` 298 lines, two concerns | `SearchConfig` stays; `Profiles` (the sets the bot plays, `for_root`, spec parsing) → `search_profiles.rs` |
| 3 | `main.rs` built `Profiles::default()` twice (search vs opening/cfg): they could drift apart | one value, passed to `Search::new` |
| 4 | Duplicates: k-th set bit loop (search, rollout); Manhattan distance (search, opening, trap check); 650/900 ms opening share (main, arena) | `rng::nth_set_bit`, `game::manhattan`, `opening::plan_ms` |
| 5 | Doc of `legal_mask` sat on `bomb_has_fresh_box`; leaf comment said "deaths are ignored" although a player hit while bombs settle loses its potential bonus; bad indentation in `SearchConfig::set`; unindented format string in replay | corrected |
| 6 | `bin/replay/main.rs` 215 lines | `timeline.rs` with a `Stats` struct |
| 7 | The bundle carried every unit test: 80 199 of CodinGame's 100 000 characters | `bundle-rust.py` drops test modules (68 767) and fails if over the limit |
| 8 | `bomb-placement-stats.py` used `target-dev/`, `bomb-capacity-stats.py` `target/` | both `target/` |

New tests: trade rule of `Tally::rewards`, tree walk + backup, `nth_set_bit`, depth over `MAX_DEPTH` rejected.

## Left as is (by decision)
- `game.rs` is 297 lines: one cohesive simulator. Splitting it needs a nested module, which neither the bundler nor the `#[path]` includes of the tools support.
- `State::explode` handles at most 64 bombs (`debug_assert` only). Unreachable in practice (sum of capacities), so no runtime check in the hot path.
- Root ties go to the highest action index (a bomb variant); with 0 iterations the move would be `up+bomb`. Changing the tie-break changes play, so it is not part of this refactor.
- Rollout: the direction (`rnd >> 8`) and the bomb decision (`rnd % odds`) come from one random number, so they are slightly correlated. Also a play change.
- `sync_check`: the action of a player eliminated this turn is inferred from a default position and counted as a wrong prediction (statistics only).
- `State` owns two `Vec`s, so every iteration clones with two allocations. Fixed arrays would be faster; that is an optimisation to measure, not a refactor.

## Follow-up: rejected experiments removed
The user chose to remove them. Gone: `trap_check.rs`, `opening.rs`, `heuristic::chain_coverage`, tree reuse
between turns, `State::bomb_has_fresh_box`, 14 `SearchConfig` fields (`waste*`, `fresh_odds`, `reuse*`,
`opponent_trees`, `nearest`, `radius`, `far_rollout`, `trap_near`, `plan_*`, `chain_value`), `Search::run`'s
unused `me`. `MAX_DEPTH` back to 24 (the GA searches depth 10..22). 2 879 → 2 228 lines, bundle 68 767 → 46 732
characters. Default play still matches tag `v1` on the real positions and in the arena.
