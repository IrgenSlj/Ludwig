// A clean picture of a view of 3D (CAM5 a): the solids in the view's look, on paper, at any size. No key lies on it, no mark of the
// origin, and nothing in it is picked; the grid's lines have their names where a program asks, which reads them. It is painted on the canvas that the views share and copied off within one frame,
// so the window shows nothing of it.

import { Standing } from './gridspace.js';
import { MOVE } from './pointer3d.js';

/** What stands behind the solids. */
const PAPER = '#FBFCFE';
/** The view that takes the small pictures of the menu and those of a place that no view looks from. */
export const SPARE = 15;
/** Where no view has the measure, the longer side has as many px of a screen, so that a line is as wide in a small picture as in a large. */
const LONG = 1200;
/** More than this many px, or a side longer, and the graphics take the memory of the page. */
const [MOST, SIDE] = [24e6, 8192];

/** The size as the graphics can paint it, or the reason that they cannot. */
export const fits = (w, h) => (w >= 16 && h >= 16 && w <= SIDE && h <= SIDE && w * h <= MOST ? null : `a picture is 16 to ${SIDE} px wide and high, and at most ${MOST / 1e6} million px in all`);

/** A canvas of `w` by `h` px with what `view` shows, all of its part of the window and more at the sides where the shape is another;
 * or, for a `place` (its number, or a kept view's name), all of the solids as seen from there; or what a sketch over the model or a drawing of it lies
 * on, `through` its place (`Solids.through`), as a window of `size` px shows it. `of` says what it is made of, where the next is likely of the same. With `near`, what that names alone (`Solid.name`); with `ends`, the lines of the grid that
 * have their names there. */
export function picture(solids, { view, place, through, near, size: shown, dress, of = null, ends = [] }, w, h) {
  const why = fits(w, h);
  if (why) throw new Error(why);
  const { brush, canvas, trips, x } = solids;
  const was = [canvas.width, canvas.height];
  const ratio = through ? h / shown[1] : view ? Math.min(w / view.box[2], h / view.box[3]) : Math.max(w, h) / LONG;
  const size = shown ?? [w / ratio, h / ratio];
  const v = view ?? { n: SPARE, dress, ...solids.spare };
  // One on its way is taken as it stands at the end; it goes on from where it is.
  const trip = view && trips.on.get(view);
  try {
    if (view) {
      if (trip && !trip.round) solids.view(v, MOVE.ALONG, 1);
      if (near !== undefined) solids.view(v, MOVE.KEEP);
      solids.view(v, MOVE.RESIZE, ...size);
    } else if (through) {
      solids.view(v, MOVE.RESIZE, ...size);
      solids.view(v, MOVE.STAND, 0); // whatever camera it had before
      // Of one drawing in one look, only the part that is seen is another: its shades stay, which cost more than all else of the picture.
      solids.wear(v, true, Boolean(of) && v.shade.of === of);
      v.shade.of = of;
      solids.through(v, through);
      if (through.sheet !== undefined) Object.assign(v, { cut: through.sheet, inked: true });
    } else {
      const kept = typeof place === 'string';
      solids.view(v, MOVE.RESIZE, ...size);
      if (kept) solids.view(v, MOVE.KEPT, solids.names.indexOf(place));
      solids.wear(v, !kept);
      solids.view(v, kept ? MOVE.PAN : MOVE.STAND, kept ? 0 : place);
    }
    if (near !== undefined) solids.name(near), solids.view(v, MOVE.NEAR);
    if (canvas.width !== w || canvas.height !== h) Object.assign(canvas, { width: w, height: h });
    if (brush.gl.drawingBufferWidth !== w || brush.gl.drawingBufferHeight !== h) throw new Error('the graphics have no room for a picture of this size');
    brush.clear();
    const bare = { grid: null, picked: null, lit: [], looked: [], works: false, sight: { marks: { went: () => [] } }, bare: true };
    brush.view({ ...v, box: [0, 0, ...size] }, Object.create(solids, Object.getOwnPropertyDescriptors(bare)), ratio);
    const out = Object.assign(document.createElement('canvas'), { width: w, height: h });
    const g = out.getContext('2d');
    g.fillStyle = PAPER;
    g.fillRect(0, 0, w, h);
    g.drawImage(canvas, 0, 0);
    const seen = ends.length && brush.seen(v);
    if (seen) {
      g.setTransform(ratio, 0, 0, ratio, 0, 0);
      Object.assign(new Standing(), { ends }).stand(g, seen, size);
    }
    return out;
  } finally {
    if (solids.on) [canvas.width, canvas.height] = was; // else 3D sizes it where it opens; to size it costs as much as the picture
    if (view && near !== undefined) solids.view(v, MOVE.BACK);
    if (view) solids.view(v, MOVE.RESIZE, ...view.box.slice(2));
    if (trip) trips.step(view, trip, performance.now());
    if (solids.eye) x.solid_look(solids.eye.n);
    if (solids.on) solids.paint();
  }
}
