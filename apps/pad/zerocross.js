// The red cross at 0,0,0 (V417): the axes of the model, x and y and the upright, each a line on its one side, dashes on the other, and its
// letter at the end of the line. It is as large at every zoom and its letters stand upright. A drawing has the two axes that are seen
// there, on the paper under what is drawn; 3D has all three, hidden by what stands before them. It is painted for the window alone: no
// picture, print or file has it.

const LINE = 14;
const DASHES = [[0, 4], [6.5, 9.5], [12, 15]];
/** From the end of the line to the middle of the letter, px. */
const LETTER = 7;
/** How wide its strokes are, px: thin (V417, and thinner at the owner's word). */
const WIDE = 1;
/** An axis in 3D that shows shorter than this share of itself is seen from its end, and is left out. */
const END_ON = 0.17;
/** The edges of the depth that it stands in: right on them it would not be painted, as only what lies before the ground of the view is. */
const DEEPEST = 1 - 1e-5;
/** What is nearer to the eye than this is not seen (`w` of clip space). */
const NEAR = 0.01;
/** The strokes of each letter about its middle, px to the right and down. */
const LETTERS = {
  X: [[-2.5, 3, 2.5, -3], [-2.5, -3, 2.5, 3]],
  Y: [[-2.5, -3, 0, 0], [2.5, -3, 0, 0], [0, 0, 0, 3]],
  Z: [[-2.5, -3, 2.5, -3], [2.5, -3, -2.5, 3], [-2.5, 3, 2.5, 3]],
};

let red;

/** The strokes of one axis from `[left, top]`, px, each from `[x, y, along]` to another; `[across, down]` is the way it runs, one long
 * but for how much shorter it shows, and `along` how far up the axis a place lies. */
function strokes(name, [left, top], [across, down]) {
  const long = Math.hypot(across, down);
  const at = (n) => [left + across * n, top + down * n, n];
  const [mx, my] = [left + across * LINE + (across / long) * LETTER, top + down * LINE + (down / long) * LETTER];
  const letter = LETTERS[name].map(([x0, y0, x1, y1]) => [[mx + x0, my + y0, LINE], [mx + x1, my + y1, LINE]]);
  return [[at(0), at(LINE)], ...DASHES.map(([from, to]) => [at(-from), at(-to)]), ...letter];
}

/** Paints it on `g`, which has `dpr` px of its own for each CSS px, in the view `m`; `zero` is what the pad says of the sheet. */
export function zeroCross(g, [a, b, c, d, e, f], dpr, { at: [x, y], axes }) {
  red ??= getComputedStyle(document.documentElement).getPropertyValue('--mark-red').trim();
  // On whole px of the screen, or a line so thin would lie half on each of two.
  const wide = Math.max(1, Math.round(WIDE * dpr));
  const zero = [a * x + c * y + e, b * x + d * y + f].map((n) => (Math.round(n * dpr - wide / 2) + wide / 2) / dpr);
  g.save();
  g.setTransform(dpr, 0, 0, dpr, 0, 0);
  g.setLineDash([]);
  g.globalAlpha = 1;
  g.globalCompositeOperation = 'source-over';
  g.strokeStyle = red;
  g.lineWidth = wide / dpr;
  g.lineCap = 'butt';
  g.beginPath();
  for (const { name, way: [u, v] } of axes) {
    const way = [a * u + c * v, b * u + d * v];
    const long = Math.hypot(...way);
    for (const [from, to] of strokes(name, zero, way.map((n) => n / long))) g.moveTo(from[0], from[1]), g.lineTo(to[0], to[1]);
  }
  g.stroke();
  g.restore();
}

/** The corners in clip space of the triangles that paint it in a view of 3D `[w, h]` px large that sees the model by the 16 numbers
 * `m` in columns; null where it does not show. `open`: a section cuts the view, and what stands before that is gone. */
export function standing(m, [w, h], open) {
  const [x, y, z, k] = m.slice(12);
  const deep = z / k;
  if (!(k > NEAR) || (open && deep < -1)) return null;
  const zero = [((x / k + 1) * w) / 2, ((1 - y / k) * h) / 2];
  // How many px a mm is there that lies across the look.
  const px = (Math.hypot(m[0], m[4], m[8]) * w) / 2 / k;
  const out = [];
  ['X', 'Y', 'Z'].forEach((name, i) => {
    const [dx, dy, dz, dk] = m.slice(4 * i, 4 * i + 4);
    // What one px along the axis comes to on the screen, and in depth.
    const per = (d, n) => (d - (n / k) * dk) / k / px;
    const way = [(per(dx, x) * w) / 2, (-per(dy, y) * h) / 2];
    if (Math.hypot(...way) < END_ON) return;
    // Before or behind all of the solids it stays at the edge of their depth, so it is not cut off there.
    const clip = ([x, y, n]) => [(2 * x) / w - 1, 1 - (2 * y) / h, Math.max(-DEEPEST, Math.min(DEEPEST, deep + per(dz, z) * n))];
    for (const [a, b] of strokes(name, zero, way)) {
      const half = WIDE / 2 / Math.hypot(b[0] - a[0], b[1] - a[1]);
      const [ax, ay] = [(a[1] - b[1]) * half, (b[0] - a[0]) * half];
      const [p, q, r, s] = [[a, 1], [a, -1], [b, 1], [b, -1]].map(([[x, y, n], by]) => clip([x + ax * by, y + ay * by, n]));
      out.push(...p, ...q, ...r, ...r, ...q, ...s);
    }
  });
  return new Float32Array(out);
}
