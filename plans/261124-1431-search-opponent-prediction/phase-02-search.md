# Phase 02 — Smitsimax search, opponent prediction, tooling

Status: done · Priority: high

## Design
- Action = dir (stay/R/L/D/U) × bomb flag → 10 slots; selection only over legal slots in the current simulated state.
- Per player node pool: `visits[10]`, `value[10]`, `child[10]`. One expansion per player per iteration.
- Iteration: clone root, depth 14 turns; in tree → UCB1, beyond tree → random legal rollout.
- Reward (me): Σ γ^t (my gain − opp gain), then resolve remaining bombs (stay actions), plus small potential = greedy "boxes/(dist+2)" score difference at leaf. Opponent backs up −reward.
- Time: 85 ms (900 ms first turn), checked every 32 iterations.
- Output: most visited root action of my tree; opponent's most visited = prediction, printed as message.

## Files
- `src/search.rs`, `src/heuristic.rs` (greedy potential, from old bot), `src/main.rs` (loop, timing, output).
- `scripts/bundle-rust.py` → `submission/hypersonic-bot.rs`.
- `scripts/codingame-cli.py`: `test` (N games, opponent, summary), `submit`, `progress`, `opponents`. Token read from file, never printed.

## Todo
- [x] search + heuristic, clippy clean, tests pass
- [x] bundle + CLI
- [x] test vs boss (3/3 wins), submitted 41801675
- [ ] vs old greedy: not possible (own old submission is not a selectable opponent; old greedy also ignored items)

## Success
Beats old greedy in most test games; no timeouts; prediction hit rate logged.
