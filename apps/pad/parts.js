// Parts as the pad sends them (format in crates/sketchbook/src/wire.rs): one Path2D per part, built once, drawn
// under whatever transform is set. Items, tape, the draft and the instruments all draw through here.

import { rubs } from './dry.js';
import { KIND } from './scene.js';

/** Notes are set in this family; the note editor measures and shows text in it too. */
export const NOTE_FAMILY = 'ui-rounded, system-ui, sans-serif';
/** Note text is laid out at 100 px to the em and scaled, so small text keeps its outline. */
const EM = 100;
/** A note's line advance in em (crates/sketchbook/src/model.rs, NOTE_LINE) and its first baseline below the top. */
export const NOTE_LINE = 1.3;
const BASELINE = 1.0;
/** The finest line drawn, CSS px; finer ones are drawn this wide and fainter. */
const HAIRLINE = 0.6;
/** The finest line that is picked, CSS px, as 3D has it (brush3d.js). */
const PICKED = 2.5;
/** The finest width a broken line's pattern is laid by, CSS px. */
const FINE = 1.5;

export function css(rgba) {
  return '#' + (rgba >>> 0).toString(16).padStart(8, '0');
}

/** One Path2D per part, ready to fill or stroke. */
export function build(parts) {
  return parts.map(({ kind, rgba, width, runs, text, hash, dash, start, closed, spans, both, at: from, along, cell, cut, on, mark, ways, wet }) => {
    if (kind === KIND.ENDLESS) return { kind, colour: css(rgba), both, at: from, along };
    if (kind === KIND.PRESS || kind === KIND.LIT) return { kind, on: width === 1 };
    if (kind === KIND.IMAGE) {
      const [x0, y0, x1, y1, x2, y2, x3, y3] = runs[0];
      const path = new Path2D(); // its outline, drawn until its bytes arrive
      path.moveTo(x0, y0), path.lineTo(x1, y1), path.lineTo(x2, y2), path.lineTo(x3, y3), path.closePath();
      return { kind, hash, corners: runs[0], path, alpha: (rgba & 0xff) / 255 };
    }
    if (kind === KIND.DRY) return { kind, colour: css(rgba), alpha: (rgba & 0xff) / 255, width, cell, cut, on, mark, ways, wet, rubs: !wet && rubs(mark) };
    if (kind === KIND.TEXT) return { kind, colour: css(rgba), frame: runs[0], lines: text.split('\n') };
    if (kind === KIND.LENS) {
      const [x, y, u, v, p = u, q = v] = runs[0];
      const r = Math.hypot(u - x, v - y);
      return { kind, colour: css(rgba), power: width, c: [x, y], r, edge: r - Math.hypot(p - x, q - y) };
    }
    const path = new Path2D();
    if (kind === KIND.PATH) {
      let at = start;
      path.moveTo(...at);
      for (const { to, by, centre, radius, sweep } of spans) {
        if (by) path.bezierCurveTo(...by, ...to);
        else if (centre) {
          const [x, y] = centre, angle = Math.atan2(at[1] - y, at[0] - x);
          path.arc(x, y, radius, angle, angle + sweep, sweep < 0);
        } else path.lineTo(...to);
        at = to;
      }
      if (closed) path.closePath();
      return { kind, colour: css(rgba), width, path, dash };
    }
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
    if (kind === KIND.CLIP) return { kind, path: runs[0].length ? path : null };
    return kind === KIND.DOTS ? { kind, colour: css(rgba), width, path, runs } : { kind, colour: css(rgba), width, path };
  });
}

/** The dots of a hatch, 2 px across: lines as good as without length, so their round ends make one path do at any zoom. */
function specks(g, p, px) {
  if (!p.specks) {
    p.specks = new Path2D();
    for (const pts of p.runs) for (let k = 0; k < pts.length; k += 2) p.specks.moveTo(pts[k], pts[k + 1]), p.specks.lineTo(pts[k] + p.width / 100, pts[k + 1]);
  }
  g.strokeStyle = p.colour, g.lineWidth = 2 * px, g.lineCap = 'round';
  g.stroke(p.specks);
}

/** What a stick or a wet brush drew, without its paint: a plain line, as wide. */
function plain(g, p) {
  if (!p.path) {
    p.path = new Path2D();
    for (const pts of p.ways) {
      p.path.moveTo(pts[0], pts[1]);
      for (let k = 0; k < pts.length; k += 2) p.path.lineTo(pts[k], pts[k + 1]);
    }
  }
  g.strokeStyle = p.colour;
  g.lineWidth = p.width;
  g.lineCap = g.lineJoin = 'round';
  g.stroke(p.path);
}

/** Text set in the frame's em square: x along the line, y down the lines. */
function text(g, { colour, frame, lines }) {
  const [x0, y0, x1, y1, x2, y2] = frame;
  g.save();
  g.transform((x1 - x0) / EM, (y1 - y0) / EM, (x2 - x0) / EM, (y2 - y0) / EM, x0, y0);
  g.fillStyle = colour;
  g.font = `${EM}px ${NOTE_FAMILY}`;
  g.textBaseline = 'alphabetic';
  lines.forEach((line, i) => g.fillText(line, 0, (i * NOTE_LINE + BASELINE) * EM));
  g.restore();
}

/** A kept picture laid on its corners: pixel (u, v) of a w × h bitmap, v down, goes to TL + u·(TR − TL)/w +
 * v·(BL − TL)/h. Its outline stands in until `pictures` has its bitmap. */
