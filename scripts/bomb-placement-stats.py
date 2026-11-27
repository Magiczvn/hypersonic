"""Bomb placement habits per player over game logs, via `replay <log> timeline`.

usage: python scripts/bomb-placement-stats.py <log dir or file> ...   (run from the repo root)
Groups players by name (ours is marked `me`). Needs logs with our first-turn MAP dump.
"""
import collections
import pathlib
import re
import subprocess
import sys

REPLAY = str(pathlib.Path("target/release/replay.exe").resolve())  # cargo build --release --bin replay
BOMBS = re.compile(r"bombs (\d): placed (\d+) \| fresh boxes per bomb ([\d.]+) \| bombs with no fresh box (\d+)% \| max on map (\d+) "
                   r"\| all bombs out (\d+)% of rounds \| next to a bomb (\d+)% \(own (\d+)%\) \| in a blast (\d+)%")

paths = [p for a in sys.argv[1:] if pathlib.Path(a).exists() for p in (sorted(pathlib.Path(a).glob("*.log")) if pathlib.Path(a).is_dir() else [pathlib.Path(a)])]
# name -> [games, bombs, fresh boxes, no-fresh, next to, next to own, in blast, max on map]
acc = collections.defaultdict(lambda: [0, 0, 0.0, 0.0, 0.0, 0.0, 0.0, 0])
for path in paths:
    text = path.read_text(encoding="utf-8", errors="replace")
    if "stderr: MAP" not in text:
        continue
    names = {int(i): n + (" (me)" if me else "") for i, n, me in re.findall(r"^  (\d) (\S+)( \(me)?", text, re.M)}
    out = subprocess.run([REPLAY, str(path), "timeline"], capture_output=True, text=True)
    for g in BOMBS.findall(out.stdout):
        p, n = int(g[0]), int(g[1])
        e = acc[names.get(p, str(p))]
        e[0] += 1
        e[1] += n
        e[2] += float(g[2]) * n
        for k, v in zip(range(3, 7), (g[3], g[6], g[7], g[8])):
            e[k] += int(v) / 100 * n
        e[7] = max(e[7], int(g[4]))
print(f"{len(paths)} logs")
print(f"{'player':28s} games bombs/game fresh/bomb no-fresh next-to(own) in-blast max-on-map")
for name, e in sorted(acc.items(), key=lambda kv: -kv[1][0]):
    g, b = e[0], max(e[1], 1)
    print(f"{name:28s} {g:>5} {e[1] / g:>10.1f} {e[2] / b:>10.2f} {100 * e[3] / b:>7.0f}% {100 * e[4] / b:>6.0f}% ({100 * e[5] / b:>3.0f}%) {100 * e[6] / b:>7.0f}% {e[7]:>5}")
