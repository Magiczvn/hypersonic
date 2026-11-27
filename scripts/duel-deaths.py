"""Classifies our deaths in 2-player battles, via `replay <log> timeline` (death lines).

usage: python scripts/duel-deaths.py logs/battles/<submission> [...]   (run from the repo root)
Needs target/release/replay.exe (cargo build --release --bin replay).
"""
import collections
import json
import pathlib
import re
import subprocess
import sys

REPLAY = str(pathlib.Path("target/release/replay.exe").resolve())
DEATH = re.compile(r"death (\d) round (\d+) at \((\d+), (\d+)\) by bombs of \[([\d, ]*)\] boxes (\d+) vs \[(.*)\]")

rows = []
for d in map(pathlib.Path, sys.argv[1:]):
    position = {b["game_id"]: b["my_position"] for b in json.load(open(d / "battles.json"))}
    for path in sorted(d.glob("*.log")):
        text = path.read_text(encoding="utf-8", errors="replace")
        agents = re.findall(r"^  (\d) (\S+)( \(me)?", text, re.M)
        if len(agents) != 2 or "stderr: MAP" not in text:
            continue
        me = next(int(i) for i, _, m in agents if m)
        out = subprocess.run([REPLAY, str(path), "timeline"], capture_output=True, text=True).stdout
        for g in DEATH.findall(out):
            if int(g[0]) != me:
                continue
            owners = {int(o) for o in g[4].replace(" ", "").split(",") if o}
            opp = g[6]
            together = "dies" in opp
            opp_boxes = int(re.search(r"\d:(\d+)", opp).group(1))
            killer = "own" if owners == {me} else "opponent" if me not in owners else "both"
            rows.append(dict(game=int(path.stem), round=int(g[1]), killer=killer, together=together,
                             mine=int(g[5]), theirs=opp_boxes, won=position.get(int(path.stem)) == 0))
print(f"{len(rows)} deaths of ours in 2-player games")
kinds = collections.Counter((r["killer"], "together" if r["together"] else "alone") for r in rows)
for (killer, how), n in kinds.most_common():
    won = sum(r["won"] for r in rows if (r["killer"], "together" if r["together"] else "alone") == (killer, how))
    print(f"  killed by {killer:8s} bombs, {how:8s}: {n:>2} (won {won})")
alone = [r for r in rows if not r["together"]]
print("alone, boxes when we died (ours - theirs):", sorted(r["mine"] - r["theirs"] for r in alone))
print("death rounds:", sorted(r["round"] for r in rows))
for r in rows:
    print(f"  {r['game']} round {r['round']:>3} {r['killer']:8s} {'together' if r['together'] else 'alone   '} boxes {r['mine']}-{r['theirs']} {'WON' if r['won'] else 'lost'}")
