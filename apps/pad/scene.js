// Reads the pad's scene records (format in crates/sketchbook/src/wire.rs) into plain objects.
// No DOM here, so tools/pad-check.mjs runs it in Node.

const TAG = {
  UPSERT: 1, REMOVE: 2, ORDER: 3, DRAFT: 4, LAYERS: 5, RESET: 6, INSTRUMENT: 7, DESK: 8, OVER: 9, ASIDE: 10,
};
export const KIND = { INK: 1, RINGS: 2, LINES: 3, DOTS: 4, FRAME: 5, TEXT: 6, LENS: 7, PATH: 8, IMAGE: 9, STRETCHES: 10, CLIP: 11, ENDLESS: 12, PRESS: 13, LIT: 14, DRY: 15 };
/** A wash comes as its own kind, and is paint like a stick's from then on. */
const WET = 16;
export const LOOK = { ACRYLIC: 1, METAL: 2, ENGRAVE: 3, MARK: 4, LENS: 5, LIQUID: 6 };

const utf8 = new TextDecoder();

/** The number of a spray can among the sticks (`Kind` in crates/paint/src/stick.rs). */
const SPRAY = 4;

/** Where a stick's mark goes, way by way, as offsets from the origin: `kind, width, worth, colour, ways`, then each way's touches,
 * 3 numbers of a stick, 4 of a wet brush and 6 of a can (crates/paint/src/ask.rs). */
function touched(mark, cell, ox, oy, wet) {
  const words = new DataView(mark.buffer), ways = [];
  const each = wet ? 16 : words.getUint32(0, true) === SPRAY ? 24 : 12;
  let at = 20;
  for (let n = words.getUint32(16, true); n > 0; n--) {
    const pts = new Float32Array(words.getUint32(at, true) * 2);
    at += 4;
    for (let k = 0; k < pts.length; k += 2, at += each) {
      pts[k] = words.getFloat32(at, true) * cell - ox;
      pts[k + 1] = words.getFloat32(at + 4, true) * cell - oy;
    }
    ways.push(pts);
  }
  return ways;
}

/** When the last touch of a wash came, in ms since 1970, and where on the sheet. */
function ends(mark, cell) {
  const words = new DataView(mark.buffer), began = words.getFloat64(8, true);
  let at = 20, long = 0, tip = [0, 0];
  for (let n = words.getUint32(16, true); n > 0; n--) {
    const end = at + 4 + words.getUint32(at, true) * 16;
    if (end > at + 4) tip = [words.getFloat32(end - 16, true) * cell, words.getFloat32(end - 12, true) * cell], long = Math.max(long, words.getFloat32(end - 4, true));
    at = end;
  }
  return { at: began + long, tip };
}

