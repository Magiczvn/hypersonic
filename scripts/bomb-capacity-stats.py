"""Bomb capacity stats over Legend battle logs, via `replay <log> timeline`.

usage: python scripts/bomb-capacity-stats.py <log dir> [<log dir> ...]   (run from the repo root)
"""
import collections
import pathlib
import re
import subprocess
import sys

ROW = re.compile(r"(\*?)(\d): +(\d+) boxes r(\d+) cap(\d+) placed +(\d+)")
BOMBS = re.compile(r"bombs (\d): placed (\d+) .* max on map (\d+) \| all bombs out (\d+)%")


def parse(path):
    text = path.read_text(encoding="utf-8", errors="replace")
    m = re.search(r"ranking \(agent indexes, winner first\): ([\d ]+)", text)
    if not m or "stderr: MAP" not in text:
        return None
    ranking = [int(x) for x in m.group(1).split()]
    out = subprocess.run([str(pathlib.Path("target/release/replay.exe").resolve()), str(path), "timeline"], capture_output=True, text=True)
    if out.returncode:
        return None
    rows = {}
    for line in out.stdout.splitlines():
        if "|" in line and ROW.search(line):
            t = int(line.split("|")[0])
            rows[t] = {int(g[1]): dict(me=g[0] == "*", boxes=int(g[2]), range=int(g[3]), cap=int(g[4])) for g in ROW.findall(line)}
    bombs = {int(g[0]): dict(max=int(g[2]), allout=int(g[3])) for g in BOMBS.findall(out.stdout)}
    return ranking, rows, bombs


games = []
for d in sys.argv[1:]:
    for p in sorted(pathlib.Path(d).glob("*.log")):
        g = parse(p)
        if g:
            games.append(g)
print(f"{len(games)} games")

me_max, me_allout, me_cap_end = collections.Counter(), [], collections.Counter()
# cap at round 30 -> [players, wins, sum of normalised rank] over every player (Legend bots)
by_cap = collections.defaultdict(lambda: [0, 0, 0.0])
cap_diff = collections.defaultdict(lambda: [0, 0])  # (my cap30 - best opp cap30) -> [games, wins], 2p only
by_range = {t: collections.defaultdict(lambda: [0, 0, 0.0]) for t in (30, 50)}  # same as by_cap, for range
range_diff = collections.defaultdict(lambda: [0, 0])
me_range_end = collections.Counter()
for ranking, rows, bombs in games:
    n = len(ranking)
    last = rows[max(rows)]
    me = next(p for p, v in last.items() if v["me"])
    me_max[bombs[me]["max"]] += 1
    me_allout.append(bombs[me]["allout"])
    me_cap_end[last[me]["cap"]] += 1
    me_range_end[last[me]["range"]] += 1
    for t in (30, 50):
        for p, v in rows.get(t, {}).items():
            e = by_range[t][min(v["range"], 8)]
            e[0] += 1
            e[1] += ranking[0] == p
            e[2] += ranking.index(p) / (n - 1)
    if 30 not in rows:
        continue
    for p, v in rows[30].items():
        e = by_cap[min(v["cap"], 5)]
        e[0] += 1
        e[1] += ranking[0] == p
        e[2] += ranking.index(p) / (n - 1)
    if n == 2:
        opp = 1 - me
        k = max(-2, min(2, rows[30][me]["cap"] - rows[30][opp]["cap"]))
        cap_diff[k][0] += 1
        cap_diff[k][1] += ranking[0] == me
        k = max(-2, min(2, rows[30][me]["range"] - rows[30][opp]["range"]))
        range_diff[k][0] += 1
        range_diff[k][1] += ranking[0] == me

print("our most bombs on the map at once:", dict(sorted(me_max.items())))
print(f"our rounds with every bomb out: mean {sum(me_allout) / len(me_allout):.0f}%")
print("our final capacity:", dict(sorted(me_cap_end.items())))
print("all players, capacity at round 30 -> players / win% / mean normalised rank (0 best):")
for c in sorted(by_cap):
    n, w, r = by_cap[c]
    print(f"  cap {c}{'+' if c == 5 else ' '}: {n:>4} / {100 * w / n:>3.0f}% / {r / n:.2f}")
print("2p, our cap minus opponent cap at round 30 -> games / our win%:")
for k in sorted(cap_diff):
    n, w = cap_diff[k]
    print(f"  {k:+d}: {n:>3} / {100 * w / n:.0f}%")
print("our final range:", dict(sorted(me_range_end.items())))
for t in (30, 50):
    print(f"all players, range at round {t} -> players / win% / mean normalised rank (0 best):")
    for c in sorted(by_range[t]):
        n, w, r = by_range[t][c]
        print(f"  r{c}{'+' if c == 8 else ' '}: {n:>4} / {100 * w / n:>3.0f}% / {r / n:.2f}")
print("2p, our range minus opponent range at round 30 -> games / our win%:")
for k in sorted(range_diff):
    n, w = range_diff[k]
    print(f"  {k:+d}: {n:>3} / {100 * w / n:.0f}%")
