// Board effects for replay-viewer.html: cast shadows, danger zones, explosions (flame beams,
// crate debris, screen shake). `p` is the progress 0..1 of the step animation.
"use strict";

/** Soft shadow that a wall or crate at cell (x, y) casts on the floor (down-right). */
function drawCastShadow(g, x, y) {
  g.fillStyle = "rgba(0,0,0,.28)";
  roundRect(g, x * CELL + 6, y * CELL + 8, CELL - 4, CELL - 4, 8);
  g.fill();
}

/** Warning on a cell a bomb at timer 1 will hit next round; `t` in seconds. */
function drawDanger(g, x, y, t) {
  const a = 0.14 + 0.1 * Math.sin(t * TAU * 1.5);
  g.fillStyle = `rgba(255,96,48,${a})`;
  g.fillRect(x * CELL + 1, y * CELL + 1, CELL - 2, CELL - 2);
  g.strokeStyle = `rgba(255,140,60,${a + 0.15})`; g.lineWidth = 1;
  g.strokeRect(x * CELL + 3.5, y * CELL + 3.5, CELL - 7, CELL - 7);
}

/**
 * Faint blast range of every bomb not going off next round, in its owner's color, stronger as the
 * timer runs down (8: barely visible, 2: clear). Where ranges overlap the soonest bomb wins.
 * Cells in `skip` (the pulsing next-round blast) are left to `drawDanger`.
 */
function drawBlastRange(g, frame, skip) {
  const best = new Map(); // cell -> [timer, owner]
  for (const bomb of frame.bombs) {
    if (bomb[3] <= 1) continue;
    for (const [x, y] of blastCells(frame, bomb)) {
      const key = y * GRID_W + x, seen = best.get(key);
      if (!skip.has(key) && (!seen || bomb[3] < seen[0])) best.set(key, [bomb[3], bomb[2]]);
    }
  }
  g.save();
  for (const [key, [timer, owner]] of best) {
    const x = key % GRID_W, y = Math.floor(key / GRID_W);
    g.globalAlpha = 0.06 + 0.14 * Math.max(0, 8 - timer) / 6;
    g.fillStyle = PLAYER_COLORS[owner];
    g.fillRect(x * CELL + 2, y * CELL + 2, CELL - 4, CELL - 4);
  }
  g.restore();
}

/** Flames over `cells` ([x, y] pairs): a glowing core per cell and beams between neighbours. */
function drawFlames(g, cells, p) {
  if (p >= 1 || !cells.length) return;
  const life = 1 - p, grow = 0.6 + 0.4 * Math.min(1, p * 4);
  const set = new Set(cells.map(([x, y]) => y * GRID_W + x));
  g.save();
  g.globalCompositeOperation = "lighter";
  for (const [x, y] of cells) {
    const cx = x * CELL + CELL / 2, cy = y * CELL + CELL / 2;
    const f = g.createRadialGradient(cx, cy, 2, cx, cy, CELL * 0.62 * grow);
    f.addColorStop(0, `rgba(255,250,220,${life})`);
    f.addColorStop(0.35, `rgba(255,190,70,${0.9 * life})`);
    f.addColorStop(0.75, `rgba(255,90,30,${0.55 * life})`);
    f.addColorStop(1, "rgba(160,30,10,0)");
    g.fillStyle = f; g.fillRect(x * CELL - 8, y * CELL - 8, CELL + 16, CELL + 16);
    // Beams to the right and down neighbours that also burn.
    for (const [dx, dy] of [[1, 0], [0, 1]]) {
      if (!set.has((y + dy) * GRID_W + x + dx)) continue;
      g.strokeStyle = `rgba(255,236,170,${0.8 * life})`; g.lineWidth = 10 * grow; g.lineCap = "round";
      g.beginPath(); g.moveTo(cx, cy); g.lineTo(cx + dx * CELL, cy + dy * CELL); g.stroke();
    }
  }
  g.restore();
}

/** Pseudo-random in [0, 1) from integers (stable across frames). */
function hash(a, b, c) {
  const s = Math.sin(a * 127.1 + b * 311.7 + c * 74.7) * 43758.5453;
  return s - Math.floor(s);
}