function picture(g, { hash, corners, path, alpha }, px, pictures) {
  const bitmap = pictures?.get(hash);
  if (!bitmap) {
    g.strokeStyle = '#8a8a8a';
    g.lineWidth = px;
    g.setLineDash([4 * px, 3 * px]);
    g.stroke(path);
    g.setLineDash([]);
    return;
  }
  const [x0, y0, x1, y1, , , x3, y3] = corners;
  const { width: w, height: h } = bitmap;
  g.save();
  g.globalAlpha *= alpha;
  g.transform((x1 - x0) / w, (y1 - y0) / w, (x3 - x0) / h, (y3 - y0) / h, x0, y0);
  g.drawImage(bitmap, 0, 0);
  g.restore();
}

/** A line without end, as far as the canvas shows it: 1 px wide in long and short dashes that stay where they are in a pan. */
function endless(g, { at: [x, y], along: [u, v], both, colour }, px) {
  const m = g.getTransform();
  const ox = m.a * x + m.c * y + m.e, oy = m.b * x + m.d * y + m.f;
  const dx = m.a * u + m.c * v, dy = m.b * u + m.d * v, l = Math.hypot(dx, dy), dot = l * px; // canvas px in a CSS px
  let from = both ? -Infinity : 0, to = Infinity; // canvas px from its point
  for (const [o, d, size] of [[ox, dx / l, g.canvas.width], [oy, dy / l, g.canvas.height]]) {
    if (Math.abs(d) < 1e-12) {
      if (o < 0 || o > size) return;
      continue;
    }
    const a = -o / d, b = (size - o) / d;
    from = Math.max(from, Math.min(a, b)), to = Math.min(to, Math.max(a, b));
  }
  if (from >= to) return;
  g.save();
  g.setTransform(1, 0, 0, 1, 0, 0);
  g.strokeStyle = colour, g.lineWidth = dot, g.lineCap = 'butt';
  g.setLineDash([14 * dot, 3 * dot, 3 * dot, 3 * dot]);
  g.lineDashOffset = from % (23 * dot);
  g.beginPath();
  g.moveTo(ox + (dx / l) * from, oy + (dy / l) * from);
  g.lineTo(ox + (dx / l) * to, oy + (dy / l) * to);
  g.stroke();
  g.restore();
}

/** A broken line's pattern: in the widths of its pen, and on a line finer than FINE px as if that were its width, with a dot
 * as long; else its dots and then its dashes run together to a grey line far out. */
function pattern({ dash, width }, px) {
  const least = FINE * px;
  return width >= least ? dash : dash.map((l, i) => (l || i % 2 ? (l * least) / width : least));
}

/** Draws built parts under the current transform; `px` is one CSS px in its units; `pictures` has the bitmaps of
 * kept pictures (pictures.js); `outline` is the sheet's paper in canvas px, which cut ink stays inside; `thin` draws every line one CSS px
 * wide, whatever it prints, and `marks` says that these are a hatch's, which are no wider then. */
export function draw(g, parts, px, pictures, outline, thin, marks) {
  let lit = false;
  for (const p of parts) {
    switch (p.kind) {
      // The lines after one are picked, until one that is off.
      case KIND.LIT:
        lit = p.on;
        break;
      case KIND.INK:
        g.fillStyle = p.colour;
        g.fill(p.path, 'nonzero');
        break;
      case KIND.DOTS:
        g.fillStyle = p.colour;
        if (marks && p.width > px) specks(g, p, px);
        else g.fill(p.path, 'nonzero');
        break;
      case KIND.STRETCHES: {
        const view = g.getTransform();
        g.save();
        g.setTransform(1, 0, 0, 1, 0, 0);
        if (p.width && outline) g.clip(outline); // `width` 1: cut at the paper's edge
        g.setTransform(view);
        g.fillStyle = p.colour;
        g.fill(p.path, 'nonzero');
        g.restore();
        break;
      }
      case KIND.RINGS:
        g.fillStyle = p.colour;
        g.fill(p.path, 'evenodd');
        break;
      case KIND.LINES: {
        // A line finer than the hairline is drawn at the hairline and fainter by the same ratio: the ink per length
        // stays its own, so a hatch keeps its tone at any zoom instead of darkening as its lines close up.
        const fine = p.width / px < HAIRLINE;
        const alpha = g.globalAlpha;
        if (fine) g.globalAlpha = (alpha * p.width) / (HAIRLINE * px);
        g.strokeStyle = p.colour;
        g.lineWidth = fine ? HAIRLINE * px : marks ? Math.min(p.width, px) : p.width;
        g.lineCap = 'round';
        g.stroke(p.path);
        g.globalAlpha = alpha;
        break;
      }
      case KIND.PATH:
        g.save();
        g.strokeStyle = p.colour;
        g.lineWidth = lit ? Math.max(thin ? 0 : p.width, PICKED * px) : thin ? px : Math.max(p.width, HAIRLINE * px); // a drawn line is seen at any zoom; only a hatch fades (V392)
        g.lineCap = 'round';
        g.lineJoin = 'round';
        g.setLineDash(pattern(p, px));
        g.stroke(p.path);
        g.restore();
        break;
      case KIND.FRAME:
        g.strokeStyle = p.colour;
        g.lineWidth = px;
        g.setLineDash([4 * px, 3 * px]);
        g.stroke(p.path);
        g.setLineDash([]);
        break;
      case KIND.ENDLESS:
        endless(g, p, px);
        break;
      case KIND.TEXT:
        text(g, p);
        break;
      // The parts after one show only inside it, until one without a path.
      case KIND.CLIP:
        if (p.path) g.save(), g.clip(p.path);
        else g.restore();
        break;
      // The parts after one are ink on ink, until one that is off.
      case KIND.PRESS:
        if (p.on) g.save(), g.globalCompositeOperation = 'multiply';
        else g.restore();
        break;
      case KIND.DRY:
        plain(g, p);
        break;
      case KIND.IMAGE:
        picture(g, p, px, pictures);
        break;
    }
  }
}
