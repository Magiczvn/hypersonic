# Simulator speed, sized for a beam search

Tool: `replay <log> <turn> --speed [--ms 500] [--width 500] [--cfg ...]` (src/bin/replay/speed.rs).
Unit of arXiv 2203.09608: 1 action = clone + one simulated round of a child; only we branch (legal actions),
opponents stand still; first 500 living children kept per level, levels up to 20, then restart. Local PC, 1 thread.
Games from logs/battles/41869569 (v10).

| game | turn | alive / boxes | engine only | + `Tally::leaf` per child | Smitsimax rounds (iter x depth) |
|---|---|---|---|---|---|
| 2p 932167195 | 5 | 2 / 66 | 15.8 M | 1.28 M | 4.26 M |
| | 40 | 2 / 52 | 15.1 M | 1.39 M | 3.05 M |
| | 90 | 2 / 15 | 12.4 M | 0.91 M | 2.01 M |
| 3p 932167192 | 5 | 3 / 56 | 15.4 M | 0.63 M | 2.63 M |
| | 40 | 3 / 38 | 16.0 M | 0.96 M | 2.37 M |
| | 90 | 3 / 1 | 16.1 M | 1.20 M | 1.04 M |
| 4p 932167190 | 5 | 4 / 68 | 17.0 M | 1.47 M | 2.47 M |
| | 40 | 4 / 36 | 13.7 M | 0.80 M | 1.76 M |
| | 90 | 3 / 0 | 13.3 M | 0.70 M | 0.91 M |

All per 500 ms. Paper engine: 1.3-1.45 M actions / 500 ms (C++ bitboards; whether eval is included is not stated).

## Reading
- Engine: 12-17 M / 500 ms, ~10x the paper. Not the bottleneck.
- `Tally::leaf` per child costs 10-25x the step: 0.6-1.5 M / 500 ms, the paper's range. Per 100 ms turn:
  120-290 k actions = width 500 x ~7 actions x 35-80 levels. Enough for depth 20+ even with our current leaf,
  before opponent prediction takes its share.
- A cheaper beam eval (no 8-round bomb flush per child; incremental future-box count) would buy width or depth,
  but is not required to start.
- Smitsimax rounds move all players and include rollouts: not the same unit; shown for scale.

## Caveats
- Local PC; CodinGame machines are slower (factor not measured in this unit).
- Beam here keeps children unscored (first 500); a real beam adds sorting, hashing and dedup per level.

## Unresolved
- CodinGame speed factor for this benchmark (needs a test game with the bench in the bot).
