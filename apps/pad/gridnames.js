// The names of the building's grid on the screen (design system, `GridOnDrawing`): each in a circle at the end of its line, at
// one size whatever the zoom. Where the end is out of sight the name slides along its line to the edge of the view; where
// something lies there, or another name, it steps on along the line. Paper has names of its own, sized for the paper (crates/book/src/grid/shown.rs).

/** The sizes for a mouse and for a finger, px: the circle's radius, the letters, the way to the next row, how near two names come, and the first row from the top and from the left. */
const MOUSE = { radius: 13, letters: 13, step: 34, near: 27, top: 40, left: 40 };
const FINGER = { radius: 16, letters: 15, step: 36, near: 33, top: 26, left: 22 };
/** A finger takes a name from so far, px: 44 by 44. */
const TOUCH = 22;
/** The dashes of a line, px. */
const DASHES = [16, 4, 2, 4];
/** So many rows of names stand behind each other; one that fits in none is left out until there is room. */
const ROWS = 3;
/** The letters get smaller for a long name, to fit so much of the circle. */
const FITS = 1.6;

const on = ([a, b, c, d, e, f], [x, y]) => [a * x + c * y + e, b * x + d * y + f];

/** The part of the line from `p` on along the unit way `w` that lies in the box `[left, top, right, bottom]`, as two lengths; null where none does. */
function within(p, w, box) {
  let [low, high] = [-Infinity, Infinity];
  for (const i of [0, 1]) {
    const ends = [box[i] - p[i], box[i + 2] - p[i]];
    if (Math.abs(w[i]) < 1e-9) {
      if (ends[0] > 0 || ends[1] < 0) return null;
      continue;
    }
    const [a, b] = ends.map((x) => x / w[i]).sort((x, y) => x - y);
    [low, high] = [Math.max(low, a), Math.min(high, b)];
  }
  return low <= high ? [low, high] : null;
}

/** Whether a circle at `p` lies over the box. */
const over = ([x, y], r, [left, top, right, bottom]) => x + r > left && x - r < right && y + r > top && y - r < bottom;

/** Whether both are the same line of the same grid, or both none. */
export const sameLine = (a, b) => a?.key === b?.key && a?.grid === b?.grid;
const stands = (lines, end) => lines.some((line) => sameLine(line, end));

/**
 * Where the names stand: of `ends`, as the book tells them, each with its middle `at` on the screen. `m` turns places of the sheet
 * into px; `room` is the box `[left, top, right, bottom]` the drawing has, `taken` those of what lies over it, both in px.
 */
export function laid(ends, m, room, taken = [], finger = false) {
  const s = finger ? FINGER : MOUSE;
  const box = [room[0] + s.left, room[1] + s.top, room[2] - s.radius, room[3] - s.radius];
  const out = [];
  for (const end of ends) {
    const [from, to] = [on(m, end.from), on(m, end.to)];
    const long = Math.hypot(to[0] - from[0], to[1] - from[1]);
    if (!long) continue;
    const way = [(to[0] - from[0]) / long, (to[1] - from[1]) / long];
    const seen = within(from, way, box);
    if (!seen) continue;
    let far = Math.min(long + s.radius, seen[1]);
    for (let row = 0; row < ROWS && far >= Math.max(0, seen[0]); far -= s.step) {
      const at = [from[0] + way[0] * far, from[1] + way[1] * far];
      if (taken.some((b) => over(at, s.radius, b))) continue;
      if (out.some((o) => Math.hypot(o.at[0] - at[0], o.at[1] - at[1]) < s.near)) {
        row++;
        continue;
      }
      out.push({ ...end, at, a: from, b: to });
      break;
    }
  }
  return out;
}

/** The names of one drawing: what the book tells of them, and what lies over that drawing. */
export class GridNames {
  constructor() {
    const css = getComputedStyle(document.documentElement);
    const token = (name) => css.getPropertyValue(name).trim();
    this.look = { ink: token('--pad-ink'), ground: token('--pill'), over: token('--view-key-hover'), casing: token('--mark-casing'), picked: token('--pad-focus'), white: token('--mark-white') || '#fff', family: getComputedStyle(document.body).fontFamily };
    Object.assign(this, { ends: [], room: [0, 0, 0, 0], taken: [], finger: false, picked: () => false, shown: [], over: [] });
  }

  /** The line whose name is at this point of the canvas, px. */
  at([x, y]) {
    const { radius } = this.finger ? { radius: TOUCH } : MOUSE;
    const far = (end) => Math.hypot(end.at[0] - x, end.at[1] - y);
    return this.shown.filter((end) => far(end) <= radius).sort((a, b) => far(a) - far(b))[0] ?? null;
  }

  /** Lays them for the view and draws them over it. */
  draw(g, m, dpr) {
    this.shown = laid(this.ends, m, this.room, this.taken, this.finger);
    for (const end of this.ends) if (stands(this.over, end) && !this.picked(end)) heavier(g, on(m, end.from), on(m, end.to), dpr, this.look);
    if (this.shown.length) paint(g, this.shown, dpr, this);
  }
}

/** The line under the pointer, on a light casing. */
function heavier(g, from, to, dpr, { ink, casing }) {
  g.save();
  g.setTransform(dpr, 0, 0, dpr, 0, 0);
  g.beginPath();
  g.moveTo(...from);
  g.lineTo(...to);
  g.lineWidth = 5;
  g.strokeStyle = casing;
  g.stroke();
  g.setLineDash(DASHES);
  g.lineWidth = 1.75;
  g.strokeStyle = ink;
  g.stroke();
  g.restore();
}

function paint(g, names, dpr, { finger, picked, look, over }) {
  const { radius, letters } = finger ? FINGER : MOUSE;
  const { ink, ground, white, family } = look;
  g.save();
  g.setTransform(dpr, 0, 0, dpr, 0, 0);
  g.textAlign = 'center';
  g.textBaseline = 'middle';
  for (const end of names) {
    const [x, y] = end.at;
    const is = picked(end);
    const ring = (r) => (g.beginPath(), g.arc(x, y, r, 0, 2 * Math.PI));
    ring(radius - 0.625);
    g.fillStyle = is ? look.picked : stands(over, end) ? look.over : ground;
    g.fill();
    g.lineWidth = 1.25;
    g.strokeStyle = is ? look.picked : ink;
    g.stroke();
    if (is) {
      ring(radius - 2.6);
      g.strokeStyle = white;
      g.stroke();
    }
    g.fillStyle = is ? white : ink;
    g.font = `700 ${letters}px ${family}`;
    const k = (FITS * (radius - (is ? 2.6 : 0))) / g.measureText(end.name).width;
    if (k < 1) g.font = `700 ${letters * k}px ${family}`;
    g.fillText(end.name, x, y + 0.5);
    if (end.held) lock(g, x + radius + 3, y - radius - 3, look);
  }
  g.restore();
}

/** A small lock with its middle there, on a light ground. */
function lock(g, x, y, { ink, ground }) {
  g.fillStyle = ground;
  g.beginPath();
  g.roundRect(x - 8, y - 8, 16, 16, 3);
  g.fill();
  g.fillStyle = g.strokeStyle = ink;
  g.beginPath();
  g.roundRect(x - 5, y - 1, 10, 7, 1);
  g.fill();
  g.lineWidth = 1.75;
  g.beginPath();
  g.arc(x, y - 2.5, 2.75, Math.PI, 0);
  g.lineTo(x + 2.75, y);
  g.moveTo(x - 2.75, y - 2.5);
  g.lineTo(x - 2.75, y);
  g.stroke();
}
