"""Genetic tuning of SearchConfig parameters with the local arena.

Tunes one profile of the bot at a time (`--profile duel`: 2 players alive, `trio`: 3, `quad`: 4,
`crowd`: trio and quad together). Runs start from the profile's current values (START). Each candidate (B, `--b trio.depth=...`) plays every `--vs` opponent (A: the
default v10, or a past version as a config, see OPPONENTS) seat-swapped in batches of the
profile's player counts (games turn into duels late). Fitness = mean of (A avg rank - B avg rank)
/ (players - 1) over every batch it played: > 0 means better than the opponents. All candidates of a generation
use the same seed; survivors play again on each new generation's seed, so lucky
one-off scores fade out. State is saved after every evaluation (resume by rerunning).

Usage:
  python scripts/ga-tune.py --profile duel|crowd|trio|quad [--pop 12] [--gens 8] [--games 120] [--ms 20]
  python scripts/ga-tune.py --profile trio --vs v7,v6,v4,v2 --games 40   # past versions as opponents
  python scripts/ga-tune.py --profile duel --validate "depth=17,item=1.2" [--seeds 5]   # fresh seeds
  python scripts/ga-tune.py --profile crowd --genes death,box_slope   # tune only these genes

With `--genes`, the other genes are left out of the spec (they keep the profile's values).
"""
import argparse
import json
import pathlib
import random
import re
import subprocess

ROOT = pathlib.Path(__file__).resolve().parent.parent
# name: (low, high, is_int, default). Defaults mirror Profiles::default() (crowd; see DUEL_DEFAULTS).
SPACE = {
    "depth": (10, 22, True, 15),
    "gamma": (0.85, 1.0, False, 0.975),
    "ucb": (0.3, 1.6, False, 0.618),
    "item": (0.3, 3.0, False, 1.344),
    "death": (0.5, 12.0, False, 5.0),
    "win": (0.0, 10.0, False, 0.0),
    "potential": (0.0, 1.5, False, 0.768),
    "bomb_odds": (3, 20, True, 12),
    "box_slope": (0.0, 1.0, False, 0.0),
    "box_lead": (-1.0, 1.0, False, 0.0),
    "contest": (0.4, 1.0, False, 1.0),
}
# Duel profile since v10 (dTop of logs/ga-duel-v9): the start of duel runs.
DUEL_DEFAULTS = {"depth": 14, "gamma": 0.976, "ucb": 0.589, "item": 0.749, "death": 1.746, "win": 0.907,
                 "potential": 0.671, "bomb_odds": 10, "box_slope": 0.229, "box_lead": -0.257, "contest": 0.866}
# Current crowd / quad profile (src/search_profiles.rs, v8): the start of crowd and quad runs.
CROWD_DEFAULTS = {"depth": 15, "gamma": 0.994, "ucb": 0.791, "item": 1.165, "death": 2.0, "win": 0.753,
                  "potential": 1.003, "bomb_odds": 7, "box_slope": 0.25, "box_lead": 0.0, "contest": 0.75}
# Trio profile since v8 (GA candidate #3 of logs/ga-trio): the start of trio runs. v9 adds free 0.5 and
# door 6 (not genes: they keep the profile's values).
TRIO_DEFAULTS = {"depth": 18, "gamma": 0.976, "ucb": 0.489, "item": 0.742, "death": 1.112, "win": 2.808,
                 "potential": 1.319, "bomb_odds": 7, "box_slope": 0.02, "box_lead": -0.254, "contest": 0.789}
START = {"duel": DUEL_DEFAULTS, "crowd": CROWD_DEFAULTS, "trio": TRIO_DEFAULTS, "quad": CROWD_DEFAULTS}
PLAYERS = {"duel": [2], "crowd": [3, 4], "trio": [3], "quad": [4]}
# Past versions as configs on today's engine (`--vs`): their decision rules, not their slower search.
# Each line adds to the one before (versions/vN/info.txt "Contents").
OPPONENTS = {"endgame-press": "", "v10": "fearless=false,press=0"}
OPPONENTS["v9"] = OPPONENTS["v10"] + (",duel.depth=15,duel.gamma=0.975,duel.ucb=0.618,duel.item=1.5,duel.death=3.291,duel.win=0,"
                   "duel.potential=0.768,duel.bomb_odds=12,duel.box_slope=0,duel.box_lead=0,duel.contest=0.75")
