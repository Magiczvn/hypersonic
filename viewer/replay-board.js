// Board drawing shared by replay-viewer.html and play.html. Loads after replay-blast.js,
// replay-sprites.js and replay-effects.js.
"use strict";

const ease = p => p * p * (3 - 2 * p);
const solid = c => c === "X" || "#rb".includes(c);

/** Fits a board canvas to the grid at the device pixel ratio; returns its context. */
function fitBoardCanvas(canvas) {
  const g = canvas.getContext("2d"), dpr = window.devicePixelRatio || 1;
  canvas.width = GRID_W * CELL * dpr;
  canvas.height = GRID_H * CELL * dpr;
  g.setTransform(dpr, 0, 0, dpr, 0, 0);
  return g;
}

/** Dashed red ring and a small cross on a bomb that will destroy no box for its owner. */
function drawWorthless(g, px, py) {
  const cx = px + CELL / 2, cy = py + CELL / 2, r = CELL * 0.44;
  g.save();
  g.strokeStyle = "rgba(255,70,70,.95)";
  g.lineWidth = 2;
  g.setLineDash([4, 3]);
  g.beginPath(); g.arc(cx, cy, r, 0, Math.PI * 2); g.stroke();
  g.setLineDash([]);
  const s = CELL * 0.12, ox = px + CELL - s * 1.6, oy = py + s * 1.6;
  g.beginPath(); g.moveTo(ox - s, oy - s); g.lineTo(ox + s, oy + s); g.moveTo(ox + s, oy - s); g.lineTo(ox - s, oy + s); g.stroke();
  g.restore();
}

/**
 * Draws frame `f`, animated from `prev` (null = no animation) at progress `p` (0..1).
 * `hover`: board cell under the mouse or null. Returns the hovered bomb, if any.
 */
function drawScene(g, f, prev, p, secs, names, me, hover) {
  const burned = prev ? explodingCells(prev) : [];
  const [sx, sy] = shake(burned.length > 0, p);
  g.save();
  g.clearRect(0, 0, GRID_W * CELL, GRID_H * CELL);
  g.translate(sx, sy);
  for (let y = 0; y < GRID_H; y++) for (let x = 0; x < GRID_W; x++) {
    g.drawImage((x + y) % 2 ? TILES.floorB : TILES.floorA, x * CELL, y * CELL, CELL, CELL);
  }
  for (let y = 0; y < GRID_H; y++) for (let x = 0; x < GRID_W; x++) if (solid(cellAt(f, x, y))) drawCastShadow(g, x, y);
  const danger = explodingCells(f);
  drawBlastRange(g, f, new Set(danger.map(([x, y]) => y * GRID_W + x)));
  for (const [x, y] of danger) drawDanger(g, x, y, secs);
  for (let y = 0; y < GRID_H; y++) for (let x = 0; x < GRID_W; x++) {
    const c = cellAt(f, x, y), px = x * CELL, py = y * CELL;
    if (c === "X") g.drawImage(TILES.wall, px, py, CELL, CELL);
    else if ("#rb".includes(c)) g.drawImage(TILES.box, px, py, CELL, CELL);
    if (c === "r" || c === "b") drawItem(g, px, py, c, true, secs);
    if (c === "1" || c === "2") drawItem(g, px, py, c, false, secs);
  }
  f.bombs.forEach(([x, y, owner, tm], i) => {
    drawBomb(g, x * CELL, y * CELL, owner, tm, secs);
    if (f.bombWorth && f.bombWorth[i] != null && f.bombWorth[i] <= 0) drawWorthless(g, x * CELL, y * CELL);
  });
  if (prev) drawDebris(g, prev, f, p);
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
    g.globalAlpha = alpha;
    drawPlayer(g, fx * CELL + stack * 6, fy * CELL - stack * 6, i, i === me, dir, bob);
    g.globalAlpha = 1;
    // Stacked players get their tags one above the other.
    tags.push([fx * CELL, fy * CELL - stack * 17, i, alpha, f.players[i][3]]);
  });
  if (prev) drawFlames(g, burned, p);
  for (const [px, py, i, alpha, bombs] of tags) drawNameTag(g, px, py, i, names[i], alpha, bombs);
  const hovered = hover && f.bombs.find(b => b[0] === hover[0] && b[1] === hover[1]);
  if (hovered) drawChainHover(g, f, hovered, names, secs);
  g.restore();
  return hovered;
}