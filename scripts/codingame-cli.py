"""Small CodinGame API client for the Hypersonic bot (token from ~/.config/codingame/token).

  python scripts/codingame-cli.py test [--games 3] [--opponent default] [--players 2-4] [--file submission/hypersonic-bot.rs]
  python scripts/codingame-cli.py submit [--file ...]
  python scripts/codingame-cli.py progress | opponents | statement

`test` saves each log to logs/<test_game_id>.log and prints a one-line summary per game.
The token is never printed.
"""
import argparse
import json
import pathlib
import re
import time
import urllib.error
import urllib.request

API = "https://www.codingame.com/api/v1"
PUZZLE = "hypersonic"
ROOT = pathlib.Path(__file__).resolve().parent.parent
TOKEN = (pathlib.Path.home() / ".config" / "codingame" / "token").read_text().strip()


def call(method: str, path: str, body=None):
    """JSON request with retries on 429 (Retry-After) and busy test games (409)."""
    data = json.dumps(body).encode() if body is not None else None
    for _ in range(10):
        req = urllib.request.Request(API + path, data=data, method=method, headers={
            "Authorization": f"Bearer {TOKEN}", "Content-Type": "application/json"})
        try:
            with urllib.request.urlopen(req, timeout=60) as resp:
                raw = resp.read()
                if "json" in resp.headers.get("Content-Type", ""):
                    return json.loads(raw or b"{}")
                return raw.decode("utf-8")
        except urllib.error.HTTPError as err:
            problem = json.loads(err.read() or b"{}")
            if err.code == 429:
                time.sleep(int(err.headers.get("Retry-After", "10")) + 1)
                continue
            if err.code == 409 and problem.get("test_game_id"):
                wait_game(problem["test_game_id"])
                continue
            raise SystemExit(f"HTTP {err.code}: {problem.get('title')} - {problem.get('hint')}")
    raise SystemExit("gave up after repeated rate limits")


def wait_game(game_id: int) -> dict:
    """Polls a running test game (text format: `status: ...` line, then hint or log)."""
    while True:
        text = call("GET", f"/test-games/{game_id}?wait=30")
        status = text.split("\n", 1)[0].removeprefix("status:").strip()
        if status in ("done", "failed"):
            hint = re.search(r"^hint: (.*)$", text, re.M)
            return {"test_game_id": game_id, "status": status, "log": text,
                    "hint": hint.group(1) if status == "failed" and hint else ""}


def summarize(log: str) -> str:
    scores = re.search(r"scores: (.*)", log)
    seed = re.search(r"seed=(-?\d+)", log)
    iters = [int(v) for v in re.findall(r"iters=(\d+)", log)]
    preds = re.findall(r"pred_hits=(\d+)/(\d+)", log)
    timeouts = len(re.findall(r"not provided|timeout", log, re.I))
    parts = [f"seed={seed.group(1) if seed else '?'}", f"scores[{scores.group(1) if scores else '?'}]",
             f"desync_lines={log.count('DESYNC')}", f"timeouts={timeouts}"]
    if iters:
        parts.append(f"iters min/avg={min(iters)}/{sum(iters) // len(iters)}")
    if preds:
        hits, total = map(int, preds[-1])
        parts.append(f"pred={hits}/{total}")
    return " ".join(parts)


def code_body(args) -> dict:
    return {"language": "Rust", "code": (ROOT / args.file).read_text(encoding="utf-8")}


def cmd_test(args) -> None:
    logs = ROOT / "logs"
    logs.mkdir(exist_ok=True)
    for _ in range(args.games):
        body = {**code_body(args), "opponents": [args.opponent] * (args.players - 1)}
        if args.seed:
            body["game_options"] = f"seed={args.seed}"
        res = call("POST", f"/puzzles/{PUZZLE}/test-games?wait=30", body)
        if res.get("status") not in ("done", "failed"):
            res = wait_game(res["test_game_id"])
        log = res.get("log", "")
        (logs / f"{res.get('test_game_id')}.log").write_text(log, encoding="utf-8")
        print(res.get("test_game_id"), res.get("status"), res.get("hint", ""), summarize(log),
              "| test games left:", res.get("limits", {}).get("test_games", {}).get("remaining"))


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("command", choices=["test", "submit", "progress", "opponents", "statement"])
    parser.add_argument("--games", type=int, default=1)
    parser.add_argument("--opponent", default="default")
    parser.add_argument("--players", type=int, default=2, choices=[2, 3, 4], help="players per test game")
    parser.add_argument("--seed")
    parser.add_argument("--file", default="submission/hypersonic-bot.rs")
    args = parser.parse_args()
    if args.command == "test":
        cmd_test(args)
    elif args.command == "submit":
        print(call("POST", f"/puzzles/{PUZZLE}/submissions", code_body(args)))
    elif args.command == "statement":
        res = call("GET", f"/puzzles/{PUZZLE}")
        (ROOT / "logs" / "statement.md").write_text(f"league: {res.get('league')}\n\n{res.get('statement')}", encoding="utf-8")
        print("league:", res.get("league"), "-> logs/statement.md")
    else:
        res = call("GET", f"/puzzles/{PUZZLE}/{args.command}")
        res.pop("limits", None)
        print(json.dumps(res, indent=1)[:4000])


if __name__ == "__main__":
    main()
