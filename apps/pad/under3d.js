// What lies under a sketch over the model (ON5 b): the model as it is now, from where the sketch was laid. And what lies under a drawing of
// the model in a look with faces (4.12): the model seen straight on, cut where the drawing is, in all of the window and a little round it.
// Each painter that shows such a sheet draws it behind the sheets. It is a picture of the screen alone: the project keeps the place, not the picture.

import { fits, fitsFull, full, picture } from './picture3d.js';

/** So long after a change or a zoom the picture is painted anew, ms: not at each step of either. */
const REST = 150;
/** One this much larger or smaller than it is shown is painted anew. */
const OFF = 1.25;
/** So much more than the window shows of a drawing is painted, to each side: it may be drawn along so far. */
const ROUND = 0.12;
/** So many are kept: one for each of the four views and one that was just left. */
const KEPT = 5;
/** Until the model is there. */
const PAPER = '#FBFCFE';

export class Beneath {
  /** `read(all)` gives the bytes that the model is made of, without one all of what is drawn on it left out; `dress()` how it looks in 3D, and so
   * under a sketch; and `again()` has the painters draw. */
  constructor(solids, { read, dress, again }) {
    Object.assign(this, { solids, read, dress, again });
    // Each `{ under, sheet, dress, rect, seen, shown, px, dpr, made, at, wants }`: `shown` is what of its plane the picture `seen` has, `[x, y, half the
    // width, half the height]`, which for a sketch is always its `rect`.
    this.places = new Map();
    this.at = 0; // how often the book changed
    this.timer = 0;
  }

  /** What draws the model from there, for a painter; null for a sheet that lies over none. */
  of(under) {
    return under ? this.place(JSON.stringify(under), { under, dress: this.dress, rect: [0, 0, ...under.half] }) : null;
  }

  /** What draws it under the drawing `sheet` in the view `at` of the window, in the look `dress`; null in lines alone, which the drawing has. */
  drawing(at, sheet, dress) {
    if (!dress || dress.style === 'lines') return null;
    return this.place(`${at} ${sheet}`, { sheet, dress: () => dress });
  }

  place(key, is) {
    const place = Object.assign(this.places.get(key) ?? { seen: null, shown: null, px: 0, dpr: 0, made: null, at: 0, wants: null }, is);
    this.places.delete(key);
    this.places.set(key, place); // the last one asked for is the last to go
    for (const old of [...this.places.keys()].slice(0, -KEPT)) this.places.delete(old);
    return (place.draws ??= { draw: (...on) => this.draw(place, ...on), full: (...how) => this.full(place, ...how) });
  }

  /** Draws it; `see` is what of the plane the window shows, as the least x and y and the most, or null for a lens, which takes what there is. */
  draw(place, g, [a, b, c, d, e, f], dpr, see) {
    const px = Math.hypot(a, b);
    if (place.under || see) this.follows(place, px, dpr, see);
    onto(g, [a, b, c, d, e, f], dpr);
    if (!place.under || !place.seen) {
      g.fillStyle = PAPER;
      const [x, y, w, h] = place.under ? place.rect : around(see ?? [0, 0, 0, 0], 0);
      g.fillRect(x - w, -y - h, 2 * w, 2 * h);
    }
    if (!place.seen) return;
    lays(g, [a, b, c, d, e, f], dpr, place.seen, place.shown);
  }

  /** What draws it once in full, with `px` for each mm, where `see` is seen: an export has the solids as fine as its lines. Null where it was stopped. */
  async full(place, see, px, how) {
    await this.solids.ready();
    const { under, sheet } = place;
    const [x, y, ...half] = under ? place.rect : around(see, 0);
    const size = half.map((n) => 2 * n * (place.px || px)); // as the window has it, so a line is as wide
    let k = px / (place.px || px);
    while (fitsFull(...size.map((n) => Math.round(n * k))) && k > 1 / 64) k *= 0.8;
    const ask = { through: under ?? { sheet, middle: [x, y], half }, size, dress: place.dress() };
    const seen = await full(this.solids, ask, ...size.map((n) => Math.round(n * k)), how);
    return seen && { draw: (g, m, dpr) => lays(g, m, dpr, seen, [x, y, ...half]) };
  }

