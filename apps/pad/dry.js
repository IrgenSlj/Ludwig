// What chalk, other sticks and wet brushes leave on a sheet. Strokes that follow each other with cells of one size are a run, as their paint mixes.
// The paint module (crates/paint-web) works a run out and says which of its tiles changed; here they are kept as pictures,
// 8 by 8 tiles to a canvas, and laid on the sheet. A long run is worked out in slices, so that the hand never waits. Until the module is there, or where it stopped, a stroke is a plain line (parts.js).
// The water of a wash goes on by the clock until it is dry, and asks for frames until then.

import { instantiate } from './wasm.js';

/** Cells along a tile's side, and along a canvas's. */
const TILE = 64;
const SIDE = 512;
const TILES = SIDE / TILE;
const REFUSED = -1;
/** How long the paint may take of a frame, in ms; what is left goes on in the next. */
const SLICE = 8;
/** Steps of the water between two looks at the time. */
const STEPS = 4;
/** The water goes so far behind the hand, in ms: a touch that came after its time would have it all play again. */
const BEHIND = 100;
/** How often water that dries is shown, in ms. */
const DRIES = 50;

/** The module, one for all painters, and the number of its last run. */
let paint = null;
let last = 0;

/** Loads the module from bytes or a URL. */
export async function loadPaint(source) {
  paint = await instantiate(source);
}

/** Hears that a stroke or the palette needs the module while it is not there. */
let wanted = () => {};
export const paintWanted = (hears) => void (wanted = hears);

/** Leaves the module: every stroke is a plain line. */
export function leavePaint() {
  paint = null;
}

/** What the clock of this page's frames counts from, in ms since 1970: the same as the pad's, which says when a brush came down. */
let epoch = 0;
export const clockFrom = (ms) => void (epoch = ms);

/** The time to which the water of these washes goes. It is never behind the brush; of a wash from a clock that is ahead, until all is dry. */
function clock(parts) {
  const last = Math.max(...parts.map((p) => p.wet.at)), now = epoch + performance.now();
  return last > now + 1000 ? Infinity : Math.max(last, now - BEHIND);
}

/** Has the module do something; one that stops is left, and strokes are plain lines from then on. */
function asked(act) {
  try {
    return act(paint);
  } catch (e) {
    leavePaint();
    console.error(e);
    return null;
  }
}

/** Does something with the module for the palette; null while it is not there. */
export const withPaint = (act) => (paint ? asked(act) : (wanted(), null));

/** The numbers of the rubber and of the spray can among the kinds of sticks (crates/paint/src/stick.rs). */
const RUBBER = 3, CAN = 4;
/** Whether a mark takes paint away. */
export const rubs = (mark) => mark[0] === RUBBER;

const others = new WeakMap(); // a mark's part -> the same in cells of other sides, each made once, as a run knows its strokes by identity

/** A stroke in cells of another side, a power of two times its own: the same paint. */
export function inCells(part, cell) {
  if (part.cell === cell) return part;
  if (!others.has(part)) others.set(part, new Map());
  const known = others.get(part);
  if (!known.has(cell)) {
    const mark = part.mark.slice(), words = new DataView(mark.buffer);
    const times = (at, by) => words.setFloat32(at, words.getFloat32(at, true) * by, true);
    const finer = part.cell / cell, each = part.wet ? 16 : mark[0] === CAN ? 24 : 12;
    if (part.wet) times(0, finer);
    else times(4, finer), times(8, 1 / finer);
    let at = 20;
    for (let n = words.getUint32(16, true); n > 0; n--) {
      const end = at + 4 + words.getUint32(at, true) * each;
      for (at += 4; at < end; at += each) times(at, finer), times(at + 4, finer);
    }
    // Where tape kept it off: a count, and for each ring its count and corners.
    for (at += 4; at < mark.length;) {
      const end = at + 4 + words.getUint32(at, true) * 8;
      for (at += 4; at < end; at += 4) times(at, finer);
    }
    known.set(cell, { ...part, cell, mark });
  }
  return known.get(cell);
}

