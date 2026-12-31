// The shade on the ground belongs to the model (2.30 c): beside a box it is darkest at its foot and ends some way out, as far in mm however near
// one looks and wherever from, and a sun's picture that moves has the same shade as the one that has grown finer.

import { check } from './common.mjs';
import { drawn, hands, on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
const last = () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Box').items.at(-1).meta.id;
/** How dark the ground is at places east of the middle, mm, seen from above in a view so many mm high; `y` is to the north. */
const dark = ([tall, easts, y]) => {
  const { solids } = window.pad;
  const { gl } = solids;
  solids.paint();
  const [left, top, w, h] = solids.eye.box;
  const dpr = gl.drawingBufferWidth / solids.canvas.clientWidth;
  const px = new Uint8Array(4);
  return easts.map((east) => {
    const [x, up] = [left + w / 2 + (east * h) / tall, top + h / 2 - (y * h) / tall];
    gl.readPixels(Math.round(x * dpr), gl.drawingBufferHeight - Math.round(up * dpr), 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, px);
    return px[3];
  });
};
const EASTS = [1040, 1200, 1500, 2000, 2800];

try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.still();
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Box' });
  await on(tab, call, 'rectangle', { corners: [[-1000, -1000], [1000, 1000]] });
  await on(tab, call, 'extrude', { outline: await on(tab, last), depth: 2000, name: 'Box' });
  /** The view from above, so many mm high, in a light. */
  const above = async (tall, light) => {
    const name = `${light} ${tall}`;
    await on(tab, call, 'view', { kept: name, stand: { middle: [0, 0, 0], turn: -90, tilt: 90, height: tall }, dress: { style: 'white', light, sun: [180, 45] } });
    await hands(tab, '3d');
    await on(tab, () => window.pad.solids.changed());
    await until(tab, (name) => !window.pad.solids.stale && window.pad.solids.names.includes(name), Boolean, `ground: the view ${name} is kept`, name);
    await on(tab, (name) => window.pad.windows.show(window.pad.solids.eye, { kept: name }), name);
    await until(tab, () => window.pad.solids.eye.dress?.light ?? 'soft', (l) => l === light, `ground: its light is ${light}`);
    await drawn(tab);
  };
  await above(8000, 'soft');
  const near = await on(tab, dark, [8000, EASTS, 0]);
  check(near.every((a, i) => i === 0 || a <= near[i - 1]) && near[0] > 40 && near.at(-1) < near[0] / 3, `ground: darkest at the foot, and it ends: ${near}`);
  await above(32000, 'soft');
  const far = await on(tab, dark, [32000, EASTS, 0]);
  check(far.slice(1).every((a, i) => Math.abs(a - near[i + 1]) <= 3), `ground: as wide from afar: ${far}, not ${near}`);
  // Towards the sun, where no shadow falls: what is there comes from the sky alone.
  await above(8000, 'sun');
  const moving = await on(tab, dark, [8000, EASTS.map((x) => -x), 0]);
  check(moving[0] > 20, `ground: in a sun it stands on the ground too: ${moving}`);
  await until(tab, () => window.pad.solids.settle.says, (s) => s.startsWith('Fine'), 'ground: the picture has grown fine');
  const fine = await on(tab, dark, [8000, EASTS.map((x) => -x), 0]);
  check(fine.every((a, i) => Math.abs(a - moving[i]) <= 3), `ground: the picture that moves has the same: ${moving}, not ${fine}`);
  check((await on(tab, () => window.pad.solids.gl.getError())) === 0, 'ground: the graphics have nothing to say');
  if (process.env.SHOTS) (await import('node:fs')).writeFileSync(`${process.env.SHOTS}/ground.png`, await tab.shot(), 'base64');
} finally {
  await close();
}
