// Paper and tape build the surface beneath the marks. An opaque sheet covers lower marks inside its outline.
// Visible marks keep their own alpha as translucent surfaces change. Paths are cached per item version in
// sheet units. Panning, zooming and moving a sheet only change their transforms. The same painter composes
// the viewport, a plot and the view through an instrument's lens.

import { KIND, decode } from './scene.js';
import { DESK, Grounds } from './ground.js';
import { build, draw } from './parts.js';
import { Instruments } from './desk.js';
import { zeroCross } from './zerocross.js';
import { Runs, inCells } from './dry.js';
import { fitsFull } from './picture3d.js';

/** The box of a canvas, given in CSS px of which each is `k` of its own, on the paper's white. */
export function cutOut(canvas, box, k) {
  const [x, y, width, height] = box.map((n) => Math.round(n * k));
  const cut = Object.assign(document.createElement('canvas'), { width, height });
  const g = cut.getContext('2d');
  g.fillStyle = '#FBFCFE';
  g.fillRect(0, 0, width, height);
  g.drawImage(canvas, x, y, width, height, 0, 0, width, height);
  return cut;
}

/** The marks of a drawing seen through dark paper: a light wash that leaves them some of their colour. */
const UNDER_DARK = 'rgba(226,234,246,.8)';

const isDry = (part) => part.kind === KIND.DRY;