/** What the module worked out of a run so far, and its pictures. */
class Paint {
  constructor(cell, tooth) {
    Object.assign(this, { id: ++last, cell, tooth });
    this.parts = []; // the strokes that lie there
    this.canvases = new Map(); // 'i,j' -> { i, j, g }
    this.light = ''; // where the light comes from that its picture is in
    this.old = new Map(); // 'i,j' -> the tiles whose picture is out of date, and whether they are there
    this.spent = false; // its last stroke was taken back, and what lay under the one before is not kept
  }

  /** How many of these it has already, from the first on. */
  has(parts) {
    let n = 0;
    while (n < parts.length && parts[n] === this.parts[n]) n++;
    return n;
  }

  /** Whether it can go on to these: all but its last stroke stay, or all, where one was just taken back. */
  leadsTo({ parts, cell }, tooth) {
    return this.cell === cell && this.tooth === tooth && this.has(parts) >= this.parts.length - (this.spent ? 0 : 1);
  }

  /** Goes on to these strokes, in this light, until the time is up; whether it came to the end, its pictures too. */
  go(parts, until, light) {
    let keep = this.has(parts);
    while (keep < parts.length || this.parts.length > keep) {
      if (!this.show(keep, parts.slice(keep, keep + 1))) return true;
      keep = Math.min(keep + 1, parts.length);
      if (performance.now() > until) return false;
    }
    if (this.light !== `${light}`) {
      if (!asked((x) => this.changed(x, x.paint_lit(this.id, ...light), 0))) return true;
      this.light = `${light}`;
    }
    for (const [key, [i, j, there]] of this.old) {
      this.old.delete(key);
      asked((x) => this.tile(x, i, j, there));
      if (performance.now() > until && this.old.size) return false;
    }
    return true;
  }

  /** Keeps the first strokes and lays `more` on them. */
  show(keep, more) {
    this.spent = !more.length && (this.spent || keep < this.parts.length);
    return this.ask(keep, more, (x, n) => this.changed(x, x.paint_show(n), 0));
  }

  /** Puts the question with these strokes, and has `act` go on from its length. */
  ask(keep, more, act) {
    const question = new Uint8Array(16 + more.reduce((n, p) => n + p.mark.length, 0));
    new Uint32Array(question.buffer, 0, 4).set([this.id, this.tooth, keep, more.length]);
    let at = 16;
    for (const { mark } of more) question.set(mark, at), (at += mark.length);
    this.parts = [...this.parts.slice(0, keep), ...more];
    return asked((x) => {
      const into = x.io_reserve(question.length); // it can move the memory, so the buffer is taken after it
      new Uint8Array(x.memory.buffer, into, question.length).set(question);
      act(x, question.length);
      return true;
    });
  }

  /** Notes the tiles of an answer of `n` bytes, after a head of some words, which it returns. */
  changed(x, n, head) {
    if (n === REFUSED) throw new Error('the paint module did not take the strokes');
    const all = new Int32Array(x.memory.buffer.slice(x.io_ptr(), x.io_ptr() + n));
    for (let k = head; k < all.length; k += 3) this.old.set(`${all[k]},${all[k + 1]}`, all.slice(k, k + 3));
    return all.subarray(0, head);
  }

  /** Puts a tile as it is now on its canvas. */
  tile(x, i, j, there) {
    const [u, v] = [Math.floor(i / TILES), Math.floor(j / TILES)];
    const key = `${u},${v}`;
    let on = this.canvases.get(key);
    const [left, low] = [(i - u * TILES) * TILE, (j - v * TILES) * TILE];
    if (!there) return void on?.g.clearRect(left, low, TILE, TILE);
    if (!on) {
      const canvas = Object.assign(document.createElement('canvas'), { width: SIDE, height: SIDE });
      on = { i: u, j: v, g: canvas.getContext('2d') };
      this.canvases.set(key, on);
    }
    const n = x.paint_tile(this.id, i, j);
    on.g.putImageData(new ImageData(new Uint8ClampedArray(x.memory.buffer, x.io_ptr(), n).slice(), TILE, TILE), left, low);
  }