  /** Has the picture be as the window wants it: at once where there is none, and where a part of a drawing has nothing under it or it
   * got another look; else after a rest. */
  follows(place, px, dpr, see) {
    const off = place.px / px;
    const fine = place.dpr === dpr && (place.under ? off <= OFF && off * OFF >= 1 : off === 1);
    const worn = place.made?.startsWith(this.look(place));
    const bare = !place.seen || (!place.under && !(worn && holds(place.shown, see)));
    const rect = place.under ? place.rect : bare || !fine ? around(see, ROUND) : place.shown;
    if (bare && this.stands) this.paint(place, { px, dpr, rect });
    else if (bare || !fine || !worn || place.at !== this.at) this.soon(place, px, dpr, rect);
  }

  /** Whether the model stands painted under a sketch there, for a picture to be kept of it. */
  sees(under) {
    return Boolean(this.places.get(JSON.stringify(under))?.seen);
  }

  /** Whether 3D can paint at once. */
  get stands() {
    return Boolean(this.solids.x && this.solids.gl && !this.solids.stale);
  }

  /** The book changed, and with it perhaps the model: what is in sight looks again. */
  changed() {
    this.at++;
    if (this.places.size) this.again();
  }

  soon(place, px, dpr, rect) {
    // Drawn again as it was, it waits no longer for that.
    const asks = [px, dpr, rect, this.at].join();
    if (place.wants?.asks === asks) return;
    place.wants = { px, dpr, rect, asks };
    clearTimeout(this.timer);
    this.timer = setTimeout(() => this.anew(), place.seen ? REST : 0);
  }

  async anew() {
    for (const place of this.places.values()) if (place.wants && this.same(place, place.wants)) Object.assign(place, { wants: null, at: this.at });
    if (![...this.places.values()].some((place) => place.wants)) return;
    let any = false;
    // One in a go: a hand fits between them.
    for (let place; (place = [...this.places.values()].find((place) => place.wants)); await new Promise((go) => setTimeout(go))) {
      try {
        await this.solids.ready();
      } catch (e) {
        return console.error(e); // 3D says so itself where it is opened
      }
      if (place.wants) any = this.paint(place, place.wants) || any;
    }
    if (any) this.again();
  }

  /** Its look: what it wears, and whether a sun in that is shown on this screen. */
  look(place) {
    return `${this.solids.sunny ? 'sun' : 'soft'} ${JSON.stringify(place.dress() ?? null)} `;
  }

  /** What the picture is made of: the model and its look. */
  made(place) {
    const dress = place.dress();
    return `${this.look(place)}${print(this.read(place.under ? Boolean(dress?.figures) : undefined))}`;
  }

  /** Whether the picture is that one already. */
  same(place, { px, dpr, rect }) {
    return Boolean(place.seen) && place.px === px && place.dpr === dpr && place.shown.join() === rect.join() && place.made === this.made(place);
  }

  /** Paints the picture; whether it is another one now. */
  paint(place, { px, dpr, rect }) {
    place.wants = null;
    const { under, sheet } = place;
    const [dress, made] = [place.dress(), this.made(place)];
    const [x, y, ...half] = rect;
    const [w, h] = half.map((n) => 2 * n * px);
    let k = dpr;
    while (k > dpr / 64 && fits(Math.round(w * k), Math.round(h * k))) k *= 0.8; // as fine as the graphics can
    try {
      place.seen = picture(this.solids, { through: under ?? { sheet, middle: [x, y], half }, size: [w, h], dress, of: sheet && `${sheet} ${made}` }, Math.round(w * k), Math.round(h * k));
    } catch (e) {
      console.error(e);
      return false;
    }
    Object.assign(place, { px, dpr, made, at: this.at, shown: rect });
    return true;
  }
}

/** The picture `seen` of a plane, where what it shows of that (`shown`) lies in the view `m`. */
function lays(g, m, dpr, seen, [x, y, w, h]) {
  onto(g, m, dpr);
  g.drawImage(seen, x - w, -y - h, 2 * w, 2 * h);
}
function onto(g, m, dpr) {
  g.setTransform(...m.map((n) => dpr * n));
  g.scale(1, -1);
}

/** The middle and the half sides of a box, grown by a share of its own size to each side. */
const around = ([x0, y0, x1, y1], by) => [(x0 + x1) / 2, (y0 + y1) / 2, (x1 - x0) * (0.5 + by), (y1 - y0) * (0.5 + by)];

/** Whether all of a box lies in such a one. */
const holds = ([x, y, w, h], [x0, y0, x1, y1]) => x - w <= x0 && x + w >= x1 && y - h <= y0 && y + h >= y1;

/** A number for these bytes: others have another. */
function print(parts) {
  let n = 0x811c9dc5;
  for (const bytes of parts) for (const b of bytes) n = Math.imul(n ^ b, 0x01000193);
  return n >>> 0;
}
