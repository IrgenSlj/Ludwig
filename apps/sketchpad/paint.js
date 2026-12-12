// Draws the scene on a canvas. Paths are built once per item version, in sheet units relative to the item's
// origin; panning and zooming only change the transform. Items outside the screen are skipped by their bounds.

import { decode, KIND } from './scene.js';

/** The sheet's paper: a warm matte white, as the page around the keys. */
export const PAPER = '#F6F5F1';
/** Notes are set in this family; the note editor measures and shows text in it too. */
export const NOTE_FAMILY = 'ui-rounded, system-ui, sans-serif';
/** Note text is laid out at 100 px to the em and scaled, so small text keeps its outline. */
const EM = 100;
/** A note's line advance in em (crates/sketchbook/src/model.rs, NOTE_LINE) and its first baseline below the top. */
export const NOTE_LINE = 1.3;
const BASELINE = 1.0;

/** The paper with a faint fixed grain, as a pattern: the sheet reads as matte paper under the marks. */
function grain(g) {
  const n = 128;
  const tile = document.createElement('canvas');
  tile.width = tile.height = n;
  const t = tile.getContext('2d');
  const img = t.createImageData(n, n);
  const base = [0xf6, 0xf5, 0xf1];
  let seed = 0x2545f491;
  for (let i = 0; i < n * n; i++) {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
    const d = ((seed >>> 24) / 255 - 0.5) * 9;
    for (let k = 0; k < 3; k++) img.data[i * 4 + k] = base[k] + d;
    img.data[i * 4 + 3] = 255;
  }
  t.putImageData(img, 0, 0);
  return g.createPattern(tile, 'repeat');
}

function css(rgba) {
  return '#' + (rgba >>> 0).toString(16).padStart(8, '0');
}

/** One Path2D per part, ready to fill or stroke. */
function build(parts) {
  return parts.map(({ kind, rgba, width, runs, text }) => {
    if (kind === KIND.TEXT) return { kind, colour: css(rgba), frame: runs[0], lines: text.split('\n') };
    const path = new Path2D();
    for (const pts of runs) {
      if (kind === KIND.DOTS) {
        for (let k = 0; k < pts.length; k += 2) {
          path.moveTo(pts[k] + width, pts[k + 1]);
          path.arc(pts[k], pts[k + 1], width, 0, 2 * Math.PI);
        }
        continue;
      }
      path.moveTo(pts[0], pts[1]);
      for (let k = 2; k < pts.length; k += 2) path.lineTo(pts[k], pts[k + 1]);
      if (kind !== KIND.LINES) path.closePath();
    }
    return { kind, colour: css(rgba), width, path };
  });
}

export class Painter {
  constructor(canvas) {
    this.canvas = canvas;
    this.g = canvas.getContext('2d', { desynchronized: true });
    this.paper = grain(this.g) || PAPER;
    this.items = new Map(); // handle -> { sheet, ox, oy, parts, box }
    this.orders = new Map(); // sheet -> [handle]
    this.layers = [];
    this.draft = null;
    this.m = [1, 0, 0, -1, 0, 0];
    this.dpr = 1;
    this.dirty = true;
  }

  /** CSS size of the canvas; returns it for the pad's resize command. */
  fit() {
    const r = this.canvas.getBoundingClientRect();
    this.dpr = window.devicePixelRatio || 1;
    this.canvas.width = Math.round(r.width * this.dpr);
    this.canvas.height = Math.round(r.height * this.dpr);
    this.dirty = true;
    return { width: r.width, height: r.height };
  }

  /** Applies scene records. */
  apply(view) {
    const self = this;
    decode(view, {
      reset() {
        self.items.clear();
        self.orders.clear();
        self.draft = null;
      },
      layers(list) {
        self.layers = list;
      },
      remove(h) {
        self.items.delete(h);
      },
      upsert(h, sheet, ox, oy, parts, box) {
        self.items.set(h, { sheet, ox, oy, parts: build(parts), box });
      },
      order(sheet, handles) {
        self.orders.set(sheet, handles);
      },
      draft(sheet, ox, oy, parts, hidden) {
        self.draft = parts.length || hidden.size ? { sheet, ox, oy, parts: build(parts), hidden } : null;
      },
    });
    this.dirty = true;
  }