  /** Whether its picture shows its strokes as they are. */
  settled() {
    return !this.old.size;
  }

  /** Whether a stroke is not in the picture yet. */
  lacks(part) {
    return !this.parts.includes(part);
  }

  /** Lays it on a sheet seen through the view `m`, `k` canvas px to a CSS px. Row 0 of a picture is its lowest, as y runs up. */
  draw(g, [a, b, c, d, e, f], k) {
    const size = SIDE * this.cell;
    const { width, height } = g.canvas;
    g.imageSmoothingQuality = 'medium'; // from far away many cells are one px
    for (const { i, j, g: { canvas } } of this.canvases.values()) {
      const [x, y] = [i * size, j * size];
      if (b || c) {
        g.setTransform((k * a * size) / SIDE, (k * b * size) / SIDE, (k * c * size) / SIDE, (k * d * size) / SIDE, k * (a * x + c * y + e), k * (b * x + d * y + f));
      } else {
        // Its edges on whole px, or a thin line would show between two canvases.
        const [l, r, low, top] = [a * x + e, a * (x + size) + e, d * y + f, d * (y + size) + f].map((v) => Math.round(k * v));
        if (r < 0 || l > width || Math.max(low, top) < 0 || Math.min(low, top) > height || l === r || low === top) continue;
        g.setTransform((r - l) / SIDE, 0, 0, (top - low) / SIDE, l, low);
      }
      g.drawImage(canvas, 0, 0);
    }
  }

  end() {
    if (paint) asked((x) => x.paint_end(this.id));
  }
}

/** A wash by what does not change while it grows: its brush, when it came down, and where. */
const start = ({ mark }) => [...new Uint32Array(mark.slice(0, 36).buffer)].filter((_, i) => i !== 5).join();

/** A run of washes. The module plays them again from where it must, so whatever changes is the same run; the old picture stays until the water
 * has caught up. */
class Water extends Paint {
  shown = new Set(); // the washes in the picture, by their start
  seen = new Set(); // the tiles that were drawn once
  wet = true;

  leadsTo({ cell }, tooth) {
    return this.cell === cell && this.tooth === tooth;
  }

  /** Goes on to these washes and to the time `clock`; whether it came there. It may still be wet. */
  go(parts, until, clock) {
    const began = performance.now(), keep = this.has(parts);
    if (keep < parts.length || this.parts.length > keep) {
      const taken = this.ask(keep, parts.slice(keep), (x, n) => {
        if (x.paint_wet(n) === REFUSED) throw new Error('the paint module did not take the washes');
      });
      if (!taken) return true;
    }
    // The water has half of the time, the picture the rest. From far behind there is no picture to draw.
    const half = (began + until) / 2;
    let state;
    do {
      const head = asked((x) => this.changed(x, x.paint_flow(this.id, clock, STEPS), 2));
      if (!head) return true;
      state = head[0], this.wet = head[1] === 1;
    } while (state && performance.now() < (state === 2 ? until : half));
    if (state === 2) return false;
    this.shown = new Set(parts.map(start));
    for (const [key, [i, j, there]] of this.inTurn(parts.reduce((a, b) => (b.wet.at > a.wet.at ? b : a)))) {
      this.old.delete(key);
      this.seen.add(key);
      asked((x) => this.tile(x, i, j, there));
      if (performance.now() > until) break;
    }
    // Of wet water some tiles are always a little old.
    return state === 0 && ![...this.old].some(([key, [, , there]]) => !this.wet || (there && !this.seen.has(key)));
  }

  /** The tiles to draw again: first those about the brush. */
  inTurn({ wet: { tip }, width }) {
    const side = TILE * this.cell, all = [...this.old];
    const near = ([, [i, j]]) => Math.hypot(i + 0.5 - tip[0] / side, j + 0.5 - tip[1] / side) < width / side + 1;
    return [...all.filter(near), ...all.filter((t) => !near(t))];
  }

  settled() {
    return this.shown.size > 0;
  }

  lacks(part) {
    return !this.shown.has(start(part));
  }
}

