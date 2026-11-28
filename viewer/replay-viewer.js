// Board rendering, animation and controls of replay-viewer.html. Loads after
// replay-blast.js (rules), replay-sprites.js, replay-effects.js, replay-panel.js, replay-chart.js and replay-search.js.
"use strict";

const canvas = document.getElementById("board");
const ctx = canvas.getContext("2d");
const $ = id => document.getElementById(id);
let game = null, t = 0, timer = null;
/** Step animation from frame t-1 to t: start time and duration in ms (null = none). */
let anim = null;
/** Board cell under the mouse ([x, y]) or null. */
let hover = null;

function fitCanvas() {
  const dpr = window.devicePixelRatio || 1;
  canvas.width = GRID_W * CELL * dpr;
  canvas.height = GRID_H * CELL * dpr;
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
}

const ease = p => p * p * (3 - 2 * p);
const solid = c => c === "X" || "#rb".includes(c);

function drawBoard(now) {
  const f = game.frames[t], secs = now / 1000;
  const prev = anim && t > 0 ? game.frames[t - 1] : null;
  const p = prev ? Math.min(1, (now - anim.start) / anim.dur) : 1;
  if (p >= 1) anim = null;
  const burned = prev ? explodingCells(prev) : [];
  const [sx, sy] = shake(burned.length > 0, p);
  ctx.save();
  ctx.clearRect(0, 0, GRID_W * CELL, GRID_H * CELL);
  ctx.translate(sx, sy);
  for (let y = 0; y < GRID_H; y++) for (let x = 0; x < GRID_W; x++) {
    ctx.drawImage((x + y) % 2 ? TILES.floorB : TILES.floorA, x * CELL, y * CELL, CELL, CELL);
  }
  for (let y = 0; y < GRID_H; y++) for (let x = 0; x < GRID_W; x++) if (solid(cellAt(f, x, y))) drawCastShadow(ctx, x, y);
  for (const [x, y] of explodingCells(f)) drawDanger(ctx, x, y, secs);
  for (let y = 0; y < GRID_H; y++) for (let x = 0; x < GRID_W; x++) {
    const c = cellAt(f, x, y), px = x * CELL, py = y * CELL;
    if (c === "X") ctx.drawImage(TILES.wall, px, py, CELL, CELL);
    else if ("#rb".includes(c)) ctx.drawImage(TILES.box, px, py, CELL, CELL);
    if (c === "r" || c === "b") drawItem(ctx, px, py, c, true, secs);
    if (c === "1" || c === "2") drawItem(ctx, px, py, c, false, secs);
  }
  for (const [x, y, owner, tm] of f.bombs) drawBomb(ctx, x * CELL, y * CELL, owner, tm, secs);
  if (prev) drawDebris(ctx, prev, f, p);
  const tags = []; // name tags drawn last, above flames and other robots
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
    const bob = 1.5 + 1.5 * Math.sin(secs * 4 + i * 1.7);
    ctx.globalAlpha = alpha;
    drawPlayer(ctx, fx * CELL + stack * 6, fy * CELL - stack * 6, i, i === game.me, dir, bob);
    ctx.globalAlpha = 1;
    // Stacked players get their tags one above the other.
    tags.push([fx * CELL, fy * CELL - stack * 17, i, alpha]);
  });
  if (prev) drawFlames(ctx, burned, p);
  for (const [px, py, i, alpha] of tags) drawNameTag(ctx, px, py, i, game.names[i], alpha);
  const hovered = hover && f.bombs.find(b => b[0] === hover[0] && b[1] === hover[1]);
  canvas.style.cursor = hovered ? "pointer" : "default";
  if (hovered) drawChainHover(ctx, f, hovered, game.names, secs);
  ctx.restore();
}

function loop(now) {
  if (game) drawBoard(now);
  requestAnimationFrame(loop);
}

function escapeHtml(s) { return String(s).replace(/[&<>"]/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c])); }

function go(n) {
  if (!game) return;
  const next = Math.max(0, Math.min(game.frames.length - 1, n));
  // Animate single steps forward; jumps and steps back show the frame at once.
  anim = next === t + 1 ? { start: performance.now(), dur: Math.min(420, Number($("speed").value) * 0.9) } : null;
  t = next;
  updatePanel(game, t);
  drawChart(game, t);
  requestSearch(game, t);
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

/** `log`: path under logs/ when opened from the log browser (enables the bot search box). */
function load(text, name, log = null) {
  try {
    const g = JSON.parse(text);
    if (!Array.isArray(g.frames) || !g.frames.length) throw new Error("no frames");
    stop();
    g.log = log;
    game = g; t = 0; anim = null;
    $("slider").max = g.frames.length - 1;
    buildPanel(g);
    setChips(g, name);
    updatePanel(g, 0);
    drawChart(g, 0);
    requestSearch(g, 0);
  } catch (e) {
    alert(`Cannot read ${name}: ${e.message}`);
  }
}

function readFile(file) { if (file) file.text().then(text => load(text, file.name)); }

$("file").addEventListener("change", e => readFile(e.target.files[0]));
let dragDepth = 0;
document.addEventListener("dragenter", e => { e.preventDefault(); dragDepth++; document.body.classList.add("dragging"); });
document.addEventListener("dragleave", () => { if (--dragDepth <= 0) { dragDepth = 0; document.body.classList.remove("dragging"); } });
document.addEventListener("dragover", e => e.preventDefault());
document.addEventListener("drop", e => {
  e.preventDefault(); dragDepth = 0; document.body.classList.remove("dragging");
  readFile(e.dataTransfer.files[0]);
});
canvas.addEventListener("mousemove", e => {
  const r = canvas.getBoundingClientRect();
  const x = Math.floor((e.clientX - r.left) / r.width * GRID_W), y = Math.floor((e.clientY - r.top) / r.height * GRID_H);
  hover = x >= 0 && y >= 0 && x < GRID_W && y < GRID_H ? [x, y] : null;
});
canvas.addEventListener("mouseleave", () => { hover = null; });
$("first").onclick = () => go(0);
$("prev").onclick = () => go(t - 1);
$("next").onclick = () => go(t + 1);
$("play").onclick = togglePlay;
$("slider").oninput = e => go(Number(e.target.value));
// A death marker replays the step in which that player dies.
$("markers").onclick = e => { if (e.target.dataset.t) { stop(); go(Number(e.target.dataset.t) - 1); go(t + 1); } };
$("speed").onchange = () => { if (timer) { stop(); togglePlay(); } };
document.addEventListener("keydown", e => {
  if (e.target.tagName === "SELECT") return;
  if (e.key === "ArrowLeft") go(t - 1);
  else if (e.key === "ArrowRight") go(t + 1);
  else if (e.key === "Home") go(0);
  else if (e.key === "End" && game) go(game.frames.length - 1);
  else if (e.key === " ") { e.preventDefault(); togglePlay(); }
});
fitCanvas();
window.addEventListener("resize", fitCanvas);
requestAnimationFrame(loop);
