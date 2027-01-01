// What chalk and other sticks leave on a sheet. Strokes that follow each other with cells of one size are a run, as their paint mixes.
// The paint module (crates/paint-web) works a run out and says which of its tiles changed; here they are kept as pictures,
// 8 by 8 tiles to a canvas, and laid on the sheet. A long run is worked out in slices, so that the hand never waits. Until the module is there, or where it stopped, a stroke is a plain line (parts.js).

import { instantiate } from './wasm.js';

/** Cells along a tile's side, and along a canvas's. */
const TILE = 64;
const SIDE = 512;
const TILES = SIDE / TILE;
const REFUSED = -1;
/** How long the paint may take of a frame, in ms; what is left goes on in the next. */
const SLICE = 8;

/** The module, one for all painters, and the number of its last run. */
let paint = null;
let last = 0;

/** Loads the module from bytes or a URL. */
export async function loadPaint(source) {
  paint = await instantiate(source);
}

/** Leaves the module: every stroke is a plain line. */
export function leavePaint() {
  paint = null;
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

/** The number of the rubber among the kinds of sticks (crates/paint/src/stick.rs). */
const RUBBER = 3;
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
    const finer = part.cell / cell;
    times(4, finer), times(8, 1 / finer);
    let at = 20;
    for (let n = words.getUint32(16, true); n > 0; n--) {
      const end = at + 4 + words.getUint32(at, true) * 12;
      for (at += 4; at < end; at += 12) times(at, finer), times(at + 4, finer);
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
    this.old = new Map(); // 'i,j' -> the tiles whose picture is out of date, and whether they are there
  }

  /** How many of these it has already, from the first on. */
  has(parts) {
    let n = 0;
    while (n < parts.length && parts[n] === this.parts[n]) n++;
    return n;
  }

  /** Whether it can go on to these: all but its last stroke stay. */
  leadsTo({ parts, cell }, tooth) {
    return this.cell === cell && this.tooth === tooth && this.has(parts) >= this.parts.length - 1;
  }

  /** Goes on to these strokes until the time is up; whether it came to the end, its pictures too. */
  go(parts, until) {
    let keep = this.has(parts);
    while (keep < parts.length || this.parts.length > keep) {
      if (!this.show(keep, parts.slice(keep, keep + 1))) return true;
      keep = Math.min(keep + 1, parts.length);
      if (performance.now() > until) return false;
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
    const question = new Uint8Array(16 + more.reduce((n, p) => n + p.mark.length, 0));
    new Uint32Array(question.buffer, 0, 4).set([this.id, this.tooth, keep, more.length]);
    let at = 16;
    for (const { mark } of more) question.set(mark, at), (at += mark.length);
    this.parts = [...this.parts.slice(0, keep), ...more];
    return asked((x) => {
      const into = x.io_reserve(question.length); // it can move the memory, so the buffer is taken after it
      new Uint8Array(x.memory.buffer, into, question.length).set(question);
      const n = x.paint_show(question.length);
      if (n === REFUSED) throw new Error('the paint module did not take the strokes');
      const changed = new Int32Array(x.memory.buffer.slice(x.io_ptr(), x.io_ptr() + n));
      for (let k = 0; k < changed.length; k += 3) this.old.set(`${changed[k]},${changed[k + 1]}`, changed.slice(k, k + 3));
      return true;
    });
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

/** A run as it lies on a sheet. After a change further back all of it is worked out again: until then the old picture stays. */
class Laid {
  constructor(sheet, run, tooth) {
    this.sheet = sheet;
    this.now = new Paint(run.cell, tooth);
    this.next = null;
  }

  /** Whether it is this run as it is wanted. */
  is(run, tooth) {
    const { now } = this;
    return !this.next && !now.old.size && now.leadsTo(run, tooth) && now.parts.length === run.parts.length && now.has(run.parts) === run.parts.length;
  }

  /** Makes it the run that is wanted, until the time is up; whether it is. Only what differs is worked out. */
  show(run, tooth, until) {
    this.parts = run.parts;
    if (this.now.leadsTo(run, tooth)) {
      this.next?.end();
      this.next = null;
      return this.now.go(run.parts, until);
    }
    if (!this.next?.leadsTo(run, tooth)) {
      this.next?.end();
      this.next = new Paint(run.cell, tooth);
    }
    if (!this.next.go(run.parts, until)) return false;
    this.now.end();
    [this.now, this.next] = [this.next, null];
    return true;
  }

  /** Whether a stroke is not in the picture yet. */
  lacks(part) {
    return !this.now.parts.includes(part);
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

  /** For a painter that draws the same sheets once: it takes the time it needs. */
  lend() {
    return Object.assign(new Runs(), { lent: this.laid, slice: Infinity });
  }

  /** Gives each run that is `wanted` on a sheet, from the bottom up, what lies there of it: `laid`, null for a plain line. Whether
   * all of them are as wanted. */
  fit(sheet, tooth, wanted) {
    const here = paint ? this.laid.filter((l) => l.sheet === sheet) : [];
    const take = (one) => {
      const i = here.findIndex(one);
      return i < 0 ? null : here.splice(i, 1)[0];
    };
    for (const run of wanted) {
      run.laid = paint && (this.lent.find((l) => l.is(run, tooth)) ?? take((l) => l.parts[0] === run.parts[0]));
    }
    const until = performance.now() + this.slice;
    let all = true;
    for (const run of wanted) {
      if (!paint || this.lent.includes(run.laid)) continue;
      // One whose first stroke is new may still be a former one that changed.
      run.laid ??= take(() => true) ?? this.add(sheet, run, tooth);
      all = run.laid.show(run, tooth, until) && all;
    }
    for (const gone of here) this.drop(gone);
    if (!paint) wanted.forEach((run) => (run.laid = null));
    if (!all) this.more();
    return all;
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
