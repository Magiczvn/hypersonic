"""Games against the bot for viewer/play.html: one `play` process per game (src/bin/play).

The server calls `new_game` and `step`; each game keeps its process until it is evicted
(over MAX_SESSIONS games, or idle for IDLE_SECONDS) or its process dies.
"""
import json
import pathlib
import random
import secrets
import subprocess
import threading
import time

MAX_SESSIONS = 4
IDLE_SECONDS = 30 * 60
PLAYERS = (2, 4)
MS = (10, 1000)


class Game:
    def __init__(self, exe: pathlib.Path):
        self.proc = subprocess.Popen([str(exe)], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                     stderr=subprocess.DEVNULL, text=True, bufsize=1)
        self.lock = threading.Lock()
        self.used = time.monotonic()

    def ask(self, command: str) -> dict:
        with self.lock:
            self.used = time.monotonic()
            if self.proc.poll() is not None:
                raise ValueError("the game process has stopped: start a new game")
            self.proc.stdin.write(command + "\n")
            self.proc.stdin.flush()
            line = self.proc.stdout.readline()
        if not line:
            raise ValueError("the game process gave no answer: start a new game")
        answer = json.loads(line)
        if "error" in answer:
            raise ValueError(answer["error"])
        return answer

    def close(self) -> None:
        if self.proc.poll() is None:
            self.proc.kill()


_games: dict = {}
_games_lock = threading.Lock()


def _evict(now: float) -> None:
    """Drops idle games, then the least recently used ones beyond MAX_SESSIONS - 1."""
    for gid in [g for g, game in _games.items() if now - game.used > IDLE_SECONDS]:
        _games.pop(gid).close()
    while len(_games) >= MAX_SESSIONS:
        oldest = min(_games, key=lambda g: _games[g].used)
        _games.pop(oldest).close()


def _int(body: dict, key: str, low: int, high: int, default: int) -> int:
    value = body.get(key, default)
    if not isinstance(value, int) or isinstance(value, bool) or not low <= value <= high:
        raise ValueError(f"{key} must be an integer in {low}..{high}")
    return value


def new_game(body: dict, exe: pathlib.Path) -> dict:
    players = _int(body, "players", *PLAYERS, 2)
    ms = _int(body, "ms", *MS, 100)
    seed = _int(body, "seed", 0, 2**63 - 1, random.randrange(2**63))
    if not exe.is_file():
        raise ValueError("play binary missing: restart the server to build it")
    with _games_lock:
        _evict(time.monotonic())
        gid = secrets.token_hex(8)
        game = _games[gid] = Game(exe)
    try:
        answer = game.ask(f"new {seed} {players} {ms}")
    except (ValueError, OSError):
        with _games_lock:
            _games.pop(gid, None)
        game.close()
        raise
    return {"id": gid, "seed": seed, **answer}


def _game(body: dict) -> Game:
    gid = body.get("id")
    with _games_lock:
        game = _games.get(gid) if isinstance(gid, str) else None
    if game is None:
        raise ValueError("unknown game: start a new one")
    return game


def undo(body: dict) -> dict:
    return _game(body).ask("undo")


def step(body: dict) -> dict:
    action = _int(body, "action", 0, 9, 0)
    return _game(body).ask(f"step {action}")
