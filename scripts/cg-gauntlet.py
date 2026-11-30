"""Paired gauntlet on CodinGame test games against fixed real Legend opponents.

usage:
  python scripts/cg-gauntlet.py pool [--from 250 --to 450 --size 16]   -> logs/cg-gauntlet/pool.json
  python scripts/cg-gauntlet.py run NAME --a FILE --b FILE [--pairs 60] [--only 3 4]   (resumes; logs/cg-gauntlet/NAME.jsonl)
  python scripts/cg-gauntlet.py report NAME

Pair i: 2, 3 or 4 players (i % 3), opponents drawn from the pool with seed i, game seed
`--seed-base + i`; A and B play the same game in the same seat. Our position (0 = first) comes
from the final scores (more is better; equal scores share a position). The report gives the mean
position per player count and the paired difference B - A with its standard error.
Uses scripts/codingame-cli.py for the API (token never printed); test games are limited (600/day).
"""
import argparse
import importlib.util
import json
import math
import pathlib
import random
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "logs" / "cg-gauntlet"
sys.path.insert(0, str(ROOT / "scripts"))
_spec = importlib.util.spec_from_file_location("cg", ROOT / "scripts" / "codingame-cli.py")
cg = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(cg)


def make_pool(args):
    opponents = cg.call("GET", f"/puzzles/{cg.PUZZLE}/opponents")["opponents"]
    band = [o for o in opponents if o["league"] == "Legend" and args.lo <= o["rank"] <= args.hi and not o.get("me")]
    step = max(1, len(band) // args.size)
    pool = band[::step][: args.size]
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / "pool.json").write_text(json.dumps(pool, indent=1), encoding="utf-8")
    print(f"{len(pool)} opponents, ranks {pool[0]['rank']}..{pool[-1]['rank']} -> {OUT / 'pool.json'}")


def position(log: str, seat: int = 0):
    m = re.search(r"scores: (.*)", log)
    if not m:
        return None
    scores = {int(k): int(v) for k, v in re.findall(r"(\d+)=(-?\d+)", m.group(1))}
    return sum(1 for k, v in scores.items() if k != seat and v > scores[seat])


def play(file: str, opponents: list, seed: int):
    body = {**cg.code_body(argparse.Namespace(file=file)), "opponents": opponents, "game_options": f"seed={seed}"}
    res = cg.call("POST", f"/puzzles/{cg.PUZZLE}/test-games?wait=30", body)
    if res.get("status") not in ("done", "failed"):
        res = cg.wait_game(res["test_game_id"])
    log = res.get("log", "")
    (OUT / "logs").mkdir(parents=True, exist_ok=True)
    (OUT / "logs" / f"{res.get('test_game_id')}.log").write_text(log, encoding="utf-8")
    left = res.get("limits", {}).get("test_games", {}).get("remaining")
    return res.get("test_game_id"), res.get("status"), position(log), left


def run(args):
    pool = json.loads((OUT / "pool.json").read_text(encoding="utf-8"))
    path = OUT / f"{args.name}.jsonl"
    done = {json.loads(l)["i"] for l in path.read_text(encoding="utf-8").splitlines()} if path.exists() else set()
    for i in range(args.pairs):
        if i in done:
            continue
        players = 2 + i % 3
        if args.only and players not in args.only:
            continue
        rng = random.Random(i)
        opponents = [o["agent_id"] for o in rng.sample(pool, players - 1)]
        seed = args.seed_base + i
        rec = {"i": i, "players": players, "seed": seed, "opponents": opponents}
        for side, file in (("a", args.a), ("b", args.b)):
            gid, status, pos, left = play(file, opponents, seed)
            rec[side] = {"game": gid, "status": status, "pos": pos}
        with path.open("a", encoding="utf-8") as fh:
            fh.write(json.dumps(rec) + "\n")
        print(f"pair {i} {players}p seed {seed}: A {rec['a']['pos']} B {rec['b']['pos']} | test games left {left}", flush=True)


def report(args):
    rows = [json.loads(l) for l in (OUT / f"{args.name}.jsonl").read_text(encoding="utf-8").splitlines()]
    rows = [r for r in rows if r["a"]["pos"] is not None and r["b"]["pos"] is not None]
    for n in (2, 3, 4, None):
        sel = [r for r in rows if n is None or r["players"] == n]
        if not sel:
            continue
        a = [r["a"]["pos"] for r in sel]
        d = [r["b"]["pos"] - r["a"]["pos"] for r in sel]
        mean = sum(d) / len(d)
        se = math.sqrt(sum((x - mean) ** 2 for x in d) / max(1, len(d) - 1) / len(d))
        label = f"{n}p" if n else "all"
        print(f"{label:>3}: {len(sel):3} pairs  A pos {sum(a) / len(a):.2f}  B pos {(sum(a) + sum(d)) / len(a):.2f}  "
              f"B - A {mean:+.2f} +- {se:.2f}  (B better {sum(x < 0 for x in d)}, A better {sum(x > 0 for x in d)})")


def main():
    p = argparse.ArgumentParser()
    p.add_argument("command", choices=["pool", "run", "report"])
    p.add_argument("name", nargs="?")
    p.add_argument("--a")
    p.add_argument("--b")
    p.add_argument("--pairs", type=int, default=60)
    p.add_argument("--only", type=int, nargs="+", choices=[2, 3, 4],
                   help="run: play only the pairs with these player counts (pair indices are kept)")
    p.add_argument("--seed-base", type=int, default=1000)
    p.add_argument("--from", dest="lo", type=int, default=250)
    p.add_argument("--to", dest="hi", type=int, default=450)
    p.add_argument("--size", type=int, default=16)
    args = p.parse_args()
    {"pool": make_pool, "run": run, "report": report}[args.command](args)


if __name__ == "__main__":
    main()
