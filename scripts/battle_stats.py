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
    if me is None or n < 2:  # a nickname the agent pattern cannot read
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


def stats_rows(folder: pathlib.Path) -> list:
    """One dict per player count: players, games, win, avg_rank, die, lost_dead, opp_die (rates
    0..1) and death_median (turn, None without deaths)."""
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
    rows = []
    for n in sorted(acc):
        c, g = acc[n], acc[n]["games"]
        rows.append({"players": n, "games": g, "win": c["won"] / g, "avg_rank": c["rank"] / g, "die": c["dead"] / g,
                     "lost_dead": c["lost_dead"] / g, "opp_die": c["opp_dead"] / c["opps"],
                     "death_median": statistics.median(deaths[n]) if deaths[n] else None})
    return rows


def stats(folder: pathlib.Path) -> list:
    """One printable line per player count."""
    return [f" {r['players']}p games {r['games']:3d} win {r['win']:4.0%} avg rank {r['avg_rank']:.2f} we die {r['die']:4.0%}"
            f" (lost while dead {r['lost_dead']:3.0%}) opp die {r['opp_die']:4.0%}"
            f" death turn median {r['death_median'] if r['death_median'] is not None else '-'}"
            for r in stats_rows(folder)]