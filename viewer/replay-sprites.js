// Procedural sprites for replay-viewer.html: every asset is drawn with canvas paths
// (original art, no image files). Static tiles are rendered once into offscreen canvases.
"use strict";

const CELL = 48;
const PLAYER_COLORS = ["#ff6b6b", "#4da3ff", "#43d38b", "#ffb547"];
const TAU = Math.PI * 2;

function offscreen(draw) {
  const dpr = window.devicePixelRatio || 1;
  const c = document.createElement("canvas");
  c.width = c.height = Math.round(CELL * dpr);
  const g = c.getContext("2d");
  g.scale(dpr, dpr);
  draw(g);
  return c;
}

function roundRect(g, x, y, w, h, r) {
  g.beginPath();
  g.moveTo(x + r, y);
  g.arcTo(x + w, y, x + w, y + h, r); g.arcTo(x + w, y + h, x, y + h, r);
  g.arcTo(x, y + h, x, y, r); g.arcTo(x, y, x + w, y, r);
  g.closePath();
}

function bolt(g, cx, cy, s, color) {
  g.fillStyle = color;
  g.beginPath();
  g.moveTo(cx + 0.15 * s, cy - 0.5 * s); g.lineTo(cx - 0.3 * s, cy + 0.08 * s); g.lineTo(cx - 0.02 * s, cy + 0.08 * s);
  g.lineTo(cx - 0.15 * s, cy + 0.5 * s); g.lineTo(cx + 0.3 * s, cy - 0.1 * s); g.lineTo(cx + 0.02 * s, cy - 0.1 * s);
  g.closePath(); g.fill();
}

/** Bomb body: dark sphere with a highlight, cap, fuse and optional owner ring. */
function bombShape(g, cx, cy, r, ring) {
  g.strokeStyle = "#a07a45"; g.lineWidth = Math.max(1.5, r * 0.16); g.lineCap = "round";
  g.beginPath(); g.moveTo(cx + r * 0.45, cy - r * 0.8); g.quadraticCurveTo(cx + r * 0.95, cy - r * 1.35, cx + r * 1.2, cy - r * 1.1); g.stroke();
  const body = g.createRadialGradient(cx - r * 0.4, cy - r * 0.45, r * 0.08, cx, cy, r);
  body.addColorStop(0, "#7a8496"); body.addColorStop(0.35, "#2d333d"); body.addColorStop(1, "#0b0d11");
  g.fillStyle = body; g.beginPath(); g.arc(cx, cy, r, 0, TAU); g.fill();
  g.fillStyle = "#3b4250"; roundRect(g, cx + r * 0.2, cy - r * 0.98, r * 0.55, r * 0.35, 2); g.fill();
  if (ring) { g.strokeStyle = ring; g.lineWidth = Math.max(2, r * 0.2); g.beginPath(); g.arc(cx, cy, r, 0, TAU); g.stroke(); }
}

function floorTile(base, speck) {
  return offscreen(g => {
    g.fillStyle = base; g.fillRect(0, 0, CELL, CELL);
    const shade = g.createLinearGradient(0, 0, CELL, CELL);
    shade.addColorStop(0, "rgba(255,255,255,.035)"); shade.addColorStop(1, "rgba(0,0,0,.08)");
    g.fillStyle = shade; g.fillRect(0, 0, CELL, CELL);
    g.strokeStyle = "rgba(0,0,0,.25)"; g.lineWidth = 1; g.strokeRect(0.5, 0.5, CELL - 1, CELL - 1);
    g.fillStyle = speck;
    for (const [x, y] of [[9, 12], [31, 8], [20, 33], [38, 36], [12, 40], [40, 20]]) g.fillRect(x, y, 2, 2);
  });
}