class Reader {
  constructor(view, at) {
    this.v = view;
    this.at = at;
  }
  u32() {
    const x = this.v.getUint32(this.at, true);
    this.at += 4;
    return x;
  }
  f32() {
    const x = this.v.getFloat32(this.at, true);
    this.at += 4;
    return x;
  }
  f64() {
    const x = this.v.getFloat64(this.at, true);
    this.at += 8;
    return x;
  }
  /** So many bytes, a whole number of words. */
  copy(n) {
    const bytes = new Uint8Array(this.v.buffer, this.v.byteOffset + this.at, n).slice();
    this.at += n;
    return bytes;
  }
  /** A UTF-8 string: its byte length, then the bytes padded to a whole word. */
  text() {
    const n = this.u32();
    const s = utf8.decode(new Uint8Array(this.v.buffer, this.v.byteOffset + this.at, n));
    this.at += (n + 3) & ~3;
    return s;
  }
  /**
   * Parts with runs as Float32Arrays of x, y offsets from the record's origin, and their offset bounds. A text
   * part also has `text`; its first run frames it (line one's top left, one em along, one em down). An image part
   * has `hash`, its bytes' name, and one run of its corners: top left, top right, bottom right, bottom left. What a stick left has its
   * `mark` for the paint module, in cells of side `cell` from the sheet's zero, which lies at -`ox`, -`oy` from the origin.
   */
  parts(ox = 0, oy = 0) {
    const n = this.u32();
    const out = [];
    const box = [Infinity, Infinity, -Infinity, -Infinity];
    for (let i = 0; i < n; i++) {
      const kind = this.u32(), rgba = this.u32(), width = this.f32();
      if (kind === KIND.PATH) {
        const start = [this.f64(), this.f64()], closed = this.u32() !== 0;
        const dash = Array.from({ length: this.u32() }, () => this.f32() * width);
        const spans = Array.from({ length: this.u32() }, () => {
          const kind = this.u32(), to = [this.f64(), this.f64()];
          if (kind === 2) return { to, by: [this.f64(), this.f64(), this.f64(), this.f64()] };
          return kind ? { to, centre: [this.f64(), this.f64()], radius: this.f64(), sweep: this.f64() } : { to };
        });
        const [left, bottom, right, top] = Array.from({ length: 4 }, () => this.f64());
        box[0] = Math.min(box[0], left);
        box[1] = Math.min(box[1], bottom);
        box[2] = Math.max(box[2], right);
        box[3] = Math.max(box[3], top);
        out.push({ kind, rgba, width, dash, start, closed, spans });
        continue;
      }
      if (kind === KIND.ENDLESS) {
        const both = this.u32() !== 0, at = [this.f64(), this.f64()], along = [this.f64(), this.f64()];
        box[0] = box[1] = -Infinity, box[2] = box[3] = Infinity; // it may show in any view
        out.push({ kind, rgba, both, at, along });
        continue;
      }
      if (kind === KIND.DRY || kind === WET) {
        const wet = kind === WET;
        const cell = this.f64(), cut = this.u32() !== 0, on = this.u32(), mark = this.copy(this.u32());
        const ways = touched(mark, cell, ox, oy, wet);
        for (const pts of ways) {
          for (let k = 0; k < pts.length; k += 2) {
            box[0] = Math.min(box[0], pts[k] - width / 2), box[2] = Math.max(box[2], pts[k] + width / 2);
            box[1] = Math.min(box[1], pts[k + 1] - width / 2), box[3] = Math.max(box[3], pts[k + 1] + width / 2);
          }
        }
        out.push({ kind: KIND.DRY, rgba, width, cell, cut, on, mark, ways, wet: wet ? ends(mark, cell) : null });
        continue;
      }
      const runs = [];
      for (let r = this.u32(); r > 0; r--) {
        const len = this.u32() * 2;
        const pts = new Float32Array(len);
        for (let k = 0; k < len; k += 2) {
          const x = this.f32(), y = this.f32();
          pts[k] = x;
          pts[k + 1] = y;
          if (x < box[0]) box[0] = x;
          if (y < box[1]) box[1] = y;
          if (x > box[2]) box[2] = x;
          if (y > box[3]) box[3] = y;
        }
        runs.push(pts);
      }
      const pad = kind === KIND.LINES || kind === KIND.DOTS ? width : 0;
      box[0] -= pad, box[1] -= pad, box[2] += pad, box[3] += pad;
      const part = { kind, rgba, width, runs };
      if (kind === KIND.TEXT) part.text = this.text();
      if (kind === KIND.IMAGE) part.hash = this.text();
      out.push(part);
    }
    return { parts: out, box };
  }
  /** Coats: parts drawn in one look each, as `{look, parts}`. */
  coats() {
    const out = [];
    for (let n = this.u32(); n > 0; n--) {
      const look = this.u32();
      out.push({ look, parts: this.parts().parts });
    }
    return out;
  }
}

