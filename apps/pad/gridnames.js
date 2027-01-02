// The names of the building's grid on the screen (design system, `GridOnDrawing`): each in a strong circle at the end of its line, at
// one size whatever the zoom; in 3D they are smaller and go by the model (gridspace.js). Where the end is out of sight the name slides along its line to the edge of the view; where
// something lies there, or another name, it steps on along the line. Paper has names of its own, sized for the paper (crates/book/src/grid/shown.rs).

/** The sizes for a mouse and for a finger, px: the circle's radius, the letters, the way to the next row, how near two names come, and the first row from the top and from the left. */
export const MOUSE = { radius: 13, letters: 13, step: 34, near: 27, top: 40, left: 40 };
export const FINGER = { radius: 16, letters: 15, step: 36, near: 33, top: 26, left: 22 };
/** A finger takes a name from so far, px: 44 by 44. */
const TOUCH = 22;
/** The dashes of a line, px. */
const DASHES = [16, 4, 2, 4];
/** So many rows of names stand behind each other; one that fits in none is left out until there is room. */
export const ROWS = 3;
/** A drawing less wide than this has the short words, px. */
export const NARROW = 600;
/** How wide the circle's line is on a drawing, and in 3D, where a name brings its own radius, px. */
const RING = [1.75, 1];
/** The letters get smaller for a long name, to fit so much of the circle. */
const FITS = 1.6;

/** So long a name takes to its next row, ms, and how it goes there. */
const STEP = 120;
const EASE = (t) => 1 - (1 - Math.min(1, t)) ** 3;
const STILL = globalThis.matchMedia?.('(prefers-reduced-motion: reduce)');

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

/** A length as it is read: `8 200`, in mm, with a sign where it says which way. */
export const read = (mm, sign = '') => sign + String(Math.round(Math.abs(mm))).replace(/\B(?=(\d{3})+$)/g, '\u202f');

/** The words on a line that is moved: how far, and what goes along; the short ones where there is little room. */
export function shifted({ by, along }, short = false) {
  const far = read(by, Math.round(by) ? (by > 0 ? '+' : '\u2212') : '');
  const rest = along[0] + along[1] ? 'other' : 'thing';
  const things = ['post', 'wall', rest].map((name, i) => along[i] && `${along[i]} ${name}${along[i] > 1 ? 's' : ''}`).filter(Boolean).join(', ');
  const go = along.reduce((a, b) => a + b) > 1 ? 'go' : 'goes';
  return things ? `${far} · ${things}${short ? '' : ` ${go} along`}` : far;
}

/** Whether a circle at `p` lies over the box. */
export const over = ([x, y], r, [left, top, right, bottom]) => x + r > left && x - r < right && y + r > top && y - r < bottom;

/** Whether both are the same line of the same grid, or both none. */
export const sameLine = (a, b) => a?.key === b?.key && a?.grid === b?.grid;
export const stands = (lines, end) => lines.some((line) => sameLine(line, end));

/** Each line that the drawing shows, with its ends in px: one that lies at the same place on several plans is one. */
function once(ends, m) {
  const all = [];
  const near = (p, q) => Math.hypot(p[0] - q[0], p[1] - q[1]) < 1;
  for (const end of ends) {
    const [from, to] = [on(m, end.from), on(m, end.to)];
    if (!all.some(([o, a, b]) => sameLine(o, end) && near(a, from) && near(b, to))) all.push([end, from, to]);
  }
  return all;
}

/**
 * Where the names stand: of `ends`, as the book tells them, each with its middle `at` on the screen. `m` turns places of the sheet
 * into px; `room` is the box `[left, top, right, bottom]` the drawing has, `taken` those of what lies over it, both in px.
 */
