// What lies under a sketch over the model (ON5 b): the model as it is now, from where the sketch was laid. Each painter that shows such
// a sketch draws it behind the sheets. It is a picture of the screen alone: the project keeps the place, not the picture.

import { fits, picture } from './picture3d.js';

/** So long after a change or a zoom the picture is painted anew, ms: not at each step of either. */
const REST = 150;
/** One this much larger or smaller than it is shown is painted anew. */
const OFF = 1.25;
/** So many are kept: one for each of the four views and one that was just left. */
const KEPT = 5;
/** Until the model is there. */
const PAPER = '#FBFCFE';

export class Beneath {
  /** `read()` gives the bytes that the model is made of, `dress()` how it looks, and `again()` has the painters draw. */
  constructor(solids, { read, dress, again }) {
    Object.assign(this, { solids, read, dress, again });
    this.places = new Map(); // by what the pad says of the place: `{ under, seen, px, dpr, made, at, wants }`
    this.at = 0; // how often the book changed
    this.timer = 0;
  }

  /** What draws the model from there, for a painter; null for a sheet that lies over none. */
  of(under) {
    if (!under) return null;
    const key = JSON.stringify(under);
    const place = this.places.get(key) ?? { under, seen: null, px: 0, dpr: 0, made: null, at: 0, wants: null };
    this.places.delete(key);
    this.places.set(key, place); // the last one asked for is the last to go
    for (const old of [...this.places.keys()].slice(0, -KEPT)) this.places.delete(old);
    return (place.draws ??= { draw: (g, m, dpr) => this.draw(place, g, m, dpr) });
  }

  draw(place, g, [a, b, c, d, e, f], dpr) {
    const [x, y] = place.under.half;
    const px = Math.hypot(a, b);
    if (!place.seen && this.stands) this.paint(place, { px, dpr });
    const off = place.px / px;
    const old = () => place.at !== this.at || !place.made.startsWith(`${JSON.stringify(this.dress() ?? null)} `);
    if (!place.seen || place.dpr !== dpr || off > OFF || off * OFF < 1 || old()) this.soon(place, px, dpr);
    g.setTransform(dpr * a, dpr * b, dpr * c, dpr * d, dpr * e, dpr * f);
    g.scale(1, -1);
    if (place.seen) g.drawImage(place.seen, -x, -y, 2 * x, 2 * y);
    else {
      g.fillStyle = PAPER;
      g.fillRect(-x, -y, 2 * x, 2 * y);
    }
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

  soon(place, px, dpr) {
    place.wants = { px, dpr };
    clearTimeout(this.timer);
    this.timer = setTimeout(() => this.anew(), place.seen ? REST : 0);
  }

  async anew() {
    for (const place of this.places.values()) if (place.wants && this.same(place, place.wants)) Object.assign(place, { wants: null, at: this.at });
    if (![...this.places.values()].some((place) => place.wants)) return;
    try {
      await this.solids.ready();
    } catch (e) {
      return console.error(e); // 3D says so itself where it is opened
    }
    let any = false;
    for (const place of this.places.values()) {
      if (!place.wants) continue;
      any = this.paint(place, place.wants) || any;
    }
    if (any) this.again();
  }

  /** What the picture is made of: the model and its look. */
  made() {
    const dress = this.dress();
    return `${JSON.stringify(dress ?? null)} ${print(this.read(Boolean(dress?.figures)))}`;
  }

  /** Whether the picture is that one already. */
  same(place, { px, dpr }) {
    return Boolean(place.seen) && place.px === px && place.dpr === dpr && place.made === this.made();
  }

  /** Paints the picture; whether it is another one now. */
  paint(place, { px, dpr }) {
    place.wants = null;
    const [dress, made] = [this.dress(), this.made()];
    const [w, h] = place.under.half.map((n) => 2 * n * px);
    let k = dpr;
    while (k > dpr / 64 && fits(Math.round(w * k), Math.round(h * k))) k *= 0.8; // as fine as the graphics can
    try {
      place.seen = picture(this.solids, { through: place.under, size: [w, h], dress }, Math.round(w * k), Math.round(h * k));
    } catch (e) {
      console.error(e);
      return false;
    }
    Object.assign(place, { px, dpr, made, at: this.at });
    return true;
  }
}

/** A number for these bytes: others have another. */
function print(parts) {
  let n = 0x811c9dc5;
  for (const bytes of parts) for (const b of bytes) n = Math.imul(n ^ b, 0x01000193);
  return n >>> 0;
}
