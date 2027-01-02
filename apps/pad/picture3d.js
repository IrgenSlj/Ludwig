// A clean picture of a view of 3D (CAM5 a): the solids in the view's look, on paper, at any size. No key lies on it, no mark of the
// origin, and nothing in it is picked; the grid's lines have their names where a program asks, which reads them. It is painted on the canvas that the views share and copied off within one frame,
// so the window shows nothing of it. One that leaves the program is made in full (`full`): painted as often as the eye needs, on a phone as on a desk, while the window
// goes on.

import { Standing } from './gridspace.js';
import { MOVE } from './pointer3d.js';
import { FINEST, FINGER, says } from './brush3d.js';
import { Sum, skiesOf } from './sum3d.js';

/** What stands behind the solids. */
const PAPER = '#FBFCFE';
/** The view that takes the small pictures of the menu and those of a place that no view looks from. */
export const SPARE = 15;
/** Where no view has the measure, the longer side has as many px of a screen, so that a line is as wide in a small picture as in a large. */
const LONG = 1200;
/** More than this many px, or a side longer, and the graphics take the memory of the page. */
const [MOST, SIDE] = [24e6, 8192];

/** The same for a picture in full, which lies in the memory of the page alone: A3 at 600 px to the inch. */
const [MOST_FULL, SIDE_FULL] = [72e6, 16384];
/** So often one in full is painted. */
const PASSES = 64;
/** The sides of a part of it, px: what it is painted into takes 24 bytes for each. */
const PART = FINGER ? 1024 : 2048;
/** So often it is begun anew where the model changes under it. */
const TRIES = 3;

/** The size as the graphics can paint it, or the reason that they cannot. */
export const fits = (w, h, [side, most] = [SIDE, MOST]) => (w >= 16 && h >= 16 && w <= side && h <= side && w * h <= most ? null : `a picture is 16 to ${side} px wide and high, and at most ${most / 1e6} million px in all`);
/** The same for one in full. */
export const fitsFull = (w, h) => fits(w, h, [SIDE_FULL, MOST_FULL]);

const sheet = (w, h) => Object.assign(document.createElement('canvas'), { width: w, height: h });

/** A canvas of `w` by `h` px with what `view` shows, all of its part of the window and more at the sides where the shape is another;
 * or, for a `place` (its number, or a kept view's name), all of the solids as seen from there; or what a sketch over the model or a drawing of it lies
 * on, `through` its place (`Solids.through`), as a window of `size` px shows it. `of` says what it is made of, where the next is likely of the same. With `near`, what that names alone (`Solid.name`); with `ends`, the lines of the grid that
 * have their names there. */
export function picture(solids, ask, w, h) {
  const why = fits(w, h);
  if (why) throw new Error(why);
  const { brush, canvas } = solids;
  // In a corner of what the window has: to size that anew and back takes longer than the picture.
  const small = () => w > canvas.width || h > canvas.height;
  if (small() && solids.on) solids.room(w, h);
  const was = [canvas.width, canvas.height];
  const grows = small();
  try {
    return stood(solids, ask, w, h, (v, size, ratio) => {
      if (grows) Object.assign(canvas, { width: w, height: h });
      if (brush.gl.drawingBufferWidth < w || brush.gl.drawingBufferHeight < h) throw new Error('the graphics have no room for a picture of this size');
      brush.clear();
      brush.view({ ...v, box: [0, 0, ...size] }, alone(solids), ratio);
      const out = sheet(w, h);
      const g = out.getContext('2d');
      g.fillStyle = PAPER;
      g.fillRect(0, 0, w, h);
      g.drawImage(canvas, 0, 0, w, h, 0, 0, w, h);
      const { ends = [] } = ask;
      const seen = ends.length && brush.seen(v);
      if (seen) {
        g.setTransform(ratio, 0, 0, ratio, 0, 0);
        Object.assign(new Standing(), { ends }).stand(g, seen, size);
      }
      return out;
    });
  } finally {
    if (solids.on && grows) [canvas.width, canvas.height] = was; // else 3D sizes it where it opens
    if (solids.on) solids.paint();
  }
}

/** The solids as a picture has them: nothing of the window lies on them. */
const alone = (solids) => Object.create(solids, Object.getOwnPropertyDescriptors({ grid: null, picked: null, lit: [], looked: [], works: false, sight: { marks: { went: () => [] } }, bare: true }));