export function laid(ends, m, room, taken = [], finger = false) {
  const s = finger ? FINGER : MOUSE;
  const box = [room[0] + s.left, room[1] + s.top, room[2] - s.radius, room[3] - s.radius];
  const out = [];
  for (const [end, from, to] of once(ends, m)) {
    const long = Math.hypot(to[0] - from[0], to[1] - from[1]);
    if (!long) continue;
    const way = [(to[0] - from[0]) / long, (to[1] - from[1]) / long];
    const seen = within(from, way, box);
    if (!seen) continue;
    let far = Math.min(long + s.radius, seen[1]);
    const first = far;
    for (let row = 0; row < ROWS && far >= Math.max(0, seen[0]); far -= s.step) {
      const at = [from[0] + way[0] * far, from[1] + way[1] * far];
      if (taken.some((b) => over(at, s.radius, b))) continue;
      if (out.some((o) => Math.hypot(o.at[0] - at[0], o.at[1] - at[1]) < s.near)) {
        row++;
        continue;
      }
      out.push({ ...end, at, way, steps: Math.round((first - far) / s.step), a: from, b: to });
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
    this.look = { ink: token('--pad-ink'), ground: token('--pill'), over: token('--view-key-hover'), casing: token('--mark-casing'), picked: token('--pad-focus'), white: token('--mark-white') || '#fff', pill: [token('--pill-ground'), token('--pill-line')], family: getComputedStyle(document.body).fontFamily };
    Object.assign(this, { ends: [], room: [0, 0, 0, 0], taken: [], finger: false, picked: () => false, shown: [], over: [], pressed: [], shift: null, steps: new Map(), next: () => {} });
  }

  /** The line whose name is at this point of the canvas, px. */
  at([x, y]) {
    const { radius } = this.finger ? { radius: TOUCH } : MOUSE;
    const far = (end) => Math.hypot(end.at[0] - x, end.at[1] - y);
    return this.shown.filter((end) => far(end) <= radius).sort((a, b) => far(a) - far(b))[0] ?? null;
  }

  /** A name whose place along its line has changed goes there in `STEP`; one that slides with the view is where it is at once. */
  step() {
    const now = performance.now();
    const was = this.steps;
    this.steps = new Map();
    let goes = false;
    for (const end of this.shown) {
      let id = `${end.grid} ${end.key}`;
      while (this.steps.has(id)) id += ' again'; // on a plan that lies elsewhere
      let { steps = end.steps, off = 0, from = 0 } = was.get(id) ?? {};
      const left = off * (1 - EASE((now - from) / STEP));
      if (steps !== end.steps) [off, from] = [STILL.matches ? 0 : left + (end.steps - steps) * (end.step ?? (this.finger ? FINGER : MOUSE).step), now];
      else if (now - from >= STEP) off = 0;
      const rest = off * (1 - EASE((now - from) / STEP));
      end.at = [end.at[0] + end.way[0] * rest, end.at[1] + end.way[1] * rest];
      goes ||= off !== 0;
      this.steps.set(id, { steps: end.steps, off, from });
    }
    if (goes) this.next();
  }

  /** Lays them for the view and draws them over it. */
  draw(g, m, dpr) {
    this.shown = laid(this.ends, m, this.room, this.taken, this.finger);
    this.step();
    const heavy = this.ends.filter((end) => stands(this.over, end) && !this.picked(end));
    for (const [, from, to] of once(heavy, m)) heavier(g, from, to, dpr, this.look);
    if (this.shift) moving(g, this, m, dpr);
    if (!this.shown.length) return;
    g.setTransform(dpr, 0, 0, dpr, 0, 0);
    paint(g, this.shown, this);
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

/** The lines on their way to another place, how far the ones beside them are, and what goes along. */
function moving(g, { ends, shown, picked, shift, look, room, taken }, m, dpr) {
  const mine = ends.filter(picked);
  if (!mine.length) return;
  g.save();
  g.setTransform(dpr, 0, 0, dpr, 0, 0);
  g.beginPath();
  for (const end of mine) {
    g.moveTo(...on(m, end.from));
    g.lineTo(...on(m, end.to));
  }
  for (const [width, colour] of [[5, look.casing], [2, look.picked]]) {
    g.lineWidth = width;
    g.strokeStyle = colour;
    g.stroke();
  }
  g.textAlign = 'center';
  g.textBaseline = 'middle';
  g.font = `400 12px ${look.family}`;
  // Between the names, where both stand and there is room.
  shift.beside.forEach((beside, i) => {
    const own = shown.filter(picked).at(i ? -1 : 0);
    const other = beside && shown.find((end) => end.key === beside[0] && end.grid === mine[0].grid);
    if (!own || !other) return;
    const [a, b] = [on(m, own.from), on(m, own.to)];
    const long = Math.hypot(b[0] - a[0], b[1] - a[1]);
    const square = [(a[1] - b[1]) / long, (b[0] - a[0]) / long];
    const off = (other.at[0] - own.at[0]) * square[0] + (other.at[1] - own.at[1]) * square[1];
    const words = read(beside[1]);
    if (Math.abs(off) < 2 * MOUSE.radius + 12 + (Math.abs(square[0]) > 0.5 ? g.measureText(words).width : 14)) return;
    label(g, words, [own.at[0] + (square[0] * off) / 2, own.at[1] + (square[1] * off) / 2], look);
  });
  // At the foot of the line, beside it; on along the line where a key lies there.
  const [from, to] = [on(m, mine[0].from), on(m, mine[0].to)];
  const long = Math.hypot(to[0] - from[0], to[1] - from[1]);
  const way = [(to[0] - from[0]) / long, (to[1] - from[1]) / long];
  const seen = within(from, way, room);
  if (seen) {
    const words = shifted(shift, room[2] - room[0] < NARROW);
    const [w, h] = [g.measureText(words).width + 24, 28];
    const flat = Math.abs(way[0]) > 0.7;
    for (let far = Math.max(0, seen[0]) + (flat ? 0 : h); far < Math.min(long, seen[1]); far += h) {
      const [x, y] = [from[0] + way[0] * far, from[1] + way[1] * far];
      const at = flat ? [x - w / 2, y - h / 2 - 8] : [x - w / 2 - 10, y];
      if (at[0] - w / 2 < room[0] + 8) at[0] = flat ? room[0] + 8 + w / 2 : x + w / 2 + 10;
      at[0] = Math.min(at[0], room[2] - 8 - w / 2);
      at[1] = Math.min(Math.max(at[1], room[1] + 8 + h / 2), room[3] - 8 - h / 2);
      const under = ([left, top, right, bottom]) => at[0] + w / 2 > left && at[0] - w / 2 < right && at[1] + h / 2 > top && at[1] - h / 2 < bottom;
      if (taken.some(under)) continue;
      label(g, words, at, look, [w, h]);
      break;
    }
  }
  g.restore();
}

/** Words on the ground of a pill; with its size, in its edge too. */
export function label(g, words, [x, y], { ink, pill }, size) {
  const [w, h] = size ?? [g.measureText(words).width + 8, 18];
  g.beginPath();
  g.roundRect(x - w / 2, y - h / 2, w, h, h / 2);
  g.fillStyle = pill[0];
  g.fill();
  if (size) {
    g.lineWidth = 1;
    g.strokeStyle = pill[1];
    g.stroke();
  }
  g.fillStyle = ink;
  g.fillText(words, x, y + 0.5);
}

/** The names, each at its place `at`. */
export function paint(g, names, { finger, picked, look, over, pressed }) {
  const size = finger ? FINGER : MOUSE;
  const { ink, ground, white, family } = look;
  g.save();
  g.textAlign = 'center';
  g.textBaseline = 'middle';
  for (const end of names) {
    const [x, y] = end.at;
    const [radius, letters, line] = end.r ? [end.r, 1.1 * end.r, RING[1]] : [size.radius, size.letters, RING[0]];
    const is = picked(end);
    const ring = (r) => (g.beginPath(), g.arc(x, y, r, 0, 2 * Math.PI));
    const down = !is && stands(pressed, end);
    const edge = down ? 2 * line : line;
    ring(radius - edge / 2);
    g.fillStyle = is ? look.picked : stands(over, end) && !down ? look.over : ground;
    g.fill();
    g.lineWidth = edge;
    g.strokeStyle = is ? look.picked : ink;
    g.stroke();
    if (is) {
      ring(radius - 2 * line);
      g.lineWidth = Math.min(line, 1.25);
      g.strokeStyle = white;
      g.stroke();
    }
    g.fillStyle = is ? white : ink;
    g.font = `700 ${letters}px ${family}`;
    const k = (FITS * (radius - (is ? 2 * line : 0))) / g.measureText(end.name).width;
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
