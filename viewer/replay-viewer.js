// Board rendering, animation and controls of replay-viewer.html.
// Needs replay-blast.js (rules) and replay-sprites.js (drawing) loaded first.
"use strict";

const canvas = document.getElementById("board");
const ctx = canvas.getContext("2d");
const $ = id => document.getElementById(id);
let game = null, t = 0, timer = null;
/** Step animation from frame t-1 to t: start time and duration in ms (null = none). */
let anim = null;

function fitCanvas() {
  const dpr = window.devicePixelRatio || 1;
  canvas.width = GRID_W * CELL * dpr;
  canvas.height = GRID_H * CELL * dpr;
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
}

const ease = p => p * p * (3 - 2 * p);

function drawBoard(now) {
  const f = game.frames[t];
  const prev = anim && t > 0 ? game.frames[t - 1] : null;
  const p = prev ? Math.min(1, (now - anim.start) / anim.dur) : 1;
  if (p >= 1) anim = null;
  const pulse = (now / 700) % 1;
  for (let y = 0; y < GRID_H; y++) for (let x = 0; x < GRID_W; x++) {
    const c = cellAt(f, x, y), px = x * CELL, py = y * CELL;
    ctx.drawImage(c === "X" ? TILES.wall : "#rb".includes(c) ? TILES.box : TILES.floor, px, py);
    if (c === "r" || c === "b") drawItem(ctx, px, py, c, true);
    if (c === "1" || c === "2") drawItem(ctx, px, py, c, false);
  }
  for (const [x, y] of explodingCells(f)) drawDanger(ctx, x * CELL, y * CELL, pulse);
  if (prev && p < 1) for (const [x, y] of explodingCells(prev)) drawFlame(ctx, x * CELL, y * CELL, 1 - p);
  for (const [x, y, owner, tm] of f.bombs) drawBomb(ctx, x * CELL, y * CELL, owner, tm, pulse);
  f.players.forEach(([x, y, alive], i) => {
    const before = prev && prev.players[i];
    let dir = [0, 0], fx = x, fy = y, alpha = 1;
    if (before && before[2]) {
      dir = [Math.sign(x - before[0]), Math.sign(y - before[1])];
      fx = before[0] + (x - before[0]) * ease(p);
      fy = before[1] + (y - before[1]) * ease(p);
    }
    if (!alive) {
      if (!before || !before[2] || p >= 1) return;
      alpha = 1 - p; // fades out the round it dies
    }
    const stack = f.players.slice(0, i).filter(q => q[0] === x && q[1] === y && q[2]).length;
    ctx.globalAlpha = alpha;
    drawPlayer(ctx, fx * CELL + stack * 6, fy * CELL - stack * 6, i, i === game.me, dir);
    ctx.globalAlpha = 1;
  });
}

function loop(now) {
  if (game) drawBoard(now);
  requestAnimationFrame(loop);
}

function escapeHtml(s) { return String(s).replace(/[&<>"]/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c])); }

function panel() {
  const f = game.frames[t];
  $("rows").innerHTML = f.players.map(([, , alive, bombsLeft, range, boxes], p) =>
    `<tr class="${alive ? "" : "dead"}"><td><span class="dot" style="background:${PLAYER_COLORS[p]}"></span>${p} ${escapeHtml(game.names[p])}${p === game.me ? " (me)" : ""}</td>` +
    `<td>${boxes}</td><td>${bombsLeft}</td><td>${range}</td><td>${f.moves ? escapeHtml(f.moves[p]) : ""}</td></tr>`).join("");
  $("bombs").textContent = f.bombs.map(([x, y, o, tm, r]) => `bomb (${x},${y}) owner ${o} timer ${tm} range ${r}`).join("\n") || "no bombs";
  $("turn").textContent = `turn ${t} / ${game.frames.length - 1}`;
  $("slider").value = t;
}

function go(n) {
  if (!game) return;
  const next = Math.max(0, Math.min(game.frames.length - 1, n));
  // Animate single steps forward; jumps and steps back show the frame at once.
  anim = next === t + 1 ? { start: performance.now(), dur: Math.min(320, Number($("speed").value) * 0.85) } : null;
  t = next;
  panel();
  if (t === game.frames.length - 1) stop();
}

function stop() { clearInterval(timer); timer = null; $("play").textContent = "▶"; }

function togglePlay() {
  if (!game) return;
  if (timer) return stop();
  if (t === game.frames.length - 1) go(0);
  timer = setInterval(() => go(t + 1), Number($("speed").value));
  $("play").textContent = "⏸";
}

function load(text, name) {
  try {
    const g = JSON.parse(text);
    if (!Array.isArray(g.frames) || !g.frames.length) throw new Error("no frames");
    stop();
    game = g; t = 0; anim = null;
    $("slider").max = g.frames.length - 1;
    $("title").textContent = name;
    panel();
  } catch (e) {
    alert(`Cannot read ${name}: ${e.message}`);
  }
}

function readFile(file) { if (file) file.text().then(text => load(text, file.name)); }

$("file").addEventListener("change", e => readFile(e.target.files[0]));
const drop = $("drop");
drop.addEventListener("dragover", e => { e.preventDefault(); drop.classList.add("over"); });
drop.addEventListener("dragleave", () => drop.classList.remove("over"));
drop.addEventListener("drop", e => { e.preventDefault(); drop.classList.remove("over"); readFile(e.dataTransfer.files[0]); });
$("first").onclick = () => go(0);
$("prev").onclick = () => go(t - 1);
$("next").onclick = () => go(t + 1);
$("play").onclick = togglePlay;
$("slider").oninput = e => go(Number(e.target.value));
$("speed").onchange = () => { if (timer) { stop(); togglePlay(); } };
document.addEventListener("keydown", e => {
  if (e.target.tagName === "INPUT" && e.target.type === "file") return;
  if (e.key === "ArrowLeft") go(t - 1);
  else if (e.key === "ArrowRight") go(t + 1);
  else if (e.key === " ") { e.preventDefault(); togglePlay(); }
});
fitCanvas();
window.addEventListener("resize", fitCanvas);
requestAnimationFrame(loop);
