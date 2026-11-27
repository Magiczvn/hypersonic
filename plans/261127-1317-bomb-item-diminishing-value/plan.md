# Plan: separate value per item kind, less once capacity is reached

Status: **phase 5 in progress**. Both caps in the duel profile only: +0.062 over 5 fresh 2p seeds, 4p unchanged (`logs/validate-duel-item-caps.txt`); enabled (aac2091) and submitted as 41830880.
Run it before or after the first-turn plan (`plans/261127-1025-first-turn-opening-plan/`), not both at once: they share the arena's 8 threads. Arena script: `logs/run-item-caps.sh` -> `logs/arena-item-caps.txt`.

## Evidence (330 Legend battles of 41826394, 41828962, 41829371)
Data from `python scripts/bomb-capacity-stats.py logs/battles/<sub> ...`, which uses `replay <log> timeline`.

Most of our bombs on the map at once, per game:

| Max bombs | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
|---|---|---|---|---|---|---|---|---|
| Games | 2 | 16 | 43 | 96 | 111 | 46 | 13 | 3 |

- Final capacity is mostly 5–8 and reaches 10–17. Every bomb is out in only 42% of the rounds.
- All Legend players, by capacity at round 30:

  | Capacity | Win rate | Mean normalised rank |
  |---|---|---|
  | 1 | 29% | 0.55 |
  | 2 | 34% | 0.48 |
  | 3 | 35% | 0.49 |
  | 4 | 44% | 0.41 |

- 2-player games, our capacity minus the opponent's at round 30:

  | Difference | Our win rate |
  |---|---|
  | -1 | 33% |
  | 0 | 62% |
  | +1 | 63% |

- Conclusion: capacity matters up to about 3–4 and adds little after that. This is correlation, not proof.
- Today every item is worth `item_value`, flat. Lowering `item` everywhere gave mixed results (docs/bot-strategy.md, IT rows), probably because it also cut the value of the early, useful items.

## Current behaviour
- `act()` (src/game.rs:240-245) counts every picked item the same. Bomb items (`ITEM_BOMB`) and range items (`ITEM_RANGE`) both add 1 to `picked`.
- The reward adds `item_value × picked`: 1.344 in the crowd profile and 1.5 in the duel profile.
- The value is the same whatever the player's current bomb count or range.
- Items also pay off indirectly: the simulation then has more bombs or a longer blast. Depth 15 sees only part of that gain, so `item_value` makes up for the rest.

## Idea
Give each kind of item its own value and its own cap, because the two stop being useful at different points:
- **Bomb items** help up to about 4 bombs (Legend data above).
- **Range items:** the map is 13×11 with walls on odd/odd cells, so a range of about 5–6 already covers most of a row or a column. A longer blast also makes it easier to trap yourself.

Config keys:
- `bomb_item`: value of a bomb item while capacity (`bombs_left` + own bombs on the map) is below `bomb_cap`.
- `bomb_cap`: from this capacity on, a bomb item is worth `bomb_item * bomb_extra`.
- `range_item`, `range_cap`, `range_extra`: the same for range items.
- Default values reproduce today's behaviour (both values = `item_value`, caps off), so the GA and arena can compare.

## Phases
| # | Step | Status |
|---|---|---|
| 1 | Measure range in the same battles. Add the max range reached and the range at round 30 vs win rate to `scripts/bomb-capacity-stats.py`. Pick a starting `range_cap` | done: final range mostly 7-10; range 3 at round 50 wins 16%, 4-8+ wins 31-38% (flat) → start with `range_cap=5` |
| 2 | `game.rs` `act()`: return the items picked split by kind (bomb / range) | done: returns the item kind per player |
| 3 | `search_config.rs`: add the keys `bomb_item`, `bomb_cap` (0 = off), `bomb_extra`, `range_item`, `range_cap`, `range_extra`, set per profile. `search.rs` uses them in the reward | done: `item` sets both values; caps off by default (play unchanged); `search::item_worth` + test |
| 4 | Arena, 120 games, `--ms 20`, 2p and 4p, 2 seeds, each against the default: (a) `bomb_cap=4` with `bomb_extra` 0.25 / 0.5; (b) `range_cap` from step 1; (c) both; (d) `bomb_item` ≠ `range_item` with no caps | done (`logs/arena-item-caps.txt`, avg-rank gain of B, seeds 7 / 11): bomb cap only 2p −0.02/−0.10, 4p −0.03/−0.07 (extra 0.5: worse); range cap only 2p +0.14/−0.01, 4p −0.06/−0.11; **both caps 2p +0.19/+0.30 (64–41, 74–38 wins)**, 4p −0.09/+0.08; range_item 0.7 no cap ±0.04 → only both caps in duels look real |
| 5 | If it is not worse in the arena: submit, then compare win rate and death rate per player count over ~110 battles (the rank alone drifts ±100) | in progress: 41830880, compare with 41830036 |
| 6 | Record the results in docs/bot-strategy.md and commit | todo |

## Files
- `src/game.rs` (`act` return value), `src/search.rs` (reward), `src/search_config.rs` (keys and the `duel`/`crowd` profiles).
- `src/rollout.rs` only if the rollout policy values items. Check this first.

## Risks
- The game's tests rely on the shape of `act()`'s return value, so update `game_tests.rs` with it.
- Extra items are also denied to opponents, so taking them can still be worth something.
- The rank drifts ±100 between submissions, so judge by per-player-count stats, not the rank.
