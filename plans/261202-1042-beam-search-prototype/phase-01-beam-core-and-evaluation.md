# Phase 1: beam core + paper evaluation

## Context
- Paper: global width 500, local width 12 per player position, Zobrist dedup per level; eval below.
- Engine: `State::step`, `legal_mask` (src/game.rs). Bench: `replay <log> <turn> --speed`.

## Overview
Priority high, status pending. Single-agent beam for player `me`; opponents follow fixed action sequences
(empty = stand still), given by phase 2.

## Key insights
- Engine is ~10x the paper's; the cost is the eval, so keep it incremental (no 8-round bomb flush per node).
- Future boxes: credit at bomb placement the boxes in its blast not yet hit by another bomb, worth 0.95^timer;
  chain reactions ignored (paper does the same order of approximation).
- Score is accumulated per node (destroyed boxes, items) + a positional part computed on the node.

## Requirements
- `beam::plan(root, me, opp_plans, cfg, deadline) -> Plan { first: usize, line: Vec<usize>, levels: usize }`.
- Expand every legal action of `me`; opponents play `opp_plans[p][depth]` or stay.
- Dedup per level by 64-bit hash of (my pos, bombs_left, range, box bits, bombs pos+timer+owner, items on floor
  bits); keep the best score per hash.
- Selection per level: sort by score, at most `beam_local` (12) per my position, at most `beam_width` (500) total.
- Dead nodes are dropped (score -1000 kept only if every child dies, so `first` is always legal).
- Stop at the deadline or `MAX_LEVEL` (40); answer the best node's first action, ties to the deepest level.

## Evaluation (per node, our player)
- +1 per box we destroyed (simulated `scored` gain of `me`).
- +0.95^t per box in the blast of each of our bombs still ticking (t = timer), counted once per box.
- 0.9 min(5, range) + 0.4 range; 3.4 min(2, extra) + 1.7 min(4, extra) + 0.7 extra (extra = max bombs - 1).
- +0.05 x Manhattan distance to each living opponent.
- boxes left > 20: -0.04 x distance to the centre; else -0.1 x mean distance to the remaining boxes.
- dead: -1000. Survivability (paper SC): node where `escape::can_escape(node, me)` is false: -500.
- All weights as `SearchConfig` keys (`beam_*`) with the paper's values as defaults, for a later GA.

## Architecture
- `src/beam.rs` (~150 lines): node, level loop, dedup, selection.
- `src/beam_eval.rs` (~100 lines): eval + incremental future-box credit.
- Nodes in two reused `Vec`s; `State` cloned per child (measured ~30 ns).

## Related files
- Create: src/beam.rs, src/beam_eval.rs, src/beam_tests.rs.
- Modify: src/search_config.rs (beam keys), src/bin/replay/speed.rs (beam levels reached, optional).

## Steps
1. Branch `feat/beam-search` from feat/endgame-press.
2. Eval + tests (item curve values, future boxes counted once, centre vs boxes switch at 20).
3. Beam loop + hash + local width; tests: picks the only escape from a bomb, takes a 1-step item, bombs a box row,
   never returns an illegal action, deterministic for a fixed input.
4. `replay <log> <turn> --beam`: print first action, line, levels, nodes for manual checks on Legend positions.

## Todo
- [x] branch
- [x] beam_eval + tests (src/beam_eval.rs, keys in src/beam_config.rs)
- [x] beam loop + tests (src/beam.rs, src/beam_tests.rs)
- [x] replay: `--speed` prints the beam line at 50 ms and `--ms` (instead of a separate `--beam`)

## Results (2026-12-02, local, opponents standing still)
- Survivability check (`escape::can_escape`, ~3 us) was 90% of the time when run on every child: now run lazily
  in selection order only. Eval without it: 125-220 ns per state.
- 9 bench positions (logs/battles/41869569, turns 5/40/90): 50 ms reaches 25-40 levels (23-61 k nodes); 40 levels
  in 200 ms everywhere. Success criterion (>= 15) met.
- Root position term uses the root's boxes (`Eval::place` table), not each state's.
- Lines dither (`stay stay right left ...`): the eval has no time preference, so equal final states tie and the
  first action is arbitrary among them. Candidate fix if it shows in the arena: a small per-level discount.

## Success
`cargo test` green; on the 9 bench positions, levels reached at 50 ms >= 15 locally.

## Risks
- Paper eval weights were tuned for their engine and opponents: may misjudge item value vs ours. Mitigation: keys
  exposed, compare in arena before tuning.
- Hash collisions: 64-bit, negligible.

## Security
None.

## Next
Phase 2 feeds `opp_plans` and the root filter.
