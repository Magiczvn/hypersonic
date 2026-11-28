# v3 (41837076) 3-player games vs v2 (41833701)

Data: logs/battles/<sub>/ (110 ranking games each), logs/three-player-v3-v2.txt (per game list),
logs/legend-leaderboard.json (Legend ranks at 2026-11-28 08:2x).

## Results

| | games | win | lost alive | died |
|---|---|---|---|---|
| v3 3p | 26 | 4 (15%) | 15 | 7 |
| v2 3p | 24 | 12 (50%) | 10 | 2 |

## 1. Opponents were stronger for v3 in 3p

Current Legend rank of the opponents met (same leaderboard for both):

| | v3 median / mean | v2 median / mean |
|---|---|---|
| 2p | 346 / 362 | 352 / 396 |
| 3p | **342 / 346** | **403 / 451** |
| 4p | 347 / 361 | 359 / 400 |

v2's 3p games came mostly against players ranked ~400-800; several of its wins were opponents
dying on their own. Part of the gap is the opponent draw, not the bot.

## 2. Losses alive: close box races

15 of 22 v3 losses were alive at the end with fewer boxes, mostly by 1-3 boxes
(e.g. 16 vs 17, 23 vs 24, 13 vs 14). Not a single failure mode.

## 3. Deaths: all 7 by our own bombs, 5 self-sealed

`replay <log> doom` on the 7 games:
- 5 self-sealed (no way out even if the opponents stand still): 929836650 t30, 929841405 t58,
  929854019 t46, 929859243 t42, 929918296 t63. 4 of them also killed one opponent, which hands
  the 3p game to the third player.
- 2 closed by the opponents' moves: 929828052 t60, 929855631 t55.

Replays of those turns (20000 iterations, 4 seeds):
- v2 rollout (`rollout_escape=false`) plays the same fatal move in almost every run: the deaths
  are not caused by rollout escape.
- `seal_veto=true` picks a move with a way out on all 5 self-sealed turns (2 seeds each).
  The crowd profile has never had seal veto (only duel was tested, in v1/v2 experiments).

## Conclusion

The 3p drop is mostly opponent strength plus a small sample (26 games), not a v3 regression.
The fixable part is self-sealing in the crowd profile: `crowd.seal_veto=true` avoids all 5.

## Unresolved questions
- Does `crowd.seal_veto` cost box gain elsewhere? Needs an arena with 3 and 4 players.
- Does the arena support `--players 3`? (not yet tried)
