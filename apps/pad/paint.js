// Draws the scene on a canvas: the desk, then per layer its paper, its items and the tape over them, then the
// drafting instruments lying on top. Paths are built once per item version, in sheet units relative to the item's
// origin; panning and zooming only change the transform. Items outside the screen are skipped by their bounds.

import { decode } from './scene.js';
import { DESK, Grounds } from './ground.js';
import { build, draw } from './parts.js';
import { Instruments } from './desk.js';

export class Painter {
  constructor(canvas) {
    this.canvas = canvas;
    this.g = canvas.getContext('2d', { desynchronized: true });
    this.grounds = new Grounds(this.g);
    this.items = new Map(); // handle -> { sheet, ox, oy, parts, box }
    this.orders = new Map(); // sheet -> [handle]
    this.layers = [];
    this.draft = null;
    this.instruments = new Instruments(this.g);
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
        self.instruments.clear();
      },
      layers(list) {
        for (const l of list) l.over = build(l.over);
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
      instrument: (code, coats) => self.instruments.body(code, coats),
      desk: (poses) => self.instruments.place(poses),
      over: (figures) => self.instruments.point(figures),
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
    g.fillStyle = DESK;
    g.fillRect(0, 0, canvas.width, canvas.height);
    const see = this.visible();
    const px = 1 / Math.hypot(this.m[0], this.m[1]); // one CSS px in sheet units
    for (const layer of this.layers) {
      this.grounds.under(layer, this.m, this.dpr, canvas.width, canvas.height);
      const hidden = this.draft && this.draft.sheet === layer.sheet ? this.draft.hidden : null;
      for (const h of this.orders.get(layer.sheet) || []) {
        if (hidden && hidden.has(h)) continue;
        const it = this.items.get(h);
        if (!it) continue;
        const { box, ox, oy } = it;
        if (ox + box[2] < see[0] || ox + box[0] > see[2] || oy + box[3] < see[1] || oy + box[1] > see[3]) continue;
        this.paint(it, px);
      }
      if (layer.over.length) this.paint({ ox: layer.ox, oy: layer.oy, parts: layer.over }, px);
      if (this.draft && this.draft.sheet === layer.sheet) this.paint(this.draft, px);
    }
    this.instruments.frame(this.m, this.dpr);
  }

  paint({ ox, oy, parts }, px) {
    const [a, b, c, d, e, f] = this.m;
    const k = this.dpr;
    // The origin is added in f64 here; the paths hold small f32 offsets.
    this.g.setTransform(k * a, k * b, k * c, k * d, k * (a * ox + c * oy + e), k * (b * ox + d * oy + f));
    draw(this.g, parts, px);
  }
}