/**
 * Decodes `bytes` (a DataView over the records) and calls one handler per record, in order. A layer is
 * `{sheet, trace, dark, shadow, covers, inHand, thin, tone, grain, sheen, ox, oy, shape, over}`: its paper (`tone` 0xRRGGBBAA, alpha
 * how opaque it lies), its outline as offsets from the origin (empty: it covers the view), and the parts laid
 * over its items (tape); `below` is how strong what lies under it shows there, `relief` the
 * number of its paper's hills (`Grounds.hills`), 0 for none, and `tooth` that of what a stick finds on it.
 *
 * reset(), layers(list), remove(handle), upsert(handle, sheet, ox, oy, parts, box, hatch), order(sheet, handles),
 * draft(sheet, ox, oy, parts, hidden), aside(sheet, ox, oy, parts) for more of that draft on another sheet, and for
 * the drafting instruments instrument(code, coats) with the body in its own mm, desk(poses) with
 * `{code, x, y, ax, ay, k}` bottom first, over(figures) with `{code, ox, oy, coats}`.
 * Unknown tags, and instrument records without a handler, are skipped.
 */
export function decode(view, on) {
  let at = 0;
  while (at < view.byteLength) {
    const tag = view.getUint32(at, true);
    const words = view.getUint32(at + 4, true);
    const r = new Reader(view, at + 8);
    const end = at + 8 + words * 4;
    switch (tag) {
      case TAG.RESET:
        on.reset();
        break;
      case TAG.LAYERS: {
        const list = [];
        for (let n = r.u32(); n > 0; n--) {
          const sheet = r.u32(), flags = r.u32(), tone = r.u32() >>> 0, grain = r.f32(), sheen = r.f32();
          const opacity = r.f32(), below = r.f32(), relief = r.u32(), tooth = r.u32(), light = [r.f32(), r.f32(), r.f32()], sx = r.f64(), sy = r.f64();
          const ox = r.f64(), oy = r.f64();
          const len = r.u32() * 2;
          const shape = new Float32Array(len);
          for (let k = 0; k < len; k++) shape[k] = r.f32();
          const { parts: over } = r.parts(ox, oy);
          list.push({ sheet, trace: (flags & 1) !== 0, dark: (flags & 2) !== 0, shadow: (flags & 4) !== 0,
            covers: (flags & 8) !== 0, inHand: (flags & 16) !== 0, thin: (flags & 32) !== 0, tone, grain, sheen, opacity, below, relief, tooth, light, shift: [sx, sy], ox, oy, shape, over });
        }
        on.layers(list);
        break;
      }
      case TAG.REMOVE:
        on.remove(r.u32());
        break;
      case TAG.UPSERT: {
        const handle = r.u32(), sheet = r.u32(), ox = r.f64(), oy = r.f64();
        const { parts, box } = r.parts(ox, oy);
        on.upsert(handle, sheet, ox, oy, parts, box, r.u32() === 1);
        break;
      }
      case TAG.ORDER: {
        const sheet = r.u32();
        const handles = [];
        for (let n = r.u32(); n > 0; n--) handles.push(r.u32());
        on.order(sheet, handles);
        break;
      }
      case TAG.DRAFT: {
        const sheet = r.u32(), ox = r.f64(), oy = r.f64();
        const { parts } = r.parts(ox, oy);
        const hidden = new Set();
        for (let n = r.u32(); n > 0; n--) hidden.add(r.u32());
        on.draft(sheet, ox, oy, parts, hidden);
        break;
      }
      case TAG.ASIDE: {
        const sheet = r.u32(), ox = r.f64(), oy = r.f64();
        if (on.aside) on.aside(sheet, ox, oy, r.parts(ox, oy).parts);
        break;
      }
      case TAG.INSTRUMENT:
        if (on.instrument) on.instrument(r.u32(), r.coats());
        break;
      case TAG.DESK:
        if (on.desk) {
          const list = [];
          for (let n = r.u32(); n > 0; n--) {
            const code = r.u32(), x = r.f64(), y = r.f64();
            list.push({ code, x, y, ax: r.f32(), ay: r.f32(), k: r.f32() });
          }
          on.desk(list);
        }
        break;
      case TAG.OVER:
        if (on.over) {
          const list = [];
          for (let n = r.u32(); n > 0; n--) {
            const code = r.u32(), ox = r.f64(), oy = r.f64();
            list.push({ code, ox, oy, coats: r.coats() });
          }
          on.over(list);
        }
        break;
    }
    at = end;
  }
}
