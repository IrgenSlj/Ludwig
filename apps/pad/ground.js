// Paints a sheet's paper: its tone and tooth, the light it catches, its edge on the desk. The pad derives each
// layer's ground (crates/sketchbook/src/ground.rs); this file only draws what it says.

/** The desk the papers lie on, seen around a sheet cut to size. */
export const DESK = '#E3E5E8';
/** The fibre tile, in cells: fine noise with no feature to catch the eye, so its repeat stays unseen. */
const FIBRE = 131;
/**
 * The cloud tile, in cells: the soft mottle of the paper's formation. Its side is coprime with the fibre's, so the
 * two only line up again after FIBRE * CLOUD cells and the paper shows no grid.
 */
const CLOUD = 509;
/**
 * A cell of both tiles on the paper, mm: about a device pixel on a 2x screen at the first zoom. A pad sheet's units
 * are paper mm, so the tooth is the paper's and grows and shrinks with it.
 */
const CELL_MM = 0.13;

/**
 * The tiles' two scales at `s` device px per cell, and how far the finer has faded in: zooming in, each octave
 * grows to twice its size while the next finer one fades in under it, so the tooth scales with the paper without
 * ever being blown up more than 2x or shrunk below 1/2.
 */
function octaves(s) {
  const l = Math.log2(s), n = Math.floor(l);
  const big = s / 2 ** n;
  return [[big, 1 - (l - n)], [big / 2, l - n]];
}

/** A generator for the tooth: the same paper every visit. */
function lcg(seed) {
  let s = seed >>> 0;
  return () => {
    s = (Math.imul(s, 1664525) + 1013904223) >>> 0;
    return (s >>> 8) / 0x1000000;
  };
}

/** Fibre: brightness offsets in -0.5..0.5, one per device px. */
const FIBRES = (() => {
  const next = lcg(0x2545f491);
  return Float32Array.from({ length: FIBRE * FIBRE }, () => next() - 0.5);
})();

/** Cloud: density 0..1, two octaves of smooth value noise that wrap at the tile's edge. */
const CLOUDS = (() => {
  const next = lcg(0x9e3779b9);
  const ease = (t) => t * t * (3 - 2 * t);
  const octave = (cells) => {
    const lattice = Float32Array.from({ length: cells * cells }, next);
    const at = (i, j) => lattice[(j % cells) * cells + (i % cells)];
    const step = CLOUD / cells;
    return (x, y) => {
      const i = Math.floor(x / step), j = Math.floor(y / step);
      const u = ease(x / step - i), v = ease(y / step - j);
      const top = at(i, j) + (at(i + 1, j) - at(i, j)) * u;
      const bottom = at(i, j + 1) + (at(i + 1, j + 1) - at(i, j + 1)) * u;
      return top + (bottom - top) * v;
    };
  };
  const coarse = octave(4), fine = octave(11);
  const out = new Float32Array(CLOUD * CLOUD);
  for (let y = 0; y < CLOUD; y++) for (let x = 0; x < CLOUD; x++) out[y * CLOUD + x] = 0.6 * coarse(x, y) + 0.4 * fine(x, y);
  return out;
})();

/** A canvas of `side` px filled by `px(i)`, which returns [r, g, b, a] for pixel i. */
function tile(side, px) {
  const c = document.createElement('canvas');
  c.width = c.height = side;
  const t = c.getContext('2d');
  const img = t.createImageData(side, side);
  for (let i = 0; i < side * side; i++) img.data.set(px(i), i * 4);
  t.putImageData(img, 0, 0);
  return c;
}

/** Where the heights of a paper come from, by its number: the pad's (`relief`), once there is one. */
let relief = null;
export const reliefFrom = (of) => void (relief = of);
/** Number and light -> the light on the relief as a tile, one for all painters. */
const lit = new Map();

/** The light on a paper's hills, from the way `[x, y, up]`: a slope towards it is light, one away from it dark. Row 0 is the lowest. */
function lightOn(code, [lx, ly, up]) {
  if (!code || !relief) return null;
  const key = `${code}/${lx}/${ly}/${up}`;
  if (lit.has(key)) return lit.get(key);
  const high = relief(code);
  const side = Math.sqrt(high.length);
  const at = (x, y) => high[((y + side) % side) * side + ((x + side) % side)];
  const made = tile(side, (i) => {
    const x = i % side, y = Math.floor(i / side);
    const slope = (-Math.SQRT2 / up) * (lx * (at(x + 1, y) - at(x - 1, y)) + ly * (at(x, y + 1) - at(x, y - 1)));
    const v = slope > 0 ? 255 : 0;
    return [v, v, v, Math.min(36, Math.abs(slope) * (v ? 0.45 : 0.25))];
  });
  lit.set(key, made);
  return made;
}

export class Grounds {
  constructor(g) {
    this.g = g;
    this.tiles = new Map(); // tone and grain -> pattern
  }

  /**
   * The paper's fibre over its tone, as a repeating pattern of light and dark specks; one per tone and grain. A
   * speck moves the tone by up to (4 + 16 grain) / 2 levels, as far as white or black allow.
   */
  fibre(rgb, grain) {
    const key = `${rgb}/${Math.round(grain * 100)}`;
    let p = this.tiles.get(key);
    if (p !== undefined) return p;
    const tone = (((rgb >>> 16) & 255) + ((rgb >>> 8) & 255) + (rgb & 255)) / 3;
    const amp = 4 + 16 * grain;
    const c = tile(FIBRE, (i) => {
      const v = FIBRES[i] * amp;
      const a = v < 0 ? -v / Math.max(tone, 1) : v / Math.max(255 - tone, 1);
      const w = v < 0 ? 0 : 255;
      return [w, w, w, Math.round(Math.min(a, 1) * 255)];
    });
    p = this.g.createPattern(c, 'repeat');
    this.tiles.set(key, p);
    return p;
  }