const TILES = {
  floorA: floorTile("#2b333e", "rgba(0,0,0,.18)"),
  floorB: floorTile("#28303a", "rgba(255,255,255,.035)"),
  wall: offscreen(g => {
    g.fillStyle = "#4a5361"; roundRect(g, 1, 4, CELL - 2, CELL - 5, 7); g.fill();               // front face
    const top = g.createLinearGradient(0, 1, 0, CELL - 10);
    top.addColorStop(0, "#9aa5b4"); top.addColorStop(1, "#6b7685");
    g.fillStyle = top; roundRect(g, 1, 1, CELL - 2, CELL - 10, 7); g.fill();                     // top face
    g.fillStyle = "rgba(255,255,255,.18)"; roundRect(g, 5, 4, CELL - 10, 4, 2); g.fill();
    g.strokeStyle = "rgba(0,0,0,.18)"; g.lineWidth = 1.5;
    g.beginPath(); g.moveTo(CELL / 2, 9); g.lineTo(CELL / 2, CELL - 14); g.moveTo(8, 21); g.lineTo(CELL - 8, 21); g.stroke();
    g.fillStyle = "#c3ccd8";
    for (const [x, y] of [[8, 9], [CELL - 8, 9], [8, CELL - 15], [CELL - 8, CELL - 15]]) { g.beginPath(); g.arc(x, y, 1.6, 0, TAU); g.fill(); }
  }),
  box: offscreen(g => {
    const wood = g.createLinearGradient(0, 4, 0, CELL - 4);
    wood.addColorStop(0, "#d29a5c"); wood.addColorStop(1, "#a86f39");
    g.fillStyle = wood; roundRect(g, 4, 4, CELL - 8, CELL - 8, 5); g.fill();
    g.strokeStyle = "#6e4320"; g.lineWidth = 3; roundRect(g, 5.5, 5.5, CELL - 11, CELL - 11, 4); g.stroke();
    g.lineWidth = 1.5; g.strokeStyle = "rgba(110,67,32,.6)";
    for (const y of [16, 24, 32]) { g.beginPath(); g.moveTo(8, y); g.lineTo(CELL - 8, y); g.stroke(); }
    g.lineWidth = 4; g.strokeStyle = "#7c4c24"; g.beginPath(); g.moveTo(9, CELL - 9); g.lineTo(CELL - 9, 9); g.stroke();
    g.fillStyle = "rgba(255,255,255,.22)"; roundRect(g, 8, 7, CELL - 16, 3, 1.5); g.fill();
    g.fillStyle = "#4a2f17";
    for (const [x, y] of [[9, 9], [CELL - 9, 9], [9, CELL - 9], [CELL - 9, CELL - 9]]) { g.beginPath(); g.arc(x, y, 1.5, 0, TAU); g.fill(); }
  }),
};

/** Item badge on a crate (`r` range, `b` bomb) or loose item on the floor (`1`, `2`), bobbing by `t`. */
function drawItem(g, x, y, kind, onBox, t) {
  const range = kind === "r" || kind === "1";
  const r = onBox ? 8 : 11;
  const cx = x + CELL / 2 + (onBox ? CELL / 2 - 11 : 0);
  const cy = y + CELL / 2 - (onBox ? CELL / 2 - 11 : 0) + (onBox ? 0 : Math.sin(t * TAU + x * 0.1) * 2);
  if (!onBox) {
    g.fillStyle = "rgba(0,0,0,.25)"; g.beginPath(); g.ellipse(x + CELL / 2, y + CELL / 2 + 14, 9, 3, 0, 0, TAU); g.fill();
    g.fillStyle = range ? "rgba(168,120,255,.25)" : "rgba(255,200,80,.25)";
    g.beginPath(); g.arc(cx, cy, r + 5, 0, TAU); g.fill();
  }
  const glow = g.createRadialGradient(cx - r * 0.3, cy - r * 0.3, 1, cx, cy, r);
  glow.addColorStop(0, range ? "#f1e4ff" : "#fff6cf"); glow.addColorStop(1, range ? "#8b5cf6" : "#e7a400");
  g.fillStyle = glow; g.beginPath(); g.arc(cx, cy, r, 0, TAU); g.fill();
  if (range) bolt(g, cx, cy, r * 1.4, "#3b1a78");
  else bombShape(g, cx - 1, cy + 1, r * 0.45, null);
}

/** A bomb with its timer; `t` (seconds) drives the fuse spark and the pulse at timer 1. */
function drawBomb(g, x, y, owner, timer, t) {
  const grow = timer === 1 ? 1 + 0.1 * Math.sin(t * TAU * 3) : 1;
  const cx = x + CELL / 2, cy = y + CELL / 2 + 4, r = 13 * grow;
  g.fillStyle = "rgba(0,0,0,.35)"; g.beginPath(); g.ellipse(cx, cy + r * 0.95, r * 0.9, 3.5, 0, 0, TAU); g.fill();
  if (timer === 1) {
    const halo = g.createRadialGradient(cx, cy, r * 0.6, cx, cy, r * 2);
    halo.addColorStop(0, "rgba(255,90,40,.45)"); halo.addColorStop(1, "rgba(255,90,40,0)");
    g.fillStyle = halo; g.beginPath(); g.arc(cx, cy, r * 2, 0, TAU); g.fill();
  }
  bombShape(g, cx, cy, r, PLAYER_COLORS[owner]);
  const flick = 0.6 + 0.4 * Math.abs(Math.sin(t * 23 + x));
  const sx = cx + r * 1.2, sy = cy - r * 1.1;
  const spark = g.createRadialGradient(sx, sy, 0, sx, sy, 6 * flick + (timer === 1 ? 3 : 0));
  spark.addColorStop(0, "#fffbe0"); spark.addColorStop(0.4, "#ffc63d"); spark.addColorStop(1, "rgba(255,120,30,0)");
  g.fillStyle = spark; g.beginPath(); g.arc(sx, sy, 9, 0, TAU); g.fill();
  g.fillStyle = "#fff"; g.font = "700 13px 'Segoe UI', system-ui"; g.textAlign = "center"; g.textBaseline = "middle";
  g.fillText(String(timer), cx, cy + 1);
}

