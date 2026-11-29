# Phase 04: Arena and Legend for the best variant

## Overview
Priority medium, user decision gate. Only if phase 03 has a candidate.

## Steps
1. Arena vs v5 (2p/3p/4p, seeds 7/11/13, 120 games, 20 ms): accept "no regression" (within the
   +-0.04 floor), since arena cannot reward a better model of non-self opponents.
2. If the variant needs per-seat config (opponents only), implement it first in `search.rs`
   (`Search::set_me` already knows our seat) with tests; default off.
3. Snapshot (`scripts/snapshot-bot.py`), submit to Legend, follow to 100%, compare with v5 per
   player count (win, avg rank, deaths).
4. Record in the experiment `info.txt`; user decides v6 or revert.

## Success criteria
- Legend rank / per-count rates better than v5 (308, 2p 56% / 3p 45% / 4p 31% win).
