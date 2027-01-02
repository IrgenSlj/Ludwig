// The names of the building's grid in 3D (design system, `GridOnDrawing`): the lines lie on the ground, and each name stands on a
// short stem at the near end of its line and faces the person. It is as large as the model is from there, between two sizes that are
// both less than on a drawing: here the model counts, and the names stand back (V607). A press on one chooses its line and a drag moves it, as on a drawing.

import { PICKED } from './blue.js';
import { GridNames, NARROW, ROWS, label, over, paint, sameLine, shifted, stands } from './gridnames.js';

/** A name's radius in the model, mm, and the least and the most of it, px: for a mouse, for a finger. Where it would be less than half the least it is left out. */
const LARGE = 450;
const BOUNDS = { mouse: [6, 10], finger: [7, 11] };
/** So far beside a line a press still takes it, px. */
const REACH = { mouse: 6, finger: 14 };
/** What is nearer to the eye than this is not seen (`w` of clip space). */
const NEAR = 1e-3;
/** The colours of a line that is chosen and of one the pointer is on, and how wide they are, px. */
const CHOSEN = { ink: PICKED, px: 2 };
const POINTED = { ink: [0.118, 0.125, 0.149, 1], px: 1.75 };

/** The radius of a name where a mm is so many px; 0 where it is left out. */
export function sized(px, finger = false) {
  const [least, most] = finger ? BOUNDS.finger : BOUNDS.mouse;
  const r = LARGE * px;
  return r < least / 2 ? 0 : Math.min(most, Math.max(least, r));
}

/** A point of the model in clip space, by the 16 numbers `m` in columns; one of the ground has no height. */
const clip = (m, [x, y, z = 0]) => [0, 1, 2, 3].map((i) => m[i] * x + m[i + 4] * y + m[i + 8] * z + m[i + 12]);

/** The part of the line `from` `to` that is seen in the box `[left, top, right, bottom]` of a view `w` by `h` px: its two ends, each
 * `at` on the screen, how `deep`, and how `far` from the eye; null where none is. */
export function crossed(m, from, to, [left, top, right, bottom], [w, h]) {
  const [a, b] = [clip(m, from), clip(m, to)];
  const [x0, x1, y0, y1] = [(2 * left) / w - 1, (2 * right) / w - 1, 1 - (2 * bottom) / h, 1 - (2 * top) / h];
  // Each side of the box, and the eye, as a sum that is less than none beyond it.
  const sides = [([, , , w]) => w - NEAR, ([x, , , w]) => x - x0 * w, ([x, , , w]) => x1 * w - x, ([, y, , w]) => y - y0 * w, ([, y, , w]) => y1 * w - y];
  let [low, high] = [0, 1];
  for (const side of sides) {
    const [p, q] = [side(a), side(b)];
    if (p < 0 && q < 0) return null;
    if (p < 0) low = Math.max(low, p / (p - q));
    if (q < 0) high = Math.min(high, p / (p - q));
  }
  if (low > high) return null;
  const at = (t) => {
    const [x, y, z, k] = a.map((n, i) => n + (b[i] - n) * t);
    return { at: [((x / k + 1) * w) / 2, ((1 - y / k) * h) / 2], deep: z / k, far: k };
  };
  return [at(low), at(high)];
}

/** The same of a line of the ground, the nearer end first. */
function lies(m, { from, to }, box, size) {
  const [one, two] = crossed(m, from, to, box, size) ?? [];
  if (!one) return null;
  // Seen from right above neither is nearer: the name is where the plan has it.
  return one.deep < two.deep - 1e-6 ? [one, two] : [two, one];
}

/** Its two ends on the screen, the nearer first. */
export const seen = (...of) => lies(...of)?.map((end) => end.at) ?? null;