/** A run as it lies on a sheet. After a change further back all of it is worked out again: until then the old picture stays. */
class Laid {
  constructor(sheet, run, tooth) {
    this.sheet = sheet;
    this.wet = !!run.wet;
    this.now = new (run.wet ? Water : Paint)(run.cell, tooth);
    this.next = null;
  }

  /** Whether it is this run as it is wanted. */
  is(run, tooth, light) {
    const { now } = this;
    return !this.next && now.settled() && (now.wet || now.light === `${light}`) && now.leadsTo(run, tooth) && now.parts.length === run.parts.length && now.has(run.parts) === run.parts.length;
  }

  /** Makes it the run that is wanted, until the time is up; whether it is. Only what differs is worked out. `by` is the light, or the clock of water. */
  show(run, tooth, until, by) {
    this.parts = run.parts;
    if (this.now.leadsTo(run, tooth)) {
      this.next?.end();
      this.next = null;
      return this.now.go(run.parts, until, by);
    }
    if (!this.next?.leadsTo(run, tooth)) {
      this.next?.end();
      this.next = new (run.wet ? Water : Paint)(run.cell, tooth);
    }
    if (!this.next.go(run.parts, until, by)) return false;
    this.now.end();
    [this.now, this.next] = [this.next, null];
    return true;
  }

  /** Whether a stroke is not in the picture yet. */
  lacks(part) {
    return this.now.lacks(part);
  }

  draw(g, m, k) {
    this.now.draw(g, m, k);
  }

  end() {
    this.now.end();
    this.next?.end();
  }
}

/** The runs that one painter shows. */
export class Runs {
  laid = [];
  /** Another painter's, to use where they are the same. */
  lent = [];
  slice = SLICE;
  /** Asks for one more frame, as the time was up. */
  more = () => {};
  /** Whether water dries here by the clock; else at once. */
  dries = true;

  /** For a painter that draws the same sheets once: it takes the time it needs. */
  lend() {
    return Object.assign(new Runs(), { lent: this.laid, slice: Infinity, dries: false });
  }

  /** Gives each of the `runs` that are wanted on a sheet, from the bottom up, what lies there of it: `laid`, null for a plain line. Whether
   * all of them are as wanted. */
  fit(sheet, tooth, light, runs) {
    const here = paint ? this.laid.filter((l) => l.sheet === sheet) : [];
    const take = (of, one) => {
      const i = here.findIndex((l) => l.wet === !!of.wet && one(l));
      return i < 0 ? null : here.splice(i, 1)[0];
    };
    for (const run of runs) {
      run.laid = paint && (this.lent.find((l) => l.is(run, tooth, light)) ?? take(run, (l) => l.parts[0] === run.parts[0]));
    }
    const until = performance.now() + this.slice;
    let all = true;
    for (const run of runs) {
      if (!paint || this.lent.includes(run.laid)) continue;
      // One whose first stroke is new may still be a former one that changed.
      run.laid ??= take(run, () => true) ?? this.add(sheet, run, tooth);
      all = run.laid.show(run, tooth, until, run.wet ? (this.dries ? clock(run.parts) : Infinity) : light) && all;
    }
    if (this.dries && runs.some((run) => run.laid?.now.wet)) this.wait();
    for (const gone of here) this.drop(gone);
    if (!paint && runs.length) wanted();
    if (!paint) runs.forEach((run) => (run.laid = null));
    if (!all) this.more();
    return all;
  }

  /** Asks for a frame in a while, as water goes on. */
  wait() {
    this.due ||= setTimeout(() => {
      this.due = 0;
      this.more();
    }, DRIES);
  }

  add(sheet, run, tooth) {
    const laid = new Laid(sheet, run, tooth);
    this.laid.push(laid);
    return laid;
  }

  drop(gone) {
    gone.end();
    this.laid = this.laid.filter((l) => l !== gone);
  }

  /** Forgets the runs of all sheets but these. */
  keep(sheets) {
    for (const l of this.laid) if (!sheets.has(l.sheet)) this.drop(l);
  }
}