export class Painter {
  constructor(canvas) {
    this.canvas = canvas;
    this.g = canvas.getContext('2d', { desynchronized: true });
    this.off = document.createElement('canvas'); // shared scratch for paper blending and ink
    this.og = this.off.getContext('2d');
    this.grounds = new Grounds(this.g);
    this.faint = null; // the marks of a sketch that is fainter, on their way
    this.items = new Map(); // handle -> { sheet, ox, oy, parts, box }
    this.orders = new Map(); // sheet -> [handle]
    this.dry = new Set(); // the handles of items that a stick drew
    this.runs = new Runs();
    this.steps = new Map(); // sheet -> what `inSteps` made of it
    this.layers = [];
    this.draft = null;
    /** More of the draft, on other sheets. */
    this.aside = [];
    this.instruments = new Instruments(this.g);
    this.instruments.through = (cx, cy, r, power, below) => this.through(cx, cy, r, power, below);
    this.m = [1, 0, 0, -1, 0, 0];
    this.dpr = 1;
    this.dirty = true;
    this.screenLive = false;
    this.pictures = null; // kept pictures' bitmaps (pictures.js), set by the page
    this.names = null; // those of the building's grid (gridnames.js), set by the page
    this.zero = null; // where the drawing has 0,0,0 and its axes (zerocross.js), set by the page; a snapshot has none
    this.model = null; // what draws the model under a sketch over it or a drawing of it (under3d.js), set by the page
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
    this.steps.clear();
    decode(view, {
      reset() {
        self.items.clear();
        self.dry.clear();
        self.orders.clear();
        self.draft = null;
        self.aside = [];
        self.instruments.clear();
      },
      layers(list) {
        for (const l of list) l.over = build(l.over);
        self.layers = list;
        self.runs.keep(new Set(list.map((l) => l.sheet)));
      },
      remove(h) {
        self.items.delete(h);
        self.dry.delete(h);
      },
      upsert(h, sheet, ox, oy, parts, box, hatch) {
        self.items.set(h, { sheet, ox, oy, parts: build(parts), box, hatch });
        self.dry[parts.some(isDry) ? 'add' : 'delete'](h);
      },
      order(sheet, handles) {
        self.orders.set(sheet, handles);
      },
      draft(sheet, ox, oy, parts, hidden) {
        self.draft = parts.length || hidden.size ? { sheet, ox, oy, parts: build(parts), hidden } : null;
        self.aside = [];
      },
      aside(sheet, ox, oy, parts) {
        self.aside.push({ sheet, ox, oy, parts: build(parts) });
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

  /** What shows in `box` (CSS px) behind the sketch in hand, as one sees it through its paper: a picture of the part that the paper
   * covers, and with `w` px in it its `place` on the sheet. Nothing without a sketch in hand, or where none of it is in sight. */
  behind([x, y, w, h], video) {
    const { layers, orders, m: [a, b, c, d, e, f] } = this;
    const own = layers.find((l) => l.inHand && l.trace);
    if (!own) return null;
    const [xs, ys] = [[], []];
    for (let i = 0; i < own.shape.length; i += 2) {
      const [u, v] = [own.ox + own.shape[i], own.oy + own.shape[i + 1]];
      xs.push(a * u + c * v + e);
      ys.push(b * u + d * v + f);
    }
    const [left, top] = [Math.max(x, Math.min(...xs)), Math.max(y, Math.min(...ys))].map((n) => (Number.isFinite(n) ? n : 0));
    const across = Math.min(x + w, Math.max(...xs)) - left, tall = Math.min(y + h, Math.max(...ys)) - top;
    if (!(across >= 1 && tall >= 1)) return null;
    const seen = document.createElement('canvas');
    this.plot(seen, false, video, {
      layers: [...layers.slice(0, layers.indexOf(own)), { ...own, over: [] }], names: null,
      orders: new Map([...orders].filter(([sheet]) => sheet !== own.sheet)),
    });
    // Back from the screen to the sheet: where its corner lies there, and one px of it to the right.
    const back = (p, q) => [d * p - c * q, a * q - b * p].map((n) => n / (a * d - b * c));
    const place = (w) => [...back(across / w, 0), ...back(left - e, top - f)];
    return { canvas: cutOut(seen, [left, top, across, tall], this.dpr), place };
  }

  /** What shows in `box` (CSS px) in full, `wide` px: each line as fine as that many px show it, and the model under it painted for it (`Beneath.full`). */
  async full([x, y, w, h], wide, video, how) {
    const k = wide / w;
    const size = [wide, Math.round(h * k)];
    const why = fitsFull(...size);
    if (why) throw new Error(why);
    const [a, b, c, d, e, f] = this.m;
    const m = [a, b, c, d, e - x, f - y];
    const { names } = this;
    const seen = document.createElement('canvas');
    const model = await this.model?.full?.(this.visible(m, [0, 0, w, h]), k * Math.hypot(a, b), how);
    if (this.model && model === null) return null;
    const beside = ([l, t, r, b]) => [l - x, t - y, r - x, b - y];
    this.plot(seen, false, video, {
      m, dpr: k, model: model ?? this.model,
      names: names?.room && Object.assign(Object.create(names), { room: beside(names.room), taken: [], next: () => {} }),
    }, size);
    return seen;
  }

  /** Plots the committed viewport with the same renderer into a separate canvas of its size, or another; `but` is what differs in it. */
  plot(canvas, withInstruments, video, but = {}, [wide, high] = [this.canvas.width, this.canvas.height]) {
    canvas.width = wide;
    canvas.height = high;
    if (!canvas.width || !canvas.height) return;
    const snapshot = new Painter(canvas);
    snapshot.off.width = canvas.width;
    snapshot.off.height = canvas.height;
    const { m, dpr, layers, items, orders, dry, names, model } = this;
    Object.assign(snapshot, { m, dpr, layers, items, orders, dry, names, model, plotting: true, runs: this.runs.lend(), ...but });
    if (this.screenLive && !video.hidden && video.videoWidth && video.videoHeight && video.readyState >= 2) {
      snapshot.plotVideo = video;
    }
    if (withInstruments) {
      snapshot.instruments.bodies = this.instruments.bodies;
      snapshot.instruments.desk = this.instruments.desk;
    }
    snapshot.frame();
    snapshot.runs.keep(new Set());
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

  /** Whether the next frame differs with time alone (a liquid's light moving on the desk). */
  flowing() {
    return this.instruments.flowing();
  }

  /** Marks the view to be drawn again. */
  again() {
    this.steps.clear();
    this.dirty = true;
  }

  /** Draws if anything changed since the last frame. */
  frame() {
    if (!this.dirty) return;
    this.dirty = false;
    const { canvas } = this;
    this.desk(0, 0, canvas.width, canvas.height);
    this.sheets(this.m, this.visible(this.m));
    this.names?.draw(this.g, this.m, this.dpr);
    this.instruments.frame(this.m, this.dpr);
  }

  /** Compose the paper stack first, with an independent ink pass for overlapping sheets. */
  sheets(m, see) {
    const { g, og, canvas, layers } = this;
    this.model?.draw(g, m, this.dpr, m === this.m ? see : null);
    const px = 1 / Math.hypot(m[0], m[1]); // one CSS px in sheet units
    const base = layers.findLastIndex(layer => layer.covers && !layer.shape.length);
    const shown = layers.slice(Math.max(0, base));
    const passes = shown.map(layer => {
      const [sx, sy] = layer.shift;
      const [a, b, c, d, e, f] = m;
      const view = sx || sy ? [a, b, c, d, e + a * sx + c * sy, f + b * sx + d * sy] : m;
      const box = sx || sy ? [see[0] - sx, see[1] - sy, see[2] - sx, see[3] - sy] : see;
      this.fades(g, layer, view, false);
      const outline = this.ground(layer, view);
      if (layer.over.length && layer.opacity) {
        g.globalAlpha = layer.opacity;
        this.paint(g, view, { ox: layer.ox, oy: layer.oy, parts: layer.over }, px);
        g.globalAlpha = 1;
      }
      return { layer, view, box, outline };
    });
    if (this.zero) zeroCross(g, m, this.dpr, this.zero);
    if (passes.length === 0) return;
    if (passes.length === 1) {
      const { layer, view, box, outline } = passes[0];
      this.ink(g, layer, view, box, px, outline);
      return;
    }

    // Ground blending has finished using the scratch canvas. Mask lower ink only under opaque paper,
    // using the same projected outline as the paper pass, then add each sheet's own marks.
    og.setTransform(1, 0, 0, 1, 0, 0);
    og.clearRect(0, 0, canvas.width, canvas.height);
    let pale = false; // whether the marks so far are light, as on dark paper
    for (const { layer, view, box, outline } of passes) {
      if (layer.covers && outline) {
        og.save();
        og.setTransform(1, 0, 0, 1, 0, 0);
        og.globalCompositeOperation = 'destination-out';
        og.fillStyle = '#000';
        og.fill(outline);
        og.restore();
      }
      this.fades(og, layer, view, true);
      this.turns(og, layer, view, pale);
      pale = layer.dark;
      this.ink(og, layer, view, box, px, outline);
    }
    g.setTransform(1, 0, 0, 1, 0, 0);
    g.drawImage(this.off, 0, 0);
  }

  /** The marks of a layer. Those of a fainter sketch grow faint as one, so that where two cross it is no darker. */
  ink(g, layer, ...how) {
    if (!layer.trace || layer.opacity === 1) return this.marks(g, layer, ...how);
    if (!layer.opacity) return;
    const { width, height } = this.canvas;
    this.faint ??= document.createElement('canvas');
    if (this.faint.width !== width || this.faint.height !== height) Object.assign(this.faint, { width, height });
    const own = this.faint.getContext('2d');
    own.setTransform(1, 0, 0, 1, 0, 0);
    own.clearRect(0, 0, width, height);
    this.marks(own, layer, ...how);
    g.setTransform(1, 0, 0, 1, 0, 0);
    g.globalAlpha = layer.opacity;
    g.drawImage(this.faint, 0, 0);
    g.globalAlpha = 1;
  }

  /** Makes what lies below a sketch as faint as the sketch says, where the sketch lies: papers and the model under a wash of its own paper,
   * and with `marks` the marks there are so far. */
  fades(g, layer, m, marks) {
    if (layer.below === 1) return;
    g.save();
    const fill = this.grounds.outline(g, layer, m, this.dpr, this.canvas.width, this.canvas.height);
    g.globalAlpha = 1 - layer.below;
    if (marks) g.globalCompositeOperation = 'destination-out';
    g.fillStyle = `#${(layer.tone >>> 8).toString(16).padStart(6, '0')}`;
    fill();
    g.restore();
  }

  /** Where a sketch on dark paper lies over dark marks, those show light, as its own do. */
  turns(g, layer, m, pale) {
    if (!layer.trace || !layer.dark || pale) return;
    g.save();
    const fill = this.grounds.outline(g, layer, m, this.dpr, this.canvas.width, this.canvas.height);
    g.globalCompositeOperation = 'source-atop';
    g.fillStyle = UNDER_DARK;
    fill();
    g.restore();
  }

  ground(layer, m) {
    // A live screen lies under the canvas, or the model under the drawing: paper without an end is left out, as it would hide all of it.
    const clear = (this.screenLive || this.plotVideo || this.model) && layer.covers && !layer.shape.length;
    if (!layer.opacity || clear) return;
    const { g, og, canvas, dpr } = this;
    const faded = layer.opacity < 1;
    const lg = faded ? og : g;
    if (faded) {
      lg.setTransform(1, 0, 0, 1, 0, 0);
      lg.clearRect(0, 0, canvas.width, canvas.height);
    }
    const outline = this.grounds.under(lg, layer, m, dpr, canvas.width, canvas.height);
    if (faded) {
      g.setTransform(1, 0, 0, 1, 0, 0);
      g.globalAlpha = layer.opacity;
      g.drawImage(this.off, 0, 0);
      g.globalAlpha = 1;
    }
    return outline;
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

  /** The marks of a sheet and its draft, in order, where a stick or a wet brush drew some: `{ it }` to paint by itself, or a run of them as
   * `{ parts, its, cell, alpha, on, wet, cut, laid }`. Null for a sheet of ink alone. */
  inSteps({ sheet, tooth, light }) {
    const known = this.steps.get(sheet);
    if (known !== undefined) return known;
    const drafts = [this.draft, ...this.aside].filter((d) => d?.sheet === sheet);
    const hidden = this.draft?.sheet === sheet ? this.draft.hidden : null;
    const order = (this.orders.get(sheet) ?? []).filter((h) => !hidden?.has(h));
    let steps = null;
    if (order.some((h) => this.dry.has(h)) || drafts.some((d) => d.parts.some(isDry))) {
      steps = [];
      for (const it of [...order.map((h) => this.items.get(h)).filter(Boolean), ...drafts]) this.step(it, steps);
      this.runs.fit(sheet, tooth, light, steps.filter((s) => s.parts));
    }
    this.steps.set(sheet, steps);
    return steps;
  }

  /** Adds an item to the steps: sticks go on with the run before them, and washes too, if nothing lies between. */
  step(it, steps) {
    for (const part of it.parts) {
      const end = steps.at(-1);
      if (part.rubs) {
        // A rubber goes over all that lies on its layer, under ink too, and leaves nothing of its own.
        for (const s of steps) if (s.parts && !s.wet && s.on === part.on) s.parts.push(inCells(part, s.cell)), s.its.push(it);
      } else if (!isDry(part)) {
        if (end?.of === it && end.it) end.it.parts.push(part);
        else steps.push({ of: it, it: { ...it, parts: [part] } });
      } else if (end?.parts && !end.wet === !part.wet && end.cell === part.cell && end.alpha === part.alpha && end.on === part.on) {
        end.parts.push(part), end.its.push(it);
        end.cut ||= part.cut;
      } else {
        steps.push({ parts: [part], its: [it], cell: part.cell, alpha: part.alpha, on: part.on, wet: part.wet, cut: part.cut, laid: null });
      }
    }
  }

  /** A run of sticks: its paint, and a plain line for each that is not in it yet. */
  sticks(g, m, { parts, its, alpha, cut, laid }, px, outline) {
    const plain = (p, i) => !p.rubs && this.paint(g, m, { ...its[i], parts: [p] }, px, outline);
    if (!laid) return parts.forEach(plain);
    g.save();
    g.setTransform(1, 0, 0, 1, 0, 0);
    if (cut && outline) g.clip(outline);
    g.globalAlpha *= alpha;
    laid.draw(g, m, this.dpr);
    g.restore();
    parts.forEach((p, i) => laid.lacks(p) && plain(p, i));
  }

  /** Committed marks and the transient draft on this sheet, its cut ink inside the paper's `outline`. */
  marks(g, layer, m, box, px, outline) {
    const steps = this.inSteps(layer);
    const far = ({ box: b0, ox, oy }) => b0 && (ox + b0[2] < box[0] || ox + b0[0] > box[2] || oy + b0[3] < box[1] || oy + b0[1] > box[3]);
    if (steps) {
      const thin = layer.thin && !this.plotting;
      for (const step of steps) {
        if (step.parts) this.sticks(g, m, step, px, outline);
        else if (!far(step.it)) this.paint(g, m, step.it, px, outline, thin);
      }
      return;
    }
    const hidden = this.draft && this.draft.sheet === layer.sheet ? this.draft.hidden : null;
    const thin = layer.thin && !this.plotting;
    for (const h of this.orders.get(layer.sheet) || []) {
      if (hidden && hidden.has(h)) continue;
      const it = this.items.get(h);
      if (!it || far(it)) continue;
      this.paint(g, m, it, px, outline, thin);
    }
    if (this.draft && this.draft.sheet === layer.sheet) this.paint(g, m, this.draft, px, outline, thin);
    for (const more of this.aside) if (more.sheet === layer.sheet) this.paint(g, m, more, px, outline, thin);
  }

  paint(g, [a, b, c, d, e, f], { ox, oy, parts, hatch }, px, outline, thin) {
    const k = this.dpr;
    // The origin is added in f64 here; the paths hold small f32 offsets.
    g.setTransform(k * a, k * b, k * c, k * d, k * (a * ox + c * oy + e), k * (b * ox + d * oy + f));
    // A construction line is on the screen alone.
    const shown = this.plotting ? parts.filter((p) => p.kind !== KIND.ENDLESS) : parts;
    draw(g, shown, px, this.pictures, outline, thin, thin && hatch);
  }
}
