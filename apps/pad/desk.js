// The drafting instruments (crates/sketchbook/src/instrument). Each body is kept as the pad sent it, in its own mm,
// and placed by its pose, so moving or turning one changes only a transform. What the pad points out over them (a
// held edge, a reading, the compass, the quick rule) comes in sheet units. The looks are drawn here and nowhere
// else: acrylic is a clear tint with a lit edge and a soft shadow on the paper; metal is shaded across each bar or
// lit across a round; engraving and marks are drawn as they come.

import { KIND, LOOK } from './scene.js';
import { build, draw } from './parts.js';

/** The shadow-casting copy is drawn this many device px off the canvas, so only its shadow lands on it. */
const AWAY = 1e5;
/** Shadows in CSS px (offset x, offset y, blur) and colour: acrylic lies flat, metal stands on it. */
const SHADOW = {
  [LOOK.ACRYLIC]: [2, 5, 9, 'rgba(32,44,52,.26)'],
  [LOOK.METAL]: [1.5, 3, 4, 'rgba(24,28,32,.34)'],
};
/** An acrylic edge in CSS px: a bright bevel under a fine tinted rim. */
const EDGE = [
  [2.4, 'rgba(255,255,255,.62)'],
  [0.8, 'rgba(58,92,106,.55)'],
];
/** Metal across a bar or a round: stops and how far each goes toward black (under 1) or white (over 1). */
const METAL = [
  [0, 0.66],
  [0.28, 1.32],
  [0.46, 1.08],
  [0.74, 0.84],
  [1, 0.6],
];

function tone(rgba, f) {
  const c = [rgba >>> 24, (rgba >>> 16) & 255, (rgba >>> 8) & 255].map((v) =>
    Math.round(f <= 1 ? v * f : v + (255 - v) * (f - 1)),
  );
  return `rgba(${c.join()},${((rgba & 255) / 255).toFixed(3)})`;
}

export class Instruments {
  constructor(g) {
    this.g = g;
    this.bodies = new Map(); // code -> coats in instrument mm
    this.desk = []; // poses, bottom first
    this.over = []; // figures in sheet units
  }

  clear() {
    this.bodies.clear();
    this.desk = [];
    this.over = [];
  }

  /** An instrument's body, kept until it is sent again. */
  body(code, coats) {
    this.bodies.set(code, coats.map((c) => this.coat(c)));
  }

  place(poses) {
    this.desk = poses;
  }

  point(figures) {
    this.over = figures.map((f) => ({ ...f, coats: f.coats.map((c) => this.coat(c)) }));
  }

  coat({ look, parts }) {
    const built = build(parts);
    if (look === LOOK.METAL) parts.forEach((p, i) => (built[i].fill = this.metal(p)));
    return { look, parts: built };
  }

  /** A bar is shaded across from its first corner to its last; anything else is lit across its box. */
  metal({ rgba, runs }) {
    const r = runs[0];
    let line;
    if (runs.length === 1 && r.length === 8) line = [r[0], r[1], r[6], r[7]];
    else {
      const xs = runs.flatMap((p) => [...p].filter((_, i) => i % 2 === 0));
      const ys = runs.flatMap((p) => [...p].filter((_, i) => i % 2 === 1));
      line = [Math.min(...xs), Math.max(...ys), Math.max(...xs), Math.min(...ys)];
    }
    const gr = this.g.createLinearGradient(...line);
    for (const [at, f] of METAL) gr.addColorStop(at, tone(rgba, f));
    return gr;
  }

  /** Draws the desk, then what is over it. `m` maps sheet units to CSS px; `dpr` is device px per CSS px. */
  frame(m, dpr) {
    const [a, b, c, d, e, f] = m;
    const px = 1 / Math.hypot(a, b);
    for (const p of this.desk) {
      const coats = this.bodies.get(p.code);
      if (!coats) continue;
      // The view after the pose: instrument mm to sheet units at k along the axis, then to the screen.
      const ka = p.k * p.ax, kb = p.k * p.ay;
      const t = [a * ka + c * kb, b * ka + d * kb, c * ka - a * kb, d * ka - b * kb, a * p.x + c * p.y + e, b * p.x + d * p.y + f];
      this.coats(coats, t, dpr, px / p.k);
    }
    for (const o of this.over) this.coats(o.coats, [a, b, c, d, a * o.ox + c * o.oy + e, b * o.ox + d * o.oy + f], dpr, px);
  }

  coats(coats, t, dpr, px) {
    const g = this.g;
    const set = (away) => g.setTransform(dpr * t[0], dpr * t[1], dpr * t[2], dpr * t[3], dpr * t[4] + away, dpr * t[5]);
    for (const { look, parts } of coats) {
      const bodies = parts.filter((p) => p.kind === KIND.RINGS);
      const shadow = SHADOW[look];
      if (shadow && bodies.length) {
        const [dx, dy, blur, colour] = shadow;
        g.save();
        // Light passes through acrylic: its shadow falls on the paper outside the body (and inside its holes) only.
        if (look === LOOK.ACRYLIC) {
          const outside = new Path2D();
          outside.rect(0, 0, g.canvas.width, g.canvas.height);
          const m = new DOMMatrix(t.map((v) => v * dpr));
          for (const p of bodies) outside.addPath(p.path, m);
          g.setTransform(1, 0, 0, 1, 0, 0);
          g.clip(outside, 'evenodd');
        }
        set(AWAY);
        g.shadowColor = colour;
        g.shadowBlur = blur * dpr;
        g.shadowOffsetX = dx * dpr - AWAY;
        g.shadowOffsetY = dy * dpr;
        g.fillStyle = '#000';
        for (const p of bodies) g.fill(p.path, 'evenodd');
        g.restore();
      }
      set(0);
      if (look === LOOK.METAL) {
        // Each part whole before the next, so a part laid over another covers its outline too.
        g.lineWidth = 0.6 * px;
        g.strokeStyle = 'rgba(28,32,36,.5)';
        for (const p of parts) {
          g.fillStyle = p.fill;
          g.fill(p.path, 'evenodd');
          g.stroke(p.path);
        }
        continue;
      }
      draw(g, parts, px);
      if (look === LOOK.ACRYLIC) {
        g.lineJoin = 'round';
        for (const [w, colour] of EDGE) {
          g.lineWidth = w * px;
          g.strokeStyle = colour;
          for (const p of bodies) g.stroke(p.path);
        }
      }
    }
  }
}