  setView(m) {
    this.m = m;
    this.dirty = true;
  }

  /** The screen in sheet units, as an axis-aligned box. */
  visible() {
    const [a, b, c, d, e, f] = this.m;
    const det = a * d - b * c;
    const w = this.canvas.width / this.dpr, h = this.canvas.height / this.dpr;
    const box = [Infinity, Infinity, -Infinity, -Infinity];
    for (const [sx, sy] of [[0, 0], [w, 0], [0, h], [w, h]]) {
      const x = (d * (sx - e) - c * (sy - f)) / det, y = (-b * (sx - e) + a * (sy - f)) / det;
      box[0] = Math.min(box[0], x), box[1] = Math.min(box[1], y);
      box[2] = Math.max(box[2], x), box[3] = Math.max(box[3], y);
    }
    return box;
  }

  /** Draws if anything changed since the last frame. */
  frame() {
    if (!this.dirty) return;
    this.dirty = false;
    const { g, canvas } = this;
    g.setTransform(1, 0, 0, 1, 0, 0);
    g.fillStyle = this.paper;
    g.fillRect(0, 0, canvas.width, canvas.height);
    const see = this.visible();
    const px = 1 / Math.hypot(this.m[0], this.m[1]); // one CSS px in sheet units
    for (const layer of this.layers) {
      if (layer.trace && layer.veil > 0) {
        g.setTransform(1, 0, 0, 1, 0, 0);
        g.globalAlpha = layer.veil;
        g.fillStyle = this.paper;
        g.fillRect(0, 0, canvas.width, canvas.height);
        g.globalAlpha = 1;
      }
      const hidden = this.draft && this.draft.sheet === layer.sheet ? this.draft.hidden : null;
      for (const h of this.orders.get(layer.sheet) || []) {
        if (hidden && hidden.has(h)) continue;
        const it = this.items.get(h);
        if (!it) continue;
        const { box, ox, oy } = it;
        if (ox + box[2] < see[0] || ox + box[0] > see[2] || oy + box[3] < see[1] || oy + box[1] > see[3]) continue;
        this.paint(it, px);
      }
      if (this.draft && this.draft.sheet === layer.sheet) this.paint(this.draft, px);
    }
  }

  /** Text set in the frame's em square: x along the line, y down the lines. */
  text({ colour, frame, lines }) {
    const g = this.g;
    const [x0, y0, x1, y1, x2, y2] = frame;
    g.save();
    g.transform((x1 - x0) / EM, (y1 - y0) / EM, (x2 - x0) / EM, (y2 - y0) / EM, x0, y0);
    g.fillStyle = colour;
    g.font = `${EM}px ${NOTE_FAMILY}`;
    g.textBaseline = 'alphabetic';
    lines.forEach((line, i) => g.fillText(line, 0, (i * NOTE_LINE + BASELINE) * EM));
    g.restore();
  }

  paint({ ox, oy, parts }, px) {
    const [a, b, c, d, e, f] = this.m;
    const k = this.dpr;
    // The origin is added in f64 here; the paths hold small f32 offsets.
    this.g.setTransform(k * a, k * b, k * c, k * d, k * (a * ox + c * oy + e), k * (b * ox + d * oy + f));
    for (const p of parts) {
      switch (p.kind) {
        case KIND.INK:
        case KIND.DOTS:
          this.g.fillStyle = p.colour;
          this.g.fill(p.path, 'nonzero');
          break;
        case KIND.RINGS:
          this.g.fillStyle = p.colour;
          this.g.fill(p.path, 'evenodd');
          break;
        case KIND.LINES:
          this.g.strokeStyle = p.colour;
          this.g.lineWidth = Math.max(p.width, 0.6 * px); // hatches stay visible zoomed out
          this.g.lineCap = 'round';
          this.g.stroke(p.path);
          break;
        case KIND.FRAME:
          this.g.strokeStyle = p.colour;
          this.g.lineWidth = px;
          this.g.setLineDash([4 * px, 3 * px]);
          this.g.stroke(p.path);
          this.g.setLineDash([]);
          break;
        case KIND.TEXT:
          this.text(p);
          break;
      }
    }
  }
}
