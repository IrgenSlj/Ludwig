// Draws the scene on a canvas: the desk, then per layer its paper, its items and the tape over them, then the
// drafting instruments lying on top. Paths are built once per item version, in sheet units relative to the item's
// origin; panning and zooming only change the transform. Items outside the screen are skipped by their bounds. A
// paper ground shown less than opaque is drawn on a second canvas and laid on at its opacity. The ink keeps
// its own opacity. A layer's shift moves its whole drawing without resending it. A lens on
// an instrument shows what lies beneath it drawn again, enlarged about its centre and clipped to it (`through`).

import { decode } from './scene.js';
import { DESK, Grounds } from './ground.js';
import { build, draw } from './parts.js';
import { Instruments } from './desk.js';

export class Painter {
  constructor(canvas) {
    this.canvas = canvas;
    this.g = canvas.getContext('2d', { desynchronized: true });
    this.off = document.createElement('canvas'); // a layer below full opacity
    this.og = this.off.getContext('2d');
    this.grounds = new Grounds(this.g);
    this.items = new Map(); // handle -> { sheet, ox, oy, parts, box }
    this.orders = new Map(); // sheet -> [handle]
    this.layers = [];
    this.draft = null;
    this.instruments = new Instruments(this.g);
    this.instruments.through = (cx, cy, r, power, below) => this.through(cx, cy, r, power, below);
    this.m = [1, 0, 0, -1, 0, 0];
    this.dpr = 1;
    this.dirty = true;
    this.screenLive = false;
  }

