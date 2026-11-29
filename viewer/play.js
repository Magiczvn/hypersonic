// play.html: a turn-based game against the bot through /api/play (scripts/play_session.py).
// Loads after replay-blast.js, replay-sprites.js, replay-effects.js and replay-board.js.
"use strict";

const $ = id => document.getElementById(id);
const canvas = $("board");
let ctx = fitBoardCanvas(canvas);
/** {id, names, me, frames, over, places}; frames[t] = state before turn t. */
let match = null;
/** Animation of the last step: {start, dur}, or null. */
let anim = null;
let hover = null;
let busy = false;
/** Space held: the next arrow places a bomb first. `used`: an arrow consumed it. */
const space = { down: false, used: false };
const KEY_DIRS = { ArrowRight: 1, ArrowLeft: 2, ArrowDown: 3, ArrowUp: 4 };
const STEP_MS = 260;

function escapeHtml(s) { return String(s).replace(/[&<>"]/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c])); }

async function post(path, body) {
  const res = await fetch(path, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) });
  if (!res.ok) throw new Error(res.statusText || `HTTP ${res.status}`);
  return res.json();
}

function setStatus(text, error = false) {
  $("status").textContent = text;
  $("status").classList.toggle("error", error);
}

function last() { return match.frames[match.frames.length - 1]; }
function meAlive() { return !!last().players[match.me][2]; }

async function newGame() {
  if (busy) return;
  busy = true;
  setStatus("Starting…");
  try {
    const r = await post("/api/play/new", { players: Number($("players").value), ms: Number($("ms").value) });
    match = { id: r.id, seed: r.seed, names: r.names, me: r.me, frames: [r.frame], over: false, places: null };
    anim = null;
    $("chips").innerHTML = `<span class="chip">${r.names.length} players</span><span class="chip">seed ${r.seed}</span>`;
    render();
  } catch (e) {
    setStatus(`Cannot start: ${e.message}`, true);
  } finally {
    busy = false;
  }
}

async function play(action) {
  if (!match || match.over || busy) return;
  busy = true;
  try {
    const r = await post("/api/play/step", { id: match.id, action });
    last().moves = r.moves;
    match.frames.push(r.frame);
    match.over = r.over;
    match.places = r.places;
    anim = { start: performance.now(), dur: STEP_MS };
    render();
    if (action >= 5 && !r.moves[match.me].endsWith("+bomb") && !match.over) setStatus(`${$("status").textContent} (no bomb placed: none left, or one already here)`);
  } catch (e) {
    setStatus(`Turn failed: ${e.message}`, true);
  } finally {
    busy = false;
  }
}

/** Takes back the last turn (also after the game ended). */
async function undo() {
  if (!match || busy || match.frames.length < 2) return;
  busy = true;
  try {
    const r = await post("/api/play/undo", { id: match.id });
    match.frames.pop();
    delete last().moves;
    match.over = false;
    match.places = r.places;
    anim = null;
    render();
  } catch (e) {
    setStatus(`Undo failed: ${e.message}`, true);
  } finally {
    busy = false;
  }
}

/** Bots play on (you stay) until the game ends. */
async function finish() {
  $("finish").hidden = true;
  while (match && !match.over) {
    await play(0);
    await new Promise(r => setTimeout(r, STEP_MS));
  }
}

function render() {
  const f = last(), turn = match.frames.length - 1;
  $("cards").innerHTML = f.players.map(([, , alive, bombs, range, boxes], p) => {
    const place = match.over && match.places ? `<span class="badge ${match.places[p] === 1 ? "win" : "dead"}">#${match.places[p]}</span>` : "";
    return `<div class="player${p === match.me ? " me" : ""}${alive ? "" : " dead"}" style="--c:${PLAYER_COLORS[p]}">` +
      `<div class="name">${escapeHtml(match.names[p])}${place}</div><div class="boxes">${boxes}</div>` +
      `<div class="stats"><span>bombs ${bombs}</span><span>range ${range}</span></div></div>`;
  }).join("");
  $("finish").hidden = match.over || meAlive();
  $("undo").disabled = match.frames.length < 2;
  if (match.over) {
    const place = match.places[match.me];
    setStatus(`Game over at turn ${turn}: you finish #${place} of ${match.names.length}. Press N for a new game.`);
  } else if (!meAlive()) {
    setStatus(`You are out (turn ${turn}). Let the bots finish to see your place.`);
  } else {
    setStatus(`Turn ${turn}: your move.`);
  }
}

function loop(now) {
  if (match) {
    const t = match.frames.length - 1;
    const prev = anim && t > 0 ? match.frames[t - 1] : null;
    const p = prev ? Math.min(1, (now - anim.start) / anim.dur) : 1;
    if (p >= 1) anim = null;
    const hovered = drawScene(ctx, match.frames[t], prev, p, now / 1000, match.names, match.me, hover);
    canvas.style.cursor = hovered ? "pointer" : "default";
  }
  requestAnimationFrame(loop);
}

document.addEventListener("keydown", e => {
  if (e.target.tagName === "SELECT") return;
  if (e.key === "n" || e.key === "N") return void newGame();
  if (e.key === " ") {
    e.preventDefault();
    if (!e.repeat) { space.down = true; space.used = false; $("armed").hidden = false; }
  } else if (e.key in KEY_DIRS) {
    e.preventDefault();
    if (e.repeat) return;
    if (space.down) space.used = true;
    play(KEY_DIRS[e.key] + (space.down ? 5 : 0));
  } else if (e.key === "u" || e.key === "U" || e.key === "Backspace") {
    e.preventDefault();
    undo();
  } else if (e.key === "Enter") {
    e.preventDefault();
    play(0);
  }
});
document.addEventListener("keyup", e => {
  if (e.key !== " ") return;
  e.preventDefault();
  if (space.down && !space.used) play(5);
  space.down = false;
  $("armed").hidden = true;
});
window.addEventListener("blur", () => { space.down = false; $("armed").hidden = true; });
canvas.addEventListener("mousemove", e => {
  const r = canvas.getBoundingClientRect();
  const x = Math.floor((e.clientX - r.left) / r.width * GRID_W), y = Math.floor((e.clientY - r.top) / r.height * GRID_H);
  hover = x >= 0 && y >= 0 && x < GRID_W && y < GRID_H ? [x, y] : null;
});
canvas.addEventListener("mouseleave", () => { hover = null; });
$("new").onclick = newGame;
$("finish").onclick = finish;
$("undo").onclick = undo;
window.addEventListener("resize", () => { ctx = fitBoardCanvas(canvas); });
requestAnimationFrame(loop);
