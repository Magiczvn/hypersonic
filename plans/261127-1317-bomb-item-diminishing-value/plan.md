# Plan: bomb items worth less once capacity reaches ~4

Status: **waiting**. Start after the crowd GA (`logs/ga-crowd/`) ends, and run it before or after
the first-turn plan (`plans/261127-1025-first-turn-opening-plan/`). Do not run both at the same time: they share the arena's 8 threads.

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

## Idea
A bomb item picked while capacity (`bombs_left` + own bombs on the map) is ≥ `bomb_cap` is worth `item_value * bomb_extra`.
Range items get the same treatment with `range_cap` / `range_extra`. Range rarely limits play past 5–6; check with the `rN` column of the timeline first.

## Phases
| # | Step | Status |
|---|---|---|
| 1 | Check range: max `rN` reached vs a useful blast (map 13×11) in the same battles; decide if range needs a cap too | todo |
| 2 | `game.rs` `act()`: return picked items split by kind (bomb / range), or the capacity at pickup | todo |
| 3 | `search_config.rs`: keys `bomb_cap` (0 = off), `bomb_extra`, maybe `range_cap`, `range_extra`; `search.rs` reward uses them | todo |
| 4 | Arena 120 games, `--ms 20`, 2p and 4p, 2 seeds: `bomb_cap=4` with `bomb_extra` 0.25 / 0.5, against default | todo |
| 5 | If it is not worse in the arena: submit, then compare win rate and death rate per player count over ~110 battles (the rank alone drifts ±100) | todo |
| 6 | Record the results in docs/bot-strategy.md and commit | todo |

## Files
- `src/game.rs` (`act` return value), `src/search.rs` (reward), `src/search_config.rs` (keys and the `duel`/`crowd` profiles).
- `src/rollout.rs` only if the rollout policy values items. Check this first.

## Risks
- The game's tests rely on the shape of `act()`'s return value, so update `game_tests.rs` with it.
- Extra items are also denied to opponents, so taking them can still be worth something.
- The rank drifts ±100 between submissions, so judge by per-player-count stats, not the rank.
