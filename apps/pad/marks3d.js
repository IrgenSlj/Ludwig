// The marks that a command puts on the model (design system, `ModelMarks`): what will be caught, from where, to where, how far and
// along which axis. They are the signs of a drawing, as large on the screen at every zoom, each on a light casing so that it
// reads on a blue part and on a dark face. The session says where they are (`tool/space.rs`), the 3D module what is caught.

import { crossed } from './gridspace.js';
import { label, read } from './gridnames.js';
import { icon } from './icons.js';

/** Dashes of what was there and of the line of a locked axis, px. */
const WAS = [5, 4];
const AXIS = [16, 4, 2, 4];
/** What lies so far outside the view is still drawn, so that no mark ends at its edge, px. */
const SPARE = 20;
/** How wide a point of what is picked is, and how near two would touch, px. */
const [WIDE, APART] = [6, 9];
/** A locked axis runs so far each way, mm. */
const FAR = 1e7;
/** A mark comes in so long and goes in so long, ms. */
const [COMES, GOES] = [80, 120];
const STILL = globalThis.matchMedia?.('(prefers-reduced-motion: reduce)');
const NAMES = { corner: 'Corner', middle: 'Middle', centre: 'Centre', edge: 'Edge' };

export class Marks {
  /** `next()` has the views drawn again. */
  constructor(next) {
    this.next = next;
    this.space = null; // what the tool shows, as `tool/space.rs` writes it
    this.points = []; // those of the one thing that is picked
    this.caught = null; // `{ caught, at, edge }`, as `solid_sight` tells it
    this.leaves = null; // the one before, on its way out
    this.since = 0;
  }

  get any() {
    return Boolean(this.space || this.points.length || this.caught || this.leaves);
  }

  /** What is under the pointer now, or nothing. */
  catches(now) {
    const same = (a, b) => a?.caught === b?.caught && String(a?.edge ?? a?.at) === String(b?.edge ?? b?.at);
    if (!same(now, this.caught)) [this.leaves, this.since] = [this.caught, performance.now()];
    this.caught = now;
  }

  /** The solids that go, `{ part, place, by }`, painted where they would stand; with `copy` they stay as well. */
  went() {
    return this.space?.went.map((w) => (this.space.copies ? { ...w, copy: true } : w)) ?? [];
  }

  /** How far it goes, with the axis it is locked on; nothing where no length is meant. */
  get far() {
    const { far, by } = this.space ?? {};
    return far ? `${by ? `${by} · ` : ''}${read(far)}` : '';
  }

  tokens() {
    const css = getComputedStyle(document.documentElement);
    const token = (name) => css.getPropertyValue(name).trim();
    this.look ??= { line: token('--pad-focus'), ink: token('--pad-ink'), casing: token('--mark-casing'), pill: [token('--pill-ground'), token('--pill-line')], family: getComputedStyle(document.body).fontFamily };
    return this.look;
  }

  /** Draws them on `g`, whose corner is that of a view `size` px large which sees by `m`. */
  draw(g, m, size) {
    const { space, look = this.tokens() } = this;
    const box = [-SPARE, -SPARE, size[0] + SPARE, size[1] + SPARE];
    const run = (points) => {
      let last = null;
      for (let i = 1; i < points.length; i++) {
        const [a, b] = crossed(m, points[i - 1], points[i], box, size) ?? [];
        if (!a) continue;
        if (String(last) !== String(a.at)) g.moveTo(...a.at);
        g.lineTo(...b.at);
        last = b.at;
      }
    };
    const inked = (path, ink, wide, casing = 1.25, dashes = []) => {
      g.beginPath();
      path();
      g.setLineDash([]);
      for (const [colour, width] of [[look.casing, wide + 2 * casing], [ink, wide]]) {
        g.strokeStyle = colour;
        g.lineWidth = width;
        g.stroke();
        g.setLineDash(dashes);
      }
      g.setLineDash([]);
    };
    const point = (p) => crossed(m, p, p, box, size)?.[0].at;
    g.save();
    g.lineJoin = 'round';
    g.textBaseline = 'middle';
    g.textAlign = 'center';
    if (space?.was.length) inked(() => chained(space.was).forEach(run), look.line, 1.25, 1, WAS);
    if (space?.edges.length) inked(() => chained(space.edges).forEach(run), look.line, 1.75, 1);
    for (const at of clear(this.points.map(point).filter(Boolean))) {
      inked(() => square(g, at, WIDE / 2), look.line, 1);
      g.fillStyle = look.line;
      g.fill();
    }
    for (const pick of space?.picks ?? []) {
      const at = point(pick);
      if (at) inked(() => square(g, at), look.line, 1.75, 1.5);
    }
    if (space?.way) inked(() => run([-FAR, 0, FAR].map((n) => space.at.map((x, i) => x + space.way[i] * n))), look.ink, 1.1, 1, AXIS);
    if (space?.run) {
      const [from, to] = space.run;
      inked(() => run([from, to]), look.line, 1.75);
      const [a, b] = [point(from), point(to)];
      const ring = ([x, y], r) => (g.moveTo(x + r, y), g.arc(x, y, r, 0, 2 * Math.PI));
      if (a) {
        inked(() => ring(a, 5), look.line, 1.75, 1.5);
        g.beginPath();
        ring(a, 1.75);
        g.fillStyle = look.line;
        g.fill();
      }
      if (b && space.way && !this.caught) inked(() => square(g, b), look.line, 1.75, 1.5);
      const seen = crossed(m, from, to, [0, 0, ...size], size);
      if (seen && this.far) this.length(g, seen.map((s) => s.at), size);
    }
    this.catching(g, { run, inked, point }, size);
    g.restore();
  }

