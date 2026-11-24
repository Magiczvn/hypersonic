# Plan: search bot with opponent prediction (Smitsimax)

Goal: replace the 1-step greedy bot with a search that plans ~14 turns ahead
and predicts the opponent's best reply. Must stay < 100 ms/turn (target 85 ms).

## Why Smitsimax (decoupled MCTS), not alpha-beta
- Moves are simultaneous: alpha-beta needs a "paranoid" order (opponent sees my move) → too pessimistic.
- Bombs need 8 turns to pay off; alpha-beta at branching 10×10 reaches ~3 turns in 100 ms.
- Smitsimax: one UCB tree per player, joint simulation → long horizon, opponent modeled as rational.

## Phases
| # | Phase | Status |
|---|---|---|
| 1 | [Simulator + tests](phase-01-simulator.md) | done (Wood 2 items, 0 desyncs) |
| 2 | [Search + prediction + tooling](phase-02-search.md) | done, submitted 41801675 |

## Key dependencies
- Simulator must match the referee exactly → validated in real games with a desync log (stderr).
- CodinGame takes one source file → `scripts/bundle-rust.py` inlines `mod x;` into `submission/hypersonic-bot.rs`.

## Success criteria
- 0 desyncs over several test games.
- New bot beats the old greedy submission and the boss in test games; > 0 search iterations logged every turn, no timeout.