/** Where the names stand in a view, on along the line where a key lies there, and higher where another name does: each with its `foot` on the ground, its middle `at` and its radius `r`. */
export function stood(ends, m, [w, h], taken = [], finger = false) {
  const [, most] = finger ? BOUNDS.finger : BOUNDS.mouse;
  const box = [most + 2, 4 * most, w - most - 2, h - 2];
  const wide = (Math.hypot(m[0], m[4], m[8]) * w) / 2; // a mm is so many px, by how far it is
  const out = [];
  for (const end of ends) {
    const [near, last] = lies(m, end, box, [w, h]) ?? [];
    const r = near ? sized(wide / near.far, finger) : 0;
    if (!r) continue;
    const [foot, far, step, stem] = [near.at, last.at, 2.5 * r, 1.2 * r];
    const long = Math.hypot(far[0] - foot[0], far[1] - foot[1]);
    const stand = () => {
      for (let along = 0; along <= long; along += step) {
        const [x, y] = [0, 1].map((i) => foot[i] + (long && ((far[i] - foot[i]) * along) / long));
        let key = false;
        for (let steps = 0; steps < ROWS && !key; steps++) {
          const at = [x, y - stem - r - steps * step];
          key = taken.some((b) => over(at, r, b));
          if (!key && !out.some((o) => Math.hypot(o.at[0] - at[0], o.at[1] - at[1]) < o.r + r + 1)) return { ...end, at, r, step, foot: [x, y], way: [0, 1], steps };
        }
        if (!key) break;
      }
      return null;
    };
    const name = stand();
    if (name) out.push(name);
  }
  return out;
}

/** The names in one view of 3D. */
export class Standing extends GridNames {
  /** Lays them for the view that sees by `m`, `[w, h]` px large, and draws them on `g`, whose corner is the view's. */
  stand(g, m, size) {
    this.shown = stood(this.ends, m, size, this.taken, this.finger);
    this.step();
    g.lineCap = 'round';
    for (const end of this.shown) {
      const is = this.picked(end);
      g.beginPath();
      g.moveTo(...end.foot);
      g.lineTo(...end.at);
      g.lineWidth = is ? 2 : 1;
      g.strokeStyle = is ? this.look.picked : this.look.ink;
      g.stroke();
    }
    if (this.shown.length) paint(g, this.shown, this);
    const lead = this.shift && this.shown.find(this.picked);
    if (!lead) return;
    g.textAlign = 'center';
    g.textBaseline = 'middle';
    g.font = `400 12px ${this.look.family}`;
    const words = shifted(this.shift, size[0] < NARROW);
    const wide = g.measureText(words).width + 24;
    const x = Math.max(8 + wide / 2, Math.min(size[0] - 8 - wide / 2, lead.foot[0]));
    label(g, words, [x, Math.min(size[1] - 22, lead.foot[1] + 22)], this.look, [wide, 28]);
  }

  /** The line whose name is there, or else that lies there, px of the view: `{ end, named }`. */
  under([x, y], finger, m, size) {
    const end = this.at([x, y]);
    if (end) return { end, named: true };
    const far = (end) => {
      const [a, b] = seen(m, end, [0, 0, ...size], size) ?? [];
      if (!a) return Infinity;
      const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
      const t = Math.max(0, Math.min(1, ((x - a[0]) * dx + (y - a[1]) * dy) / (dx * dx + dy * dy || 1)));
      return Math.hypot(a[0] + dx * t - x, a[1] + dy * t - y);
    };
    const met = this.ends.map((end) => [far(end), end]).filter(([d]) => d <= (finger ? REACH.finger : REACH.mouse)).sort((a, b) => a[0] - b[0])[0];
    return met ? { end: met[1], named: false } : null;
  }
}

export class GridSpace {
  /** `solids` are the views, `told(line)` hears which line the pointer is on, or null, `chooses()` whether a press chooses now. */
  constructor(canvas, solids, { told, chooses }) {
    Object.assign(this, { canvas, solids, told, chooses });
    this.g = canvas.getContext('2d');
    this.names = new Map(); // by the view's number
    this.now = { ends: [], shift: null, picked: () => false, taken: [], finger: false };
    this.over = [];
  }