OPPONENTS["v8"] = OPPONENTS["v9"] + ",trio.free=0"
OPPONENTS["v7"] = (OPPONENTS["v8"] + ",trio.depth=15,trio.gamma=0.994,trio.ucb=0.791,trio.bomb_item=1.165,trio.range_item=1.165,trio.death=2,"
                   "trio.win=0.753,trio.potential=1.003,trio.box_slope=0.25,trio.box_lead=0,trio.contest=0.75")
OPPONENTS["v6"] = OPPONENTS["v7"] + ",crowd.contest=1"
OPPONENTS["v5"] = OPPONENTS["v6"] + ",crowd.depth=13"
OPPONENTS["v4"] = OPPONENTS["v5"] + ",duel.contest=1"
OPPONENTS["v3"] = OPPONENTS["v4"] + ",crowd.box_slope=0,crowd.item_void=false"
OPPONENTS["v2"] = OPPONENTS["v3"] + ",rollout_escape=false"
PROFILE = "crowd"  # set from --profile in main()
LINE = re.compile(r"^([AB]): outright wins (\d+) .*? avg rank ([\d.]+)", re.M)


def spec(genes: dict) -> str:
    return ",".join(f"{PROFILE}.{k}={v}" for k, v in genes.items())


def clamp(name: str, value: float):
    low, high, is_int, _ = SPACE[name]
    value = min(high, max(low, value))
    return int(round(value)) if is_int else round(value, 3)


def arena(genes: dict, players: int, seed: int, args, opponent: str = "v10") -> float:
    """One batch of `genes` (B) against `opponent` (A); returns the normalised rank gain of `genes`."""
    cmd = ["cargo", "run", "-q", "--release", "--bin", "arena", "--", "--games", str(args.games),
           "--players", str(players), "--ms", str(args.ms), "--threads", str(args.threads),
           "--seed", str(seed), "--b", spec(genes)]
    if OPPONENTS[opponent]:
        cmd += ["--a", OPPONENTS[opponent]]
    out = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True, check=True).stdout
    rank = {m[0]: float(m[2]) for m in LINE.findall(out)}
    if set(rank) != {"A", "B"}:
        raise RuntimeError(f"unexpected arena output:\n{out}")
    return (rank["A"] - rank["B"]) / (players - 1)


def evaluate(ind: dict, seed: int, args, log) -> None:
    """Plays `ind` on `seed` (once per seed) in every player count against every `--vs`
    opponent and updates its fitness (mean gain over all batches)."""
    if seed in ind["seeds"]:
        return
    for players in args.players:
        for k, opponent in enumerate(args.vs):
            gain = arena(ind["genes"], players, seed + players + 10 * k, args, opponent)
            ind["gains"].append(gain)
            log(f"  {players}p seed {seed} vs {opponent}: {gain:+.3f}  {spec(ind['genes'])}")
    ind["seeds"].append(seed)
    ind["fitness"] = sum(ind["gains"]) / len(ind["gains"])


def new_individual(genes: dict) -> dict:
    return {"genes": genes, "gains": [], "seeds": [], "fitness": None}


def mutate(genes: dict, rate: float, rng: random.Random) -> dict:
    out = dict(genes)
    for name, (low, high, _, _) in SPACE.items():
        if rng.random() < rate:
            out[name] = clamp(name, out[name] + rng.gauss(0, 0.15 * (high - low)))
    return out


def crossover(a: dict, b: dict, rng: random.Random) -> dict:
    return {k: (a if rng.random() < 0.5 else b)[k] for k in SPACE}


def tournament(pop: list, rng: random.Random) -> dict:
    return max(rng.sample(pop, min(3, len(pop))), key=lambda i: i["fitness"])


def next_generation(pop: list, args, rng: random.Random) -> list:
    ranked = sorted(pop, key=lambda i: i["fitness"], reverse=True)
    survivors = ranked[: args.elite]  # keep their history: they are re-tested on the new seed
    children = []
    while len(survivors) + len(children) < args.pop:
        genes = mutate(crossover(tournament(pop, rng)["genes"], tournament(pop, rng)["genes"], rng), 0.4, rng)
        children.append(new_individual(genes))
    return survivors + children


