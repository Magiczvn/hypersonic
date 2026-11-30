# What the Hypersonic top 3 did (CodinGame blog) and what it means for us

Source: https://www.codingame.com/blog/breadth-first-depth-algorithms-hypersonic/ (read 2026-11-30).
Our bot: Smitsimax (one UCB tree per player, random rollouts), depth 13-15, ~3 500 iterations per
turn on Legend, rank ~330-345 of ~815.

## Their designs
| | 1st | 2nd (Romka) | 3rd (Kimiyuki) |
|---|---|---|---|
| Search | DFS over our 10 actions (bomb or not x 5 moves) + state cache + dynamic depth (6-15), then beam: keep the N best states per depth (100/300/500), 30-50+ turns deep in 100 ms | BFS over world states, limited by time, then beam: a few hundred most promising nodes per level | beam search, 10 actions per state, 7-8 turns deep |
| Opponents | ignored in the plan; penalty if an enemy has 2 moves that leave us dead or stuck; small bonus for a sure kill (removed in the final version) | ignored in the plan; "forbidden initial moves": brute force depth 2 for us and every opponent, a move is forbidden if an opponent then has 2 moves that trap us; no attack code | ignored |
| Score | crates destroyed so far + crates our bombs will destroy in the next 8 turns if we stand still; items collected, worth less once bombs and range are enough; dead: big minus; can escape the fire within 8 moves: big plus | linear in exploded boxes and items; boxes holding items worth more; box value minus k x turns until it explodes (explode sooner) | future broken boxes estimated; rough survivability check per state; diversity: only a few states per player position |

Common lesson they state: the win came from a deep single-player plan (beam search), not from
the scoring details; opponents only enter as a short adversarial safety check.

## Compared with us
- Horizon: they plan 30-50 turns of their own moves; we plan 13-15 with random moves beyond the
  tree, for every player. Our mid-game loss is the box race (plans/reports/
  brainstorm-261130-1050-mid-game-analysis.md: half our bombs hit no fresh box, 0.6-0.7 boxes per
  bomb vs 1.1 for opponents): a deep box-clearing plan is exactly what they optimise.
- Safety: our seal_veto assumes the others stand still; theirs is adversarial (an opponent's 2
  moves). Many of our deaths are "the opponents' moves closed the way out" (`replay doom`).
- Time value of boxes: they reward exploding sooner; our crowd gamma is 0.994 (almost none).
- Item caps: same idea as our bomb_cap/range_cap and item_curve.

## Options, by cost
| # | Change | Targets | Cost / risk |
|---|---|---|---|
| A | Adversarial root veto (Romka): forbid root moves after which some opponent has a 2-move sequence (with bombs) that leaves us no way out; fall back when all are forbidden | deaths (3p), the "closed by opponents" ones | medium; extends escape.rs; ~10 x 10^2 x opponents checks per turn, cheap |
| B | Lower crowd gamma (0.994 -> ~0.97-0.98) so earlier boxes count more | box race speed | config only; gauntlet test |
| C | Solo beam planner (our 10 actions, opponents' bombs only as obstacles, N best per depth, 20-30 turns): its first move as a prior / bonus for the tree, or its plan value as the leaf potential | box race (wasted bombs) | high: new module, bundle size (~85k of 100k), needs gauntlet + Legend |
| D | Leaf potential from a short solo plan (a few greedy bomb spots in sequence, capacity-aware) instead of one best spot | box race, cheaper than C | medium |

Judge with the CodinGame gauntlet (scripts/cg-gauntlet.py), not self-play: self-play misjudged
depth 15 and bomb penalties.

## Unresolved
- Whether the beam's single-player plan still wins against today's Legend (2016 contest field);
  the current top may be Smitsimax/MCTS hybrids.
