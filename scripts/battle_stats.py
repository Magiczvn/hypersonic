"""Per player-count stats of our ranking battles, from logs/battles/<submission>/*.log.

Used by `codingame-cli.py stats` and `follow`. Columns: games, win %, average rank (0 = first,
ties shared), we die %, lost while dead %, opponents die %, median turn of our death.

Game-specific: `dead()` reads Hypersonic's final score encoding (players alive at the end score
1_000_000 + boxes). Another game needs its own rule there.
"""
import collections
import pathlib
import re
import statistics

AGENT = re.compile(r"^  (\d+) (\S+) \((me, )?agent_id (-?\d+)\)", re.M)
SCORES = re.compile(r"scores: (.*)")
FRAME = re.compile(r"frame (\d+)")


def dead(score: int) -> bool:
    """Hypersonic: a player eliminated before the end scores below 1_000_000."""
    return score < 1_000_000


def game_stats(text: str):
    """(players, rank, we died, lost while dead, opponents dead, opponents, our death turn) or None."""
    agents = AGENT.findall(text)
    found = SCORES.search(text)
    if not agents or not found:
        return None
    n = len(agents)
    me = next((int(a[0]) for a in agents if a[2]), None)
    if me is None:
        return None
    scores = {int(k): int(v) for k, v in re.findall(r"(\d+)=(-?\d+)", found.group(1))}
    if me not in scores:
        return None
    death, frame = None, 0
    for line in text.splitlines():
        m = FRAME.match(line)
        if m:
            frame = int(m.group(1))
        elif death is None and f"${me}: Disintegrated" in line:
            death = (frame + n - 1) // n
    rank = sum(v > scores[me] for v in scores.values())
    we_died = dead(scores[me])
    opp_dead = sum(dead(v) for k, v in scores.items() if k != me)
    return n, rank, we_died, we_died and rank > 0, opp_dead, n - 1, death if we_died else None


def stats(folder: pathlib.Path) -> list:
    """One line per player count."""
    acc = collections.defaultdict(collections.Counter)
    deaths = collections.defaultdict(list)
    for log in sorted(folder.glob("*.log")):
        row = game_stats(log.read_text(encoding="utf-8", errors="replace"))
        if row is None:
            continue
        n, rank, we_died, lost_dead, opp_dead, opps, death = row
        c = acc[n]
        c["games"] += 1
        c["won"] += rank == 0
        c["rank"] += rank
        c["dead"] += we_died
        c["lost_dead"] += lost_dead
        c["opp_dead"] += opp_dead
        c["opps"] += opps
        if death is not None:
            deaths[n].append(death)
    lines = []
    for n in sorted(acc):
        c, g = acc[n], acc[n]["games"]
        median = statistics.median(deaths[n]) if deaths[n] else "-"
        lines.append(f" {n}p games {g:3d} win {c['won'] / g:4.0%} avg rank {c['rank'] / g:.2f} we die {c['dead'] / g:4.0%}"
                     f" (lost while dead {c['lost_dead'] / g:3.0%}) opp die {c['opp_dead'] / c['opps']:4.0%}"
                     f" death turn median {median}")
    return lines
