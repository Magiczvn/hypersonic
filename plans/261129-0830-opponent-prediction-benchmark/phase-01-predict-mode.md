# Phase 01: `replay <dir|log> predict` mode

## Context
- Brainstorm: `../reports/brainstorm-261129-0830-opponent-prediction-benchmark.md`
- Reuse: `src/bin/replay/main.rs` (`rebuild`, `action_of`, `--cfg` parsing), `game_log.rs`, `search.rs` (`Search::run`, `root_stats`).

## Overview
Priority high. New replay mode that runs our search on sampled turns of many logs and scores
each opponent tree's root visit distribution against the real move.

## Key insights
- `Search::run` builds a tree for every alive player; `root_stats(p)` gives (visits, mean) per action slot.
- Rebuilding a state is O(turn): walk each game once and sample along the way, not `rebuild(t)` per sample.
- The real move is always legal for the simulator (`action_of`); opponents dead at the root are skipped.
- Uniform reference = -ln(number of legal actions): a model that does not beat it is useless.

## Requirements
- CLI: `replay <dir|log> predict [--every N=3] [--iters N=8000] [--seed S=1] [--threads T=8] [--cfg spec] [--games N]`.
- Deterministic: search seed = hash(game id, turn, --seed); same output for any thread count.
- Output (stdout, plain text): samples, then a table per player count (2p/3p/4p, by players alive at
  the root) with: n, mean log-p, top-1 %, uniform log-p, mean p; extra rows per turn bucket
  (0-19, 20-59, 60-99, 100+) and per real move kind (move / bomb / stay).
- Logs that fail to parse: skip with a warning to stderr, count them.

## Architecture
- `src/bin/replay/predict.rs` (new, <200 lines): sample collection, scoring, aggregation, printing.
- `main.rs`: dispatch `predict` (accept a directory: every `*.log` sorted by name); move `rebuild`'s
  per-round step into a helper reused by predict (walk once).
- Scoring fn (pure, unit-tested): `score(visits: &[(u32, f32); ACTIONS], real: usize) -> (logp, top1)`
  with p = visits[real] / total, floor 1e-3; top-1 = real is the most visited (ties: lowest slot, as `choose_root_action`... check and mirror).

## Related code files
- Create: `src/bin/replay/predict.rs`
- Modify: `src/bin/replay/main.rs` (mode dispatch, usage line, step helper)
- Docs: `docs/bot-strategy.md` replay tools section

## Implementation steps
1. Pure `score` fn + unit test (`#[cfg(test)]` in predict.rs; replay bin has `test = false` in Cargo.toml: run its tests with `cargo test --bin replay` after enabling, or keep the fn testable via the main crate? decide: enable `test = true` for replay if build time is fine).
2. Sample collection: for each log, walk rounds; at every `--every`-th turn with >= 2 alive, record (state clone, real actions, players, alive count, turn).
3. Parallel evaluation: `std::thread::scope`, workers pull sample indices from an atomic counter, results stored by index.
4. Aggregation + table printing.
5. Speed check: 1 submission folder (~110 games, every 3rd turn ~ 3-4k samples) under ~2 min at 8 threads with 8000 iterations.

## Todo
- [ ] score fn + test
- [ ] walk-once sampling
- [ ] parallel run, deterministic seeds
- [ ] report tables
- [ ] usage + docs
- [ ] cargo test / clippy clean

## Success criteria
- Same numbers twice with the same args; different `--threads` give the same numbers.
- 4p turn counted under the alive count at the root, not the starting player count.
- Runs a full submission folder in minutes.

## Risks
- Visit floor choice changes absolute numbers: keep 1e-3 fixed, compare variants only relatively.
- CPU contention with other jobs (GA/arena): iteration budget, not wall clock, so results stay comparable.

## Security
Local tool, reads logs only. Paths from CLI.

## Next
Phase 02.