  /** How far it goes, in a pill under the middle of the line, with the axis it is locked on. */
  length(g, [[ax, ay], [bx, by]], [w, h]) {
    const { look, space, far } = this;
    g.font = `700 12.5px ${look.family}`;
    const lock = space.by ? 16 : 0;
    const wide = g.measureText(far).width + lock + 18;
    const long = Math.hypot(bx - ax, by - ay) || 1;
    // Square to the line, on the side that is lower on the screen.
    const [nx, ny] = [(by - ay) / long, (ax - bx) / long].map((n, _, [, down]) => (down < 0 ? -n : n));
    const off = 20 + Math.abs(nx) * (wide / 2 - 8);
    const x = Math.max(8 + wide / 2, Math.min(w - 8 - wide / 2, (ax + bx) / 2 + nx * off));
    const y = Math.max(19, Math.min(h - 19, (ay + by) / 2 + ny * off));
    label(g, '', [x, y], look, [wide, 22]);
    g.fillStyle = look.ink;
    g.fillText(far, x + lock / 2, y + 0.5);
    if (lock && this.sign().complete) g.drawImage(this.lock, x - wide / 2 + 8, y - 7, 14, 14);
  }

  sign() {
    if (this.lock) return this.lock;
    this.lock = new Image();
    this.lock.onload = this.next;
    this.lock.src = `data:image/svg+xml,${encodeURIComponent(icon('lock', 14).replace('<svg', '<svg xmlns="http://www.w3.org/2000/svg"'))}`;
    return this.lock;
  }

  /** What will be caught: a square on a corner, the edge itself with a slash, and its name beside the pointer. */
  catching(g, { run, inked, point }, [w, h]) {
    const { look } = this;
    const age = STILL?.matches ? Infinity : performance.now() - this.since;
    if (age >= GOES) this.leaves = null;
    for (const [mark, clear] of [[this.leaves, 1 - age / GOES], [this.caught, age / COMES]]) {
      const at = mark && point(mark.at);
      if (!at) continue;
      const [x, y] = at;
      g.globalAlpha = Math.max(0, Math.min(1, clear));
      if (mark.edge) {
        inked(() => run(mark.edge), look.line, 2.5, 1);
        inked(() => (g.moveTo(x - 4.6, y + 4.6), g.lineTo(x + 4.6, y - 4.6)), look.line, 2, 1.5);
      } else inked(() => square(g, at), look.line, 1.75, 1.5);
      if (mark !== this.caught && this.caught) continue; // two names would lie over each other
      const name = NAMES[mark.caught];
      g.font = `700 12.5px ${look.family}`;
      const wide = g.measureText(name).width + 18;
      // Beside the sign of the command, or on the other side where the view ends.
      const right = x + 34 + wide < w - 8 ? x + 34 + wide / 2 : x - 24 - wide / 2;
      label(g, name, [right, Math.min(h - 19, y + 21)], look, [wide, 22]);
    }
    g.globalAlpha = 1;
    if (this.leaves || (this.caught && age < COMES)) this.next();
  }
}

/** The mark of a corner. */
const square = (g, [x, y], half = 4.5) => g.rect(x - half, y - half, 2 * half, 2 * half);

/** The places on the screen that stand clear: of two that would touch, as of a drawing (`tool/points.rs`), neither shows; those that
 * fall together are one. */
function clear(all) {
  all.sort(([a, b], [c, d]) => a - c || b - d);
  const one = all.filter((at, i) => !i || Math.hypot(at[0] - all[i - 1][0], at[1] - all[i - 1][1]) > 0.5);
  const touch = new Set();
  one.forEach(([x, y], i) => {
    for (let k = i + 1; k < one.length && one[k][0] - x < APART; k++) if (Math.abs(one[k][1] - y) < APART) touch.add(i).add(k);
  });
  return one.filter((_, i) => !touch.has(i));
}

/** Pieces that follow each other as one line each, so that its dashes run on round a curve. */
function chained(edges) {
  const lines = [];
  for (const [from, to] of edges) {
    const line = lines.at(-1);
    if (line && String(line.at(-1)) === String(from)) line.push(to);
    else lines.push([from, to]);
  }
  return lines;
}
