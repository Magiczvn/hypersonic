"""Does the opening decide Legend games? Our early boxes and items vs the final position.

usage: python scripts/opening-stats.py [submission ...]   (default: every Legend submission saved)
Reads `replay <log> timeline` rows (every 10 turns) of logs/battles/<sub>/*.log and the final
position from battles.json. Per player count and checkpoint turn (10/20/30): avg final position
(0 = first) by our box-lead bucket (our boxes minus the best opponent's), and by our upgrade lead
(range + capacity minus the best opponent's).
"""
import collections
import concurrent.futures
import json
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
REPLAY = str(ROOT / "target/release/replay.exe")
LEGEND_FROM = 41824858  # first Legend submission
ROW = re.compile(r"^\s*(\d+) \|(.*)$", re.M)
CELL = re.compile(r"(\*?)(\d): *(\d+) boxes r(\d+) cap(\d+)")


def checkpoints(log):
    out = subprocess.run([REPLAY, str(log), "timeline"], capture_output=True, text=True).stdout
    rows = {}
    for turn, rest in ROW.findall(out):
        cells = [(star == "*", int(b), int(r) + int(c)) for star, _, b, r, c in CELL.findall(rest)]
        if cells:
            rows[int(turn)] = cells
    return rows


def bucket(x, edges):
    for e in edges:
        if x <= e:
            return f"<={e}"
    return f">{edges[-1]}"


def main():
    subs = sys.argv[1:] or sorted(d.name for d in (ROOT / "logs/battles").iterdir() if d.name.isdigit() and int(d.name) >= LEGEND_FROM)
    games = []
    for sub in subs:
        path = ROOT / "logs/battles" / sub / "battles.json"
        if path.exists():
            for g in json.loads(path.read_text(encoding="utf-8")):
                log = path.parent / f"{g['game_id']}.log"
                if g.get("done") and log.exists():
                    games.append((log, len(g["players"]), g["my_position"]))
    with concurrent.futures.ThreadPoolExecutor(12) as pool:
        rows = list(pool.map(lambda g: checkpoints(g[0]), games))
    by_box = collections.defaultdict(list)
    by_up = collections.defaultdict(list)
    for (log, n, pos), cp in zip(games, rows):
        for turn in (10, 20, 30):
            cells = cp.get(turn)
            if not cells or not any(me for me, _, _ in cells):
                continue
            mine = next(c for c in cells if c[0])
            others = [c for c in cells if not c[0]]
            box_lead = mine[1] - max(b for _, b, _ in others)
            up_lead = mine[2] - max(u for _, _, u in others)
            by_box[(n, turn, bucket(box_lead, [-3, -1, 0, 2]))].append(pos)
            by_up[(n, turn, bucket(up_lead, [-2, -1, 0, 1]))].append(pos)
    print(f"{len(games)} games from {len(subs)} submissions")
    for title, table in (("box lead", by_box), ("upgrade lead (range + capacity)", by_up)):
        print(f"\n== avg final position (0 = first) by {title} vs the best opponent")
        for n in (2, 3, 4):
            for turn in (10, 20, 30):
                keys = sorted((k for k in table if k[:2] == (n, turn)), key=lambda k: (k[2][0] != "<", int(k[2].lstrip("<=>"))))
                cells = "  ".join(f"{k[2]:>4}: {sum(table[k]) / len(table[k]):.2f} ({len(table[k])})" for k in keys)
                print(f"{n}p turn {turn:>2} | {cells}")


if __name__ == "__main__":
    main()
