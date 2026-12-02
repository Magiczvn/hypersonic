# How current top Hypersonic bots work

Leaderboard (2026-12-02): 1 FredericBautista 35.36, 2 karliso 35.23, 3 DrFekalus 34.78, 4 DrakeYang 34.56,
5 MSmits 33.92; us (v10) 310 / 822, 26.22. No write-up found for any of them, MSmits included (Smitsimax is his
name for decoupled MCTS, documented for UTTT / X-mas Rush, not Hypersonic).

Best public source: Kowalczyk, Kowalski et al., "Developing a Successful Bomberman Agent", ICAART 2022,
arXiv 2203.09608 (html v1 read up to section 7.1). Their beam agent reached rank 1 of ~2300 on the Hypersonic arena
(Nov 2021). Paper also states the best leaderboard bots use modified beam search.

## Their agent
- Beam search, Zobrist dedup per level, global width 500, local width 12 per player position (diversity).
- Opponent prediction (OP): each turn, 5 ms per opponent running the same search with the others standing still;
  our search then plays the opponents' predicted sequences.
- First-move pruning (FMP): root actions that are not survivable are removed; an 8-turn BFS `is_survivable` (no new
  enemy bombs) and an exhaustive 2-round `can_kill` (can an enemy trap us). A root move that kills an enemy prunes
  the rest; suicide + kill is forced when the win is certain.
- Survivability check (SC): non-survivable beam states are scored down.
- Engine: C++, bitboards, ~1.3-1.45 M actions per 500 ms (16x their naive engine). 100 ms per turn.

## Evaluation (sum)
1 per box destroyed; 0.9 min(5, range) + 0.4 range; 3.4 min(2, extra bombs) + 1.7 min(4, extra bombs)
+ 0.7 extra bombs; boxes destroyed d turns ahead by bombs placed: 0.95^d each; +0.05 x distance to other players;
>20 boxes left: -0.04 x distance to centre, else -0.1 x mean distance to boxes; -1000 dead.

## Results
- 1v1, 500 games: beam beats MCTS 96.6%, MCTS beats beam 2.2%; beam vs RHEA 99% / 1%. 3p, 1000 games: beam over
  MCTS 84.2%.
- MCTS weaknesses they report: evaluation must suit random rollouts (big death penalty -> avoids bombs), MCTS
  "places bombs every turn" (same as our empty-bomb premium, plans/reports/analysis-261202-0316-empty-bomb-premium.md),
  enemy bombs trap it, tuning is hard since values drive UCT.
- Ablation vs vanilla beam (win / lose, 500 games): +OP 44.8 / 19.6, +LB 45.2 / 36.2, +FMP 45.0 / 29.2,
  all three 57.6 / 22.6, + SC 59.4 / 23.4. Opponent prediction is the cheapest big gain.

## Fit with our code
- Have: simulator (slower: no bitboard blasts everywhere), `escape::can_escape` (= is_survivable), `sealed_mask`
  (= part of FMP), Smitsimax trees that already predict opponents (could seed OP).
- Missing: beam loop with Zobrist hash + local width per position, cheap evaluation (ours: `Tally::leaf`, heavy),
  `can_kill` 2-round check, engine speed (their 1.3 M actions / 500 ms; ours not measured in the same unit).
- Their MCTS was plain MCTS with random rollouts; ours is tuned Smitsimax at rank ~310, so 96.6% is an upper
  bound on the gap, not a forecast.

## Unresolved
- Section 7.2 / conclusion not read verbatim (MCTS 183rd, RHEA 204th on the 2021 board per a summary).
- Search depth and step definition not stated.
- Our simulator throughput in actions / 500 ms, to size a beam (width 500 x depth).