  /** CSS size of the canvas; returns it for the pad's resize command. */
  fit() {
    const r = this.canvas.getBoundingClientRect();
    this.dpr = window.devicePixelRatio || 1;
    this.canvas.width = Math.round(r.width * this.dpr);
    this.canvas.height = Math.round(r.height * this.dpr);
    this.off.width = this.canvas.width;
    this.off.height = this.canvas.height;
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

  screen(live) {
    this.screenLive = live;
    this.dirty = true;
    this.frame();
  }

  desk(x, y, w, h) {
    const { g } = this;
    g.setTransform(1, 0, 0, 1, 0, 0);
    if (this.screenLive) g.clearRect(x, y, w, h);
    else {
      g.fillStyle = this.plotVideo ? '#F6F5F1' : DESK;
      g.fillRect(x, y, w, h);
      if (this.plotVideo) {
        const { videoWidth: vw, videoHeight: vh } = this.plotVideo;
        const cw = this.canvas.width, ch = this.canvas.height, k = Math.min(cw / vw, ch / vh);
        g.drawImage(this.plotVideo, (cw - vw * k) * 0.5, (ch - vh * k) * 0.5, vw * k, vh * k);
      }
    }
  }

  /** Plots the committed viewport with the same renderer into a separate canvas. */
  plot(canvas, withInstruments, video) {
    canvas.width = this.canvas.width;
    canvas.height = this.canvas.height;
    if (!canvas.width || !canvas.height) return;
    const snapshot = new Painter(canvas);
    snapshot.off.width = canvas.width;
    snapshot.off.height = canvas.height;
    const { m, dpr, layers, items, orders } = this;
    Object.assign(snapshot, { m, dpr, layers, items, orders });
    if (this.screenLive && !video.hidden && video.videoWidth && video.videoHeight && video.readyState >= 2) {
      snapshot.plotVideo = video;
    }
    if (withInstruments) {
      snapshot.instruments.bodies = this.instruments.bodies;
      snapshot.instruments.desk = this.instruments.desk;
    }
    snapshot.frame();
    // Print the rendered pixels so the browser's PDF renderer preserves the canvas textures and blends.
    const { width, height } = canvas;
    const pixels = snapshot.g.getImageData(0, 0, width, height);
    canvas.width = width;
    snapshot.g.putImageData(pixels, 0, 0);
  }

  /** A screen box (CSS px, the whole screen by default) seen through view `m`, in sheet units, axis-aligned. */
  visible(m, [x0, y0, x1, y1] = [0, 0, this.canvas.width / this.dpr, this.canvas.height / this.dpr]) {
    const [a, b, c, d, e, f] = m;
    const det = a * d - b * c;
    const box = [Infinity, Infinity, -Infinity, -Infinity];
    for (const [sx, sy] of [[x0, y0], [x1, y0], [x0, y1], [x1, y1]]) {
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
    const { canvas } = this;
    this.desk(0, 0, canvas.width, canvas.height);
    this.sheets(this.m, this.visible(this.m));
    this.instruments.frame(this.m, this.dpr);
  }

  /** Every layer seen through view `m`, skipping what lies outside `see` (sheet units). */
  sheets(m, see) {
    const px = 1 / Math.hypot(m[0], m[1]); // one CSS px in sheet units
    for (const layer of this.layers) this.layer(this.g, layer, m, see, px);
  }

  ground(layer, m) {
    if (!layer.opacity) return;
    const { g, og, canvas, dpr } = this;
    const faded = layer.opacity < 1;
    const lg = faded ? og : g;
    if (faded) {
      lg.setTransform(1, 0, 0, 1, 0, 0);
      lg.clearRect(0, 0, canvas.width, canvas.height);
    }
    this.grounds.under(lg, layer, m, dpr, canvas.width, canvas.height);
    if (faded) {
      g.setTransform(1, 0, 0, 1, 0, 0);
      g.globalAlpha = layer.opacity;
      g.drawImage(this.off, 0, 0);
      g.globalAlpha = 1;
    }
  }

  /**
   * What lies beneath a lens of radius `r` CSS px about (cx, cy), `power` times larger: the desk, the sheets and the
   * instruments below it (the first `below`), drawn again through the view scaled about the lens's centre. The
   * caller has clipped to the lens.
   */
  through(cx, cy, r, power, below) {
    const { dpr } = this;
    const [a, b, c, d, e, f] = this.m;
    const m = [a * power, b * power, c * power, d * power, cx + (e - cx) * power, cy + (f - cy) * power];
    this.desk(dpr * (cx - r), dpr * (cy - r), 2 * dpr * r, 2 * dpr * r);
    this.sheets(m, this.visible(m, [cx - r, cy - r, cx + r, cy + r]));
    this.instruments.frame(m, dpr, below);
  }

  /** One layer on `g` through view `view`: its paper, its items, the tape over them and the draft, moved by the
   * layer's shift. */
  layer(g, layer, view, see, px) {
    const [sx, sy] = layer.shift;
    const [a, b, c, d, e, f] = view;
    const m = sx || sy ? [a, b, c, d, e + a * sx + c * sy, f + b * sx + d * sy] : view;
    const box = sx || sy ? [see[0] - sx, see[1] - sy, see[2] - sx, see[3] - sy] : see;
    this.ground(layer, m);
    const hidden = this.draft && this.draft.sheet === layer.sheet ? this.draft.hidden : null;
    for (const h of this.orders.get(layer.sheet) || []) {
      if (hidden && hidden.has(h)) continue;
      const it = this.items.get(h);
      if (!it) continue;
      const { box: b0, ox, oy } = it;
      if (ox + b0[2] < box[0] || ox + b0[0] > box[2] || oy + b0[3] < box[1] || oy + b0[1] > box[3]) continue;
      this.paint(g, m, it, px);
    }
    if (layer.over.length && layer.opacity) {
      g.globalAlpha = layer.opacity;
      this.paint(g, m, { ox: layer.ox, oy: layer.oy, parts: layer.over }, px);
      g.globalAlpha = 1;
    }
    if (this.draft && this.draft.sheet === layer.sheet) this.paint(g, m, this.draft, px);
  }

  paint(g, [a, b, c, d, e, f], { ox, oy, parts }, px) {
    const k = this.dpr;
    // The origin is added in f64 here; the paths hold small f32 offsets.
    g.setTransform(k * a, k * b, k * c, k * d, k * (a * ox + c * oy + e), k * (b * ox + d * oy + f));
    draw(g, parts, px);
  }
}