  /** What the book has of the grid now, what is chosen of it, and which boxes of the window have keys. */
  set(now) {
    const none = !now.ends.length && !this.now.ends.length;
    this.now = now;
    if (!none) this.solids.again();
  }

  /** The line of the plan's row, or under the pointer, stands out. */
  lit(lines) {
    if (lines.length === this.over.length && lines.every((line, i) => sameLine(line, this.over[i]))) return;
    this.over = lines;
    this.solids.again();
  }

  /** The lines to paint on the ground (`Brush.view`): those chosen, and the one the pointer is on. */
  lines() {
    const { ends, picked } = this.now;
    const some = (is, look) => ({ ...look, ends: new Float32Array(ends.filter(is).flatMap(({ from, to }) => [...from, 0, ...to, 0])) });
    return [some((end) => stands(this.over, end) && !picked(end), POINTED), some(picked, CHOSEN)].filter((s) => s.ends.length);
  }

  /** The things that go along with a line on its way, `{ part, place, by }`, which are painted where they would stand. */
  went() {
    return this.now.shift?.went ?? [];
  }

  /** Draws the names of every view, after its solids, and the marks of the command in hand. */
  draw(views) {
    const { canvas, g, now } = this;
    const from = this.solids.canvas;
    const { marks } = this.solids.sight;
    if (!now.ends.length && !this.names.size && !marks.any && !this.marked) return;
    this.marked = marks.any;
    if (canvas.width !== from.width || canvas.height !== from.height) [canvas.width, canvas.height] = [from.width, from.height];
    g.setTransform(1, 0, 0, 1, 0, 0);
    g.clearRect(0, 0, canvas.width, canvas.height);
    if (!now.ends.length) this.names.clear();
    if (!now.ends.length && !marks.any) return;
    const dpr = from.width / from.clientWidth;
    for (const v of views) {
      const m = v.looks && this.solids.brush.seen(v);
      if (!m) continue;
      const [x, y, w, h] = v.box;
      if (now.ends.length && !this.names.has(v.n)) this.names.set(v.n, Object.assign(new Standing(), { next: () => this.solids.again() }));
      const names = this.names.get(v.n);
      if (names) Object.assign(names, now, { over: this.over, taken: now.taken.map((b) => [b[0] - x, b[1] - y, b[2] - x, b[3] - y]) });
      g.save();
      g.beginPath();
      g.rect(x * dpr, y * dpr, w * dpr, h * dpr);
      g.clip();
      g.setTransform(dpr, 0, 0, dpr, x * dpr, y * dpr);
      names?.stand(g, m, [w, h]);
      if (marks.any) marks.draw(g, m, [w, h]);
      g.restore();
    }
  }

  /** The line under the pointer in a view, which the pad is told of: by its name, or by the line itself where no solid lies over it. */
  hover(v, at, finger = false) {
    const names = this.chooses() && v?.looks && this.names.get(v.n);
    let met = names ? names.under(at, finger, this.solids.brush.seen(v), v.box.slice(2)) : null;
    if (met && !met.named && this.solids.pointed(v, at)) met = null;
    this.told(met?.end ?? null);
    return met;
  }

  /** The same for a press: with `drags`, whether a drag from there moves the line and nothing else. A finger moves only one that is chosen. */
  press(v, at, finger) {
    const met = this.hover(v, at, finger);
    if (!met) return null;
    if (met.named) this.hold(v, [met.end]);
    return { ...met, drags: this.now.picked(met.end) || (met.named && !finger) };
  }

  /** The names of these lines are pressed, until they are let go. */
  hold(v, lines) {
    const names = this.names.get(v.n);
    if (!names || lines.length + names.pressed.length === 0) return;
    names.pressed = lines;
    this.solids.again();
  }
}