/** Has a view stand as `ask` says (`picture`) for `then`, which gets it, its size in px of a window and how many of its own each of those has; after it all is as before. */
function stood(solids, { view, place, through, near, size: shown, dress, of = null }, w, h, then) {
  const { trips, x } = solids;
  const ratio = through ? h / shown[1] : view ? Math.min(w / view.box[2], h / view.box[3]) : Math.max(w, h) / LONG;
  const size = shown ?? [w / ratio, h / ratio];
  const v = view ?? { n: SPARE, dress, ...solids.spare };
  // One on its way is taken as it stands at the end; it goes on from where it is.
  const trip = view && trips.on.get(view);
  try {
    if (view) {
      if (trip && !trip.round) solids.view(v, MOVE.ALONG, 1);
      if (near !== undefined) solids.view(v, MOVE.LEND, 1);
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
    return then(v, size, ratio);
  } finally {
    if (view && near !== undefined) solids.view(v, MOVE.LEND, 0);
    if (view) solids.view(v, MOVE.RESIZE, ...view.box.slice(2));
    if (trip) trips.step(view, trip, performance.now());
    if (solids.eye) x.solid_look(solids.eye.n);
  }
}

/** Does `then` while a sun is shown as the file has it, which a phone else keeps back (`Solids.sunny`): in what leaves Ludwig, in `view` too. */
function asFiled(solids, view, then) {
  const { sunny } = solids;
  const wears = () => !sunny && view?.dress?.light === 'sun' && (solids.wear(view, true, true), solids.view(view, MOVE.PAN));
  try {
    solids.sunny = true;
    wears();
    return then();
  } finally {
    solids.sunny = sunny;
    wears();
  }
}

/** The next frame, or a quarter of a second where the page is out of sight and has none. */
const frame = () => new Promise((go) => (requestAnimationFrame(go), setTimeout(go, 250)));

/** So many passes may wait in the graphics. The page gets its frames however far behind they are with what is not on the screen: given one a frame, a slow
 * machine had dozens to do, and nothing answered until they were done. */
const AHEAD = 2;
/** Waits until fewer than that are on their way, and marks the end of what the graphics were given last. */
async function keepsUp(gl, given) {
  given.push(gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE, 0));
  gl.flush();
  do await frame();
  while (given.length >= AHEAD && !gl.isContextLost() && gl.getSyncParameter(given[0], gl.SYNC_STATUS) !== gl.SIGNALED);
  while (given.length >= AHEAD) gl.deleteSync(given.shift());
}

/** The same picture in full, as fine as the view at rest on a desk, of any size and on any machine: painted many times and added up, a part at a time where it is large, and
 * once in a frame, so that the window answers meanwhile. `told(share)` hears how far it is, 0 to 1, and stops it with `false`, where there is none then; without `paper` nothing lies
 * behind the solids. */
export async function full(solids, ask, w, h, { paper = true, told = () => {} } = {}) {
  const why = fitsFull(w, h);
  if (why) throw new Error(why);
  const { brush } = solids;
  const { gl } = brush;
  const out = sheet(w, h);
  const g = out.getContext('2d');
  // A browser without room for it gives a canvas on which nothing stays.
  g?.fillRect(w - 1, h - 1, 1, 1);
  if (!g?.getImageData(w - 1, h - 1, 1, 1).data[3]) throw new Error('this browser has no room for a picture of this size');
  const under = paper ? [1, 3, 5].map((i) => parseInt(PAPER.slice(i, i + 2), 16) / 255).concat(1) : undefined;
  const [wide, high] = [Math.min(PART, w), Math.min(PART, h)];
  const parts = [];
  for (let low = 0; low < h; low += high) for (let left = 0; left < w; left += wide) parts.push([left, low]);
  for (let tries = 0; tries < TRIES; tries++) {
    // The view as it stands now: whoever turns it meanwhile, turns another.
    const { v, ratio, skies } = asFiled(solids, ask.view, () => stood(solids, ask, w, h, (v, size, ratio) => {
      const { light } = says(v.looks);
      const skies = light ? skiesOf(solids, v, 0, PASSES, PASSES) : Array(PASSES).fill(null);
      return { v: { ...v, looks: v.looks.slice(), shade: (v.shade ??= {}), skies: (v.skies ??= {}), box: [0, 0, ...size] }, ratio, skies };
    }));
    const { nth } = brush;
    const had = Object.keys(brush.sees);
    const sum = new Sum(brush, { passes: PASSES, wide, high, sees: FINEST });
    const given = [];
    const stays = () => brush.nth === nth && !gl.isContextLost();
    try {
      let done = 0;
      for (const from of parts) {
        if (!stays()) break;
        sum.empty();
        for (const sky of skies) {
          await keepsUp(gl, given);
          if (!stays()) break;
          sum.add(v, alone(solids), { sky, all: [w, h], from, dpr: ratio });
          gl.bindVertexArray(null); // or a mesh that comes now is written into it
          if (told(++done / (parts.length * PASSES)) === false) return null;
        }
        if (stays()) g.putImageData(sum.gives(under), from[0], h - from[1] - high);
      }
      if (stays()) return out;
      if (gl.isContextLost()) throw new Error('the graphics of this computer stopped');
    } finally {
      for (const end of given) gl.deleteSync(end);
      sum.free();
      brush.forgets(had);
    }
  }
  throw new Error('the model changed while its picture was painted');
}
