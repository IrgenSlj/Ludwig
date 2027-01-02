// A view in a sun looks the same while it moves and once it rests (2.30 d): what the solids take of the sky from each other is there from the start,
// and a solid that is dragged away leaves none of it behind.

import { check } from './common.mjs';
import { drawn, hands, on, patient, ready, served, until } from './page.mjs';
import { shaded } from './shade.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
const last = () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Floor').items.at(-1).meta.id;
/** The view as it is painted now: the mean of its px, and the red at places of the floor east of the middle, mm, in a view so many mm high. */
const seen = ([tall, easts]) => {
  const { solids } = window.pad;
  const { gl } = solids;
  solids.paint();
  const [x, y, w, h] = solids.brush.lies(solids.eye.box);
  const px = new Uint8Array(w * h * 4);
  gl.readPixels(x, y, w, h, gl.RGBA, gl.UNSIGNED_BYTE, px);
  const at = (east) => px[(Math.round(h / 2) * w + Math.round(w / 2 + (east * h) / tall)) * 4];
  return { mean: px.reduce((sum, n, i) => sum + (i % 4 < 3 ? n : 0), 0) / (w * h * 3), at: easts.map(at) };
};
const TALL = 10000;
// Towards the sun, where no shadow falls: at the box's foot, and far out.
const EASTS = [-1060, -6000];

try {
  const tab = await browser.tab();
  await tab.size(600, 400); // small, as a machine without a graphics card paints it 64 times
  await tab.still();
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Floor' });
  for (const [wide, depth] of [[9000, 200], [1000, 3000]]) {
    await on(tab, call, 'rectangle', { corners: [[-wide, -wide], [wide, wide]] });
    await on(tab, call, 'extrude', { outline: await on(tab, last), depth, name: depth > 1000 ? 'Box' : 'Slab' });
  }
  await on(tab, call, 'view', { kept: 'Above', stand: { middle: [0, 0, 0], turn: -90, tilt: 90, height: TALL }, dress: { style: 'white', light: 'sun', sun: [180, 45] } });
  await hands(tab, '3d');
  await shaded(tab);
  await on(tab, () => window.pad.solids.changed());
  await until(tab, () => !window.pad.solids.stale && window.pad.solids.names.includes('Above'), Boolean, 'rests: the view is kept');
  await on(tab, () => window.pad.windows.show(window.pad.solids.eye, { kept: 'Above' }));
  await until(tab, () => window.pad.solids.eye.dress?.light, (l) => l === 'sun', 'rests: it is in a sun');
  await drawn(tab);
  await on(tab, () => window.pad.solids.settle.drop());
  const moving = await on(tab, seen, [TALL, EASTS]);
  check(moving.at[0] < moving.at[1] - 8, `rests: the floor is darker at the box's foot while the view moves: ${moving.at}`);
  await patient(tab);
  await on(tab, () => window.pad.solids.settle.again());
  await until(tab, () => window.pad.solids.settle.says, (s) => s.startsWith('Fine'), 'rests: the picture has grown fine');
  const fine = await on(tab, seen, [TALL, EASTS]);
  check(Math.abs(fine.mean - moving.mean) < 1, `rests: on the mean nothing changes: ${moving.mean.toFixed(2)}, then ${fine.mean.toFixed(2)}`);
  check(fine.at.every((n, i) => Math.abs(n - moving.at[i]) <= 4), `rests: nor at the foot: ${moving.at}, then ${fine.at}`);
  /** The box on its way north, or where it stands. */
  const went = ([by, copy]) => {
    const { solids } = window.pad;
    solids.settle.drop();
    const row = solids.rows.find((r) => r.name === 'Box');
    if (by) solids.sight.marks.went = () => [{ part: row.id, place: row.places[0], by: [0, by, 0], ...(copy ? { copy } : {}) }];
    else delete solids.sight.marks.went;
    return row.places[0];
  };
  await on(tab, went, [40000, true]);
  const copied = await on(tab, seen, [TALL, EASTS]);
  check(copied.at[0] === moving.at[0], `rests: a copy dragged away leaves the shade of the one that stays: ${copied.at}`);
  await on(tab, went, [40000]);
  const gone = await on(tab, seen, [TALL, EASTS]);
  check(Math.abs(gone.at[0] - gone.at[1]) <= 2, `rests: dragged away it leaves no shade: ${gone.at}`);
  await on(tab, went, [0]);
  const back = await on(tab, seen, [TALL, EASTS]);
  check(back.at[0] === moving.at[0], `rests: let go where it was, it is there again: ${back.at}`);
  // Where nothing stands that throws a shade, no program was in hand for the numbers of one.
  await on(tab, () => {
    const { solids } = window.pad;
    solids.eye.skies.without = null;
    solids.brush.view(solids.eye, Object.create(solids, { rows: { value: [] } }));
    solids.eye.skies.without = null;
  });
  check((await on(tab, () => window.pad.solids.gl.getError())) === 0, 'rests: the graphics have nothing to say');
} finally {
  await close();
}