def run_ga(args) -> None:
    out = ROOT / args.out
    out.mkdir(parents=True, exist_ok=True)
    state_file, log_file = out / "state.json", out / "ga.log"

    def log(msg: str) -> None:
        print(msg, flush=True)
        with log_file.open("a", encoding="utf-8") as fh:
            fh.write(msg + "\n")

    def save(state: dict) -> None:
        state_file.write_text(json.dumps(state, indent=1), encoding="utf-8")

    rng = random.Random(args.rng)
    if state_file.exists():
        state = json.loads(state_file.read_text(encoding="utf-8"))
        rng.setstate(tuple(state["rng"][:1]) + (tuple(state["rng"][1]),) + tuple(state["rng"][2:]))
        log(f"resuming at generation {state['gen']}")
    else:
        default = {k: v[3] for k, v in SPACE.items()}
        default.update({k: v for k, v in START[PROFILE].items() if k in SPACE})
        pop = [new_individual(default)] + [new_individual(mutate(default, 1.0, rng)) for _ in range(args.pop - 1)]
        state = {"gen": 0, "pop": pop, "rng": None}
    while state["gen"] < args.gens:
        seed = args.seed + 100 * state["gen"]
        log(f"== generation {state['gen']} (seed {seed})")
        for ind in state["pop"]:
            evaluate(ind, seed, args, log)
            state["rng"] = rng.getstate()
            save(state)
        best = max(state["pop"], key=lambda i: i["fitness"])
        log(f"best {best['fitness']:+.3f} over {len(best['gains'])} batches: {spec(best['genes'])}")
        state["pop"] = next_generation(state["pop"], args, rng)
        state["gen"] += 1
        state["rng"] = rng.getstate()
        save(state)
    log("top candidates (validate them on fresh seeds before submitting):")
    for ind in sorted((i for i in state["pop"] if i["fitness"] is not None), key=lambda i: -i["fitness"])[:3]:
        log(f"  {ind['fitness']:+.3f} ({len(ind['gains'])} batches) {spec(ind['genes'])}")


def validate(args) -> None:
    genes = dict(pair.split("=", 1) for pair in args.validate.split(","))  # bare keys: prefixed by spec()
    gains = []
    for k in range(args.seeds):
        for players in args.players:
            for j, opponent in enumerate(args.vs):
                gains.append(arena(genes, players, 900_000 + 37 * k + players + 10 * j, args, opponent))
                print(f"{players}p seed #{k} vs {opponent}: {gains[-1]:+.3f}", flush=True)
    print(f"mean gain {sum(gains) / len(gains):+.3f} over {len(gains)} batches")


def main() -> None:
    p = argparse.ArgumentParser()
    p.add_argument("--pop", type=int, default=12)
    p.add_argument("--elite", type=int, default=3)
    p.add_argument("--gens", type=int, default=8)
    p.add_argument("--games", type=int, default=120)
    p.add_argument("--ms", type=int, default=20)
    p.add_argument("--threads", type=int, default=4)
    p.add_argument("--profile", choices=list(PLAYERS), required=True)
    p.add_argument("--players", type=lambda s: [int(n) for n in s.split(",")], help="default: by profile")
    p.add_argument("--seed", type=int, default=5000)
    p.add_argument("--rng", type=int, default=1)
    p.add_argument("--out", help="default: logs/ga-<profile>")
    p.add_argument("--validate", help="config spec to check on fresh seeds instead of running the GA")
    p.add_argument("--seeds", type=int, default=5)
    p.add_argument("--genes", help="comma list: tune only these genes of SPACE")
    p.add_argument("--vs", default="v10", help=f"comma list of opponents among {','.join(OPPONENTS)}")
    args = p.parse_args()
    args.vs = args.vs.split(",")
    if unknown := [v for v in args.vs if v not in OPPONENTS]:
        p.error(f"unknown opponents: {unknown}")
    global PROFILE
    PROFILE = args.profile
    if args.genes:
        names = args.genes.split(",")
        unknown = [n for n in names if n not in SPACE]
        if unknown:
            p.error(f"unknown genes: {unknown}")
        for name in [n for n in SPACE if n not in names]:
            del SPACE[name]
    args.players = args.players or PLAYERS[PROFILE]
    args.out = args.out or f"logs/ga-{PROFILE}"
    validate(args) if args.validate else run_ga(args)


if __name__ == "__main__":
    main()
