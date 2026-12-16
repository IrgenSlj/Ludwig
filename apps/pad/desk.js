// The drafting instruments (crates/sketchbook/src/instrument). Each body is kept as the pad sent it, in its own mm,
// and placed by its pose, so moving or turning one changes only a transform. What the pad points out over them (a
// held edge, a reading, the compass, the quick rule) comes in sheet units. The looks are drawn here and nowhere
// else: acrylic is a clear tint with a lit edge and a soft shadow on the paper; metal is shaded across each bar or
// lit across a round; engraving and marks are drawn as they come. A lens shows what lies beneath it enlarged, drawn
// again by the painter (`through`) inside a clip to its circle, under a tint, a darker rim and a glint. Seen through
// another lens, a lens shows its tint only. A liquid's light drifts slowly while it lies on the desk; with reduced
// motion it stays in its place.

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
/** A lens in CSS px terms: where its rim starts to darken (of its radius) and how dark; its glint's place and
 * strength. The light comes from the top left of the screen, as the shadows say. */
const LENS = {
  rim: 0.62,
  dark: 'rgba(20,30,40,.24)',
  glint: [-0.36, -0.4, 0.5],
  shine: 'rgba(255,255,255,.34)',
  // A thick glass edge: what lies beneath shows this much smaller through it, under a deeper tint, with a lit lip.
  thick: 0.7,
  deep: 'rgba(40,62,70,.16)',
  lip: 'rgba(255,255,255,.7)',
  shade: 'rgba(20,30,40,.3)',
  // A liquid's light: its glint wanders this far (of the radius) about its place, once round in `period` ms, while a
  // warm light thrown through it crosses the far side the other way.
  drift: 0.2,
  period: 14000,
  far: 'rgba(255,200,96,.36)',
};
/** Under reduced motion a liquid's light stays where it starts. */
const STILL = globalThis.matchMedia?.('(prefers-reduced-motion: reduce)');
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
    this.through = null; // (cx, cy, r, power, below): draws what lies beneath a lens, set by the painter
    this.now = 0; // ms, where a liquid's light is
  }

  /** Whether a liquid lies on the desk with its light moving, so the painter draws it again (about 15 times a second). */
  flowing() {
    return !STILL?.matches && this.desk.some((p) => this.bodies.get(p.code)?.some((c) => c.look === LOOK.LIQUID));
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

  /**
   * Draws the desk, then what is over it. `m` maps sheet units to CSS px; `dpr` is device px per CSS px. Through a
   * lens only the instruments below it are drawn (`upto`), and nothing over them.
   */
  frame(m, dpr, upto) {
    const [a, b, c, d, e, f] = m;
    const px = 1 / Math.hypot(a, b);
    const deep = upto !== undefined;
    if (!deep) this.now = STILL?.matches ? 0 : performance.now();
    for (let i = 0; i < (deep ? upto : this.desk.length); i++) {
      const p = this.desk[i];
      const coats = this.bodies.get(p.code);
      if (!coats) continue;
      // The view after the pose: instrument mm to sheet units at k along the axis, then to the screen.
      const ka = p.k * p.ax, kb = p.k * p.ay;
      const t = [a * ka + c * kb, b * ka + d * kb, c * ka - a * kb, d * ka - b * kb, a * p.x + c * p.y + e, b * p.x + d * p.y + f];
      this.coats(coats, t, dpr, px / p.k, deep ? -1 : i);
    }
    if (deep) return;
    for (const o of this.over) this.coats(o.coats, [a, b, c, d, a * o.ox + c * o.oy + e, b * o.ox + d * o.oy + f], dpr, px);
  }

  /** An instrument's coats under transform `t`; a lens on it shows the instruments under it, the first `below`
   * (-1: only its tint, as seen through another lens). */
  coats(coats, t, dpr, px, below = -1) {
    const g = this.g;
    const set = (away) => g.setTransform(dpr * t[0], dpr * t[1], dpr * t[2], dpr * t[3], dpr * t[4] + away, dpr * t[5]);
    for (const { look, parts } of coats) {
      if (look === LOOK.LENS || look === LOOK.LIQUID) {
        for (const p of parts) this.lens(p, t, dpr, below, look === LOOK.LIQUID);
        continue;
      }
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

  /**
   * One lens under transform `t`: what lies beneath it enlarged (and smaller through a thick edge), then its tint,
   * the edge's deeper tint and lit lip, its darker rim and its glint; a liquid's glint drifts, with a fainter light.
   */
  lens({ c: [x, y], r, power, edge, colour }, t, dpr, below, liquid) {
    const g = this.g;
    const s = Math.hypot(t[0], t[1]);
    const cx = t[0] * x + t[2] * y + t[4], cy = t[1] * x + t[3] * y + t[5], R = r * s;
    const I = edge > 0 ? R - edge * s : R;
    const [gx, gy, gr] = LENS.glint;
    const circle = (rad) => {
      g.beginPath();
      g.arc(cx, cy, rad, 0, 2 * Math.PI);
    };
    g.save();
    g.setTransform(dpr, 0, 0, dpr, 0, 0);
    circle(R);
    g.clip();
    if (below >= 0 && this.through) {
      if (I < R) {
        this.through(cx, cy, R, LENS.thick, below);
        g.setTransform(dpr, 0, 0, dpr, 0, 0);
        g.save();
        circle(I);
        g.clip();
      }
      this.through(cx, cy, I, power, below);
      if (I < R) g.restore();
      g.setTransform(dpr, 0, 0, dpr, 0, 0);
    }
    const shade = (fill) => {
      g.fillStyle = fill;
      g.fillRect(cx - R, cy - R, 2 * R, 2 * R);
    };
    shade(colour);
    if (I < R) {
      g.beginPath();
      g.arc(cx, cy, R, 0, 2 * Math.PI);
      g.arc(cx, cy, I, 0, 2 * Math.PI, true);
      g.fillStyle = LENS.deep;
      g.fill();
      g.lineWidth = 1.2;
      for (const [rad, style] of [
        [I, LENS.lip],
        [I + 1.2, LENS.shade],
      ]) {
        circle(rad);
        g.strokeStyle = style;
        g.stroke();
      }
    }
    // A liquid's surface tilts slowly on a figure of eight: its light runs one way, its shade the other.
    const a = (2 * Math.PI * this.now) / LENS.period, d = liquid ? LENS.drift : 0;
    const [dx, dy] = [d * Math.sin(a), d * 0.6 * Math.sin(2 * a)];
    const rim = g.createRadialGradient(cx - dx * R, cy - dy * R, LENS.rim * R, cx, cy, R);
    rim.addColorStop(0, 'rgba(20,30,40,0)');
    rim.addColorStop(1, LENS.dark);
    shade(rim);
    const light = (lx, ly, lr, colour) => {
      const glow = g.createRadialGradient(cx + lx * R, cy + ly * R, 0, cx + lx * R, cy + ly * R, lr * R);
      glow.addColorStop(0, colour);
      glow.addColorStop(1, 'rgba(255,255,255,0)');
      shade(glow);
    };
    if (liquid) light(-gx * 0.8 - dx, -gy * 0.8 - dy, gr * 0.9, LENS.far);
    light(gx + dx, gy + dy, gr, LENS.shine);
    g.restore();
  }
}