  /** The light on the hills of a paper, as a repeating pattern; none for a smooth one. */
  hills(code, light) {
    const key = `hills/${code}/${light}`;
    if (this.tiles.has(key)) return this.tiles.get(key);
    const on = lightOn(code, light);
    const p = on && this.g.createPattern(on, 'repeat');
    if (p || !code) this.tiles.set(key, p);
    return p;
  }

  /**
   * The paper's formation as a cloud of denser fibre: darker on light paper, lighter (chalk dust) on dark. Its
   * strength is set when it is laid.
   */
  cloud(dark) {
    const key = dark ? 'cloud/dark' : 'cloud';
    let p = this.tiles.get(key);
    if (p) return p;
    const v = dark ? 255 : 0;
    p = this.g.createPattern(tile(CLOUD, (i) => [v, v, v, Math.round(CLOUDS[i] * 255)]), 'repeat');
    this.tiles.set(key, p);
    return p;
  }

  /** What fills the layer's outline on `g`, which is set to px of the canvas; its `path` is null for endless paper. Takes what `under` does. */
  outline(g, layer, [a, b, c, d, e, f], k, w, h) {
    const sx = k * (a * layer.ox + c * layer.oy + e), sy = k * (b * layer.ox + d * layer.oy + f);
    const s = layer.shape;
    const path = s.length ? new Path2D() : null;
    for (let i = 0; i < s.length; i += 2) {
      const x = sx + k * (a * s[i] + c * s[i + 1]), y = sy + k * (b * s[i] + d * s[i + 1]);
      i ? path.lineTo(x, y) : path.moveTo(x, y);
    }
    path?.closePath();
    g.setTransform(1, 0, 0, 1, 0, 0);
    return Object.assign(() => (path ? g.fill(path) : g.fillRect(0, 0, w, h)), { path });
  }

  /**
   * Lays the layer's paper under its items on `g`. `m` maps sheet units to CSS px, `k` is the device pixel ratio
   * and `w`, `h` the canvas in device px. Returns the projected outline, or null for endless paper.
   */
  under(g, layer, m, k, w, h) {
    const alpha = (layer.tone & 255) / 255;
    if (alpha <= 0) return;
    const [a, b, c, d, e, f] = m;
    // The layer's origin on the screen: the tooth moves with its paper.
    const sx = k * (a * layer.ox + c * layer.oy + e), sy = k * (b * layer.ox + d * layer.oy + f);
    const fill = this.outline(g, layer, m, k, w, h);
    const { path } = fill;
    const rgb = layer.tone >>> 8;
    if (path && layer.shadow) {
      g.save();
      g.shadowColor = `rgba(30,32,38,${0.26 * alpha})`;
      g.shadowBlur = 16 * k;
      g.shadowOffsetY = 3 * k;
      g.fillStyle = `rgba(${(rgb >>> 16) & 255},${(rgb >>> 8) & 255},${rgb & 255},${alpha})`;
      fill();
      g.restore();
    }
    g.fillStyle = `rgba(${(rgb >>> 16) & 255},${(rgb >>> 8) & 255},${rgb & 255},${alpha})`;
    fill();
    // The tooth lies on the paper: it moves, turns and scales with it, in two octaves (`octaves`).
    const unit = Math.hypot(a, b) || 1;
    const fibre = this.fibre(rgb, layer.grain);
    const hills = this.hills(layer.relief, layer.light);
    const cloud = layer.grain > 0 ? this.cloud(layer.dark) : null;
    for (const [q, weight] of octaves(k * unit * CELL_MM)) {
      if (weight <= 0) continue;
      const at = new DOMMatrix([(a / unit) * q, (b / unit) * q, (c / unit) * q, (d / unit) * q, sx, sy]);
      if (fibre) {
        fibre.setTransform(at);
        g.globalAlpha = alpha * weight;
        g.fillStyle = fibre;
        fill();
      }
      if (hills) {
        // A hill is a few px wide: its cells are half as large as those of the fibre.
        hills.setTransform(at.scale(0.5));
        g.globalAlpha = alpha * weight;
        g.fillStyle = hills;
        fill();
      }
      if (cloud) {
        cloud.setTransform(at);
        // Up to about 6 of 255 levels at full grain.
        g.globalAlpha = alpha * weight * (0.006 + 0.02 * layer.grain);
        g.fillStyle = cloud;
        fill();
      }
    }
    g.globalAlpha = alpha;
    if (layer.sheen > 0) {
      // Light from the upper left, as a window over the desk: it stays with the screen, not the paper.
      const lit = g.createLinearGradient(0, 0, w, h);
      lit.addColorStop(0, `rgba(255,255,255,${0.55 * layer.sheen})`);
      lit.addColorStop(0.42, 'rgba(255,255,255,0)');
      lit.addColorStop(0.78, `rgba(255,255,255,${0.14 * layer.sheen})`);
      lit.addColorStop(1, 'rgba(255,255,255,0)');
      g.fillStyle = lit;
      fill();
    }
    g.globalAlpha = 1;
    if (path && !layer.shadow) {
      g.strokeStyle = layer.dark ? 'rgba(255,255,255,.18)' : 'rgba(30,32,38,.2)';
      g.lineWidth = k;
      g.stroke(path);
    }
    return path;
  }
}
