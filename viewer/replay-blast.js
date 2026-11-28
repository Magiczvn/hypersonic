// Explosion rules for replay-viewer.html (Hypersonic): a blast spreads `range - 1` cells
// in each direction from the bomb, stops before a wall, and stops on (hitting) the first
// box, item or other bomb. A bomb in a blast goes off in the same round (chain).
"use strict";

const GRID_W = 13, GRID_H = 11;
const DIRS = [[1, 0], [-1, 0], [0, 1], [0, -1]];

function cellAt(frame, x, y) { return frame.cells[y * GRID_W + x]; }

/** Cells hit by `bomb` ([x, y, owner, timer, range]) in `frame`, as [x, y] pairs. */
function blastCells(frame, bomb) {
  const [bx, by, , , range] = bomb;
  const bombAt = new Set(frame.bombs.map(([x, y]) => y * GRID_W + x));
  const cells = [[bx, by]];
  for (const [dx, dy] of DIRS) {
    for (let k = 1; k < range; k++) {
      const x = bx + dx * k, y = by + dy * k;
      if (x < 0 || y < 0 || x >= GRID_W || y >= GRID_H || cellAt(frame, x, y) === "X") break;
      cells.push([x, y]);
      if (cellAt(frame, x, y) !== "." || bombAt.has(y * GRID_W + x)) break;
    }
  }
  return cells;
}

/** Blast of `start` bombs and of every bomb they set off: { cells: [x, y][], bombs: bomb[] }. */
function chainBlast(frame, start) {
  const pending = [...start];
  const fired = new Set(pending.map(([x, y]) => y * GRID_W + x));
  const bombs = [...start];
  const hit = new Map(); // key -> [x, y]
  while (pending.length) {
    for (const [x, y] of blastCells(frame, pending.pop())) {
      const key = y * GRID_W + x;
      hit.set(key, [x, y]);
      const chained = frame.bombs.find(b => b[0] === x && b[1] === y);
      if (chained && !fired.has(key)) { fired.add(key); pending.push(chained); bombs.push(chained); }
    }
  }
  return { cells: [...hit.values()], bombs };
}

/** Cells hit at the start of the next round: bombs at timer 1 and every bomb they chain. */
function explodingCells(frame) {
  return chainBlast(frame, frame.bombs.filter(b => b[3] === 1)).cells;
}