/** Crates destroyed between `prev` and `f` break into flying wooden shards. */
function drawDebris(g, prev, f, p) {
  if (p >= 1) return;
  const life = 1 - p;
  for (let y = 0; y < GRID_H; y++) for (let x = 0; x < GRID_W; x++) {
    if (!"#rb".includes(cellAt(prev, x, y)) || "#rb".includes(cellAt(f, x, y))) continue;
    for (let k = 0; k < 7; k++) {
      const ang = hash(x, y, k) * TAU, speed = 14 + hash(y, x, k) * 22;
      const sx = x * CELL + CELL / 2 + Math.cos(ang) * speed * p;
      const sy = y * CELL + CELL / 2 + Math.sin(ang) * speed * p + 18 * p * p;
      g.save();
      g.globalAlpha = life;
      g.translate(sx, sy); g.rotate(ang + p * 6 * (k % 2 ? 1 : -1));
      g.fillStyle = k % 3 ? "#c48a4e" : "#7c4c24";
      g.fillRect(-4, -2, 8 + hash(k, x, y) * 5, 4);
      g.restore();
    }
  }
}

/** Blast of `bomb` and of the bombs it sets off, for the bomb under the mouse, with a summary
 *  pill: when the chain goes off (its lowest timer), its bombs, and the crates and players hit. */
function drawChainHover(g, frame, bomb, names, t) {
  const { cells, bombs } = chainBlast(frame, [bomb]);
  const color = PLAYER_COLORS[bomb[2]];
  const a = 0.28 + 0.1 * Math.sin(t * TAU * 2);
  g.save();
  for (const [x, y] of cells) {
    g.globalAlpha = a; g.fillStyle = color; g.fillRect(x * CELL + 1, y * CELL + 1, CELL - 2, CELL - 2);
    g.globalAlpha = 0.9; g.strokeStyle = color; g.lineWidth = 2; g.strokeRect(x * CELL + 3, y * CELL + 3, CELL - 6, CELL - 6);
  }
  g.globalAlpha = 1; g.strokeStyle = "#fff"; g.lineWidth = 2; g.setLineDash([4, 3]);
  for (const [x, y] of bombs) { g.beginPath(); g.arc(x * CELL + CELL / 2, y * CELL + CELL / 2 + 4, 19, 0, TAU); g.stroke(); }
  g.restore();
  const hitSet = new Set(cells.map(([x, y]) => y * GRID_W + x));
  const crates = cells.filter(([x, y]) => "#rb".includes(cellAt(frame, x, y))).length;
  const victims = frame.players.map((pl, p) => pl[2] && hitSet.has(pl[1] * GRID_W + pl[0]) ? names[p] : null).filter(Boolean);
  const timer = Math.min(...bombs.map(b => b[3]));
  const parts = [`in ${timer}`, `${bombs.length} bomb${bombs.length > 1 ? "s" : ""}`, `${crates} crate${crates === 1 ? "" : "s"}`];
  if (victims.length) parts.push(`hits ${victims.join(", ")}`);
  drawPill(g, bomb[0] * CELL + CELL / 2, bomb[1] * CELL - 14, parts.join(" · "), color);
}

/** Text pill centred at `cx`, top at `y`, kept inside the board. */
function drawPill(g, cx, y, text, color) {
  g.save();
  g.font = "600 12px 'Segoe UI', system-ui";
  const w = g.measureText(text).width + 16, h = 20;
  const x = Math.min(Math.max(cx - w / 2, 2), GRID_W * CELL - w - 2);
  const top = Math.min(Math.max(y, 2), GRID_H * CELL - h - 2);
  g.fillStyle = "rgba(12,15,20,.92)"; roundRect(g, x, top, w, h, 10); g.fill();
  g.strokeStyle = color; g.lineWidth = 1.5; g.stroke();
  g.fillStyle = "#fff"; g.textAlign = "center"; g.textBaseline = "middle";
  g.fillText(text, x + w / 2, top + h / 2 + 0.5);
  g.restore();
}

/** Small camera shake right after an explosion: [dx, dy] in pixels. */
function shake(exploded, p) {
  if (!exploded || p >= 0.5) return [0, 0];
  const a = 3 * (1 - p * 2);
  return [Math.sin(p * 90) * a, Math.cos(p * 70) * a];
}
