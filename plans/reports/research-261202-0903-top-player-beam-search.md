# How top Hypersonic players searched (2016 contest write-ups)

Sources: codingame.com/blog/breadth-first-depth-algorithms-hypersonic/ (Ixanezis 1st, Romka 2nd, Kimiyuki 3rd),
forum.codingame.com/t/hypersonic-feedback-strategy/2067 (30 posts; reCurse 6th). Contest rules = today's puzzle; the
current Legend top may use other methods (not published).

## Common shape
All three podium bots: single-agent search for OUR player only, 10 actions per step (5 moves x bomb/no bomb),
opponents ignored inside the search, plus a separate shallow safety pass against opponents at the root.

| | 1st Ixanezis | 2nd Romka | 3rd Kimiyuki |
|---|---|---|---|
| search | DFS -> beam (N = 100/300/500 per level) | BFS -> beam ("some hundreds") | beam |
| depth | 30-50+ in 100 ms | 30-40 | 7-8 |
| dedup | hash cache of visited states | - | max few states per player position (diversity) |
| state | 128-bit box mask (113 free cells), bombs, items as masks | bombs, 64-bit masks of exploded boxes/items, own pos/bombs/range | - |
| pruning | - | no bomb that hits no box | survivability check per state |
| opponents | score: "enemy can make 2 moves so I am dead or stuck" strongly negative | root: depth-2 brute force for me and every opponent, forbid first moves an opponent 2-move sequence traps | none (often killed) |

## Scoring (beam selection uses the same score)
- Ixanezis: boxes destroyed so far + boxes my bombs WILL destroy in the next 8 turns if I stand still; items
  (less once enough bombs/range); dead = strong minus; can escape fire within 8 moves = strong plus; enemy 2-move trap
  = strong minus. (A kill bonus was removed from his final version.)
- Romka: linear sum of exploded boxes (item boxes worth more) minus k x turns until the explosion (faster is better)
  + items valued by what is held already (cap 5 bombs, range 8; bombs preferred to range).
- Kimiyuki: boxes that will break in the future; suggests a step should be an EVENT (item taken, bomb placed) rather
  than a turn.
- reCurse (6th): not beam: GOAP + A* over medium-term actions (bomb this box set, take this item, wait), 20-25 rounds
  ahead; Voronoi (areas reached first, like our `contest`); "leash": enemy bombs in the next 3 turns that could make a
  move of ours fatal remove that move.

## Mapping to our code
- Already have: simulator (`State::step`), our leaf terms close to theirs (future boxes = leaf explosions + potential,
  items with caps, contest ~ Voronoi), root safety (`escape::sealed_mask`, seal_veto was weaker in arena/Legend).
- Missing for a beam: a per-node survivability check that is cheap (escape BFS from the node with bombs ticking),
  state hash for dedup / per-position diversity cap, beam loop with width N and time-bounded depth.
- Key difference: they ignore opponents in the search; Smitsimax models them. Their opponent safety is a root filter
  (2-3 ply). Our Legend data: 2p wins come from risk/trading (duel GA), so a beam likely fits 3p/4p box racing better
  than duels.

## Unresolved
- Whether the current Legend top (2026) still uses beam: no recent write-ups found.
- Width N vs our per-node cost (`Tally::leaf` is the expensive part; theirs used a cheaper score).

## Decision (2026-12-02)
reCurse's planner not tried: reCurse ranks about level with us on today's Legend board, so the method is no edge.