/** Name tag centred above the robot drawn at (px, py), text in the player's color, then a small
 *  bomb and the number of bombs it can place now (`bombs`, omitted when null; red at 0). Kept
 *  inside the board: on the top row the tag goes below the robot. Long names are shortened. */
function drawNameTag(g, px, py, p, name, alpha, bombs = null) {
  const text = name.length > 12 ? name.slice(0, 11) + "…" : name;
  g.save();
  g.globalAlpha = alpha;
  g.font = "600 11px 'Segoe UI', system-ui";
  const textW = g.measureText(text).width;
  const count = bombs == null ? "" : String(bombs);
  const extra = bombs == null ? 0 : 16 + g.measureText(count).width;
  const w = textW + 12 + extra, h = 16;
  const x = Math.min(Math.max(px + CELL / 2 - w / 2, 2), GRID_W * CELL - w - 2);
  const y = py - 12 < 2 ? py + CELL - 2 : py - 12;
  g.fillStyle = "rgba(12,15,20,.82)"; roundRect(g, x, y, w, h, 8); g.fill();
  g.strokeStyle = PLAYER_COLORS[p]; g.lineWidth = 1.2; g.stroke();
  g.fillStyle = PLAYER_COLORS[p]; g.textAlign = "left"; g.textBaseline = "middle";
  g.fillText(text, x + 6, y + h / 2 + 0.5);
  if (bombs != null) {
    const bx = x + 6 + textW + 8;
    bombShape(g, bx, y + h / 2 + 0.5, 4.2, null);
    g.fillStyle = bombs > 0 ? "#e8ecf1" : "#ff6b6b";
    g.fillText(count, bx + 6, y + h / 2 + 0.5);
  }
  g.restore();
}

/** A player: rounded robot in its color, eyes looking in `dir`, bobbing by `bob` pixels. */
function drawPlayer(g, px, py, p, isMe, dir, bob) {
  const cx = px + CELL / 2, cy = py + CELL / 2 - bob, col = PLAYER_COLORS[p];
  g.fillStyle = "rgba(0,0,0,.35)"; g.beginPath(); g.ellipse(cx, py + CELL / 2 + 16, 12 - bob, 4, 0, 0, TAU); g.fill();
  if (isMe) {
    g.strokeStyle = "rgba(255,255,255,.55)"; g.lineWidth = 2; g.setLineDash([4, 3]);
    g.beginPath(); g.ellipse(cx, py + CELL / 2 + 16, 17, 6, 0, 0, TAU); g.stroke(); g.setLineDash([]);
  }
  g.strokeStyle = col; g.lineWidth = 2;
  g.beginPath(); g.moveTo(cx, cy - 13); g.lineTo(cx, cy - 19); g.stroke();
  g.fillStyle = "#fff"; g.beginPath(); g.arc(cx, cy - 20, 3.2, 0, TAU); g.fill();
  g.fillStyle = col; g.beginPath(); g.arc(cx, cy - 20, 2.2, 0, TAU); g.fill();
  const body = g.createLinearGradient(cx - 13, cy - 14, cx + 13, cy + 14);
  body.addColorStop(0, col); body.addColorStop(1, "#1a1e26");
  g.fillStyle = body; roundRect(g, cx - 13, cy - 13, 26, 27, 9); g.fill();
  g.fillStyle = "rgba(255,255,255,.25)"; roundRect(g, cx - 9, cy - 11, 12, 3, 1.5); g.fill();
  g.fillStyle = "#11151b"; roundRect(g, cx - 10, cy - 7, 20, 11, 5); g.fill();
  const [dx, dy] = dir;
  g.fillStyle = col;
  for (const ex of [-5, 5]) { g.beginPath(); g.arc(cx + ex + dx * 2, cy - 1.5 + dy * 2, 2.6, 0, TAU); g.fill(); }
  g.fillStyle = "rgba(0,0,0,.55)"; g.font = "700 9px 'Segoe UI', system-ui"; g.textAlign = "center"; g.textBaseline = "middle";
  g.fillText(String(p), cx, cy + 9);
}
