// The ground (V433, V447): a solid under it leaves no shade on it, one that goes through it the shade of its part above, in the soft
// look and in a sun, at rest and on its way.

import { check } from './common.mjs';
import { drawn, hands, on, ready, served, until } from './page.mjs';
import { shaded } from './shade.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
const last = () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Box').items.at(-1).meta.id;
const TALL = 8000; // mm of the model from the top of the view to its foot
const view = (light) => ({ kept: 'Plan', stand: { middle: [0, 0, 0], turn: -90, tilt: 90, height: TALL }, dress: { style: 'white', light, sun: [180, 45] } });
/** The shade on the ground beside the box, which is 2 m wide: how dark each px is there, and how many are dark at all. */
const shade = () => {
  const { solids } = window.pad;
  const { gl } = solids;
  solids.draw();
  const [x, y, w, h] = solids.eye.box;
  const dpr = gl.drawingBufferWidth / solids.canvas.clientWidth;
  const [wide, high] = [Math.round(w * dpr), Math.round(h * dpr)];
  const px = new Uint8Array(wide * high * 4);
  gl.readPixels(Math.round(x * dpr), gl.drawingBufferHeight - Math.round((y + h) * dpr), wide, high, gl.RGBA, gl.UNSIGNED_BYTE, px);
  const [mm, all] = [8000 / high, []];
  for (let j = 0; j < high; j += 3) for (let i = 0; i < wide; i += 3) {
    const [east, north] = [(i - wide / 2) * mm, (j - high / 2) * mm];
    // Not where the box is, nor at the origin's red lines.
    if (Math.max(Math.abs(east), Math.abs(north)) > 1100 && Math.min(Math.abs(east), Math.abs(north)) > 150) all.push(px[(j * wide + i) * 4 + 3]);
  }
  return { all, dark: all.filter((a) => a > 0).length, error: gl.getError() };
};

try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.still();
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Box' });
  await on(tab, call, 'rectangle', { corners: [[-1000, -1000], [1000, 1000]] });
  const outline = await on(tab, last);
  /** The shade of a box of this depth, `up` from the ground. */
  const box = async (depth, up, light) => {
    await on(tab, call, 'extrude', { outline, depth, name: 'Box' });
    await on(tab, call, 'view', view(light));
    await hands(tab, '3d');
    await shaded(tab);
    await on(tab, () => window.pad.solids.changed());
    const id = await on(tab, () => JSON.parse(window.pad.pad.book()).parts.find((p) => !p.meta.deleted).meta.id);
    await until(tab, (id) => window.pad.solids.rows.some((r) => r.id === id && r.places?.length), Boolean, 'below: the box stands', id);
    if (up) {
      await on(tab, send, { do: 'part', part: id });
      await on(tab, send, { do: 'run', id: 'move' });
      for (const text of ['0,0,0', `0,0,${up}`]) await on(tab, send, { do: 'typed', text });
      await until(tab, () => JSON.parse(window.pad.pad.book()).parts.find((p) => !p.meta.deleted).places[0].origin[2], (z) => z === up, `below: it lies ${up} from the ground`);
    }
    await on(tab, () => window.pad.windows.show(window.pad.solids.eye, { place: 4 }));
    await on(tab, () => window.pad.windows.show(window.pad.solids.eye, { kept: 'Plan' }));
    await until(tab, () => window.pad.solids.eye.dress?.light ?? 'soft', (l) => l === light, `below: the look has its light, ${light}`);
    await until(tab, () => !window.pad.solids.stale, Boolean, 'below: 3D has the box where it lies');
    await drawn(tab);
    const [seen, shot] = [await on(tab, shade), await tab.shot()];
    check(seen.error === 0, `below: the graphics say ${seen.error}`);
    while (await on(tab, () => JSON.parse(window.pad.pad.book()).parts.some((p) => !p.meta.deleted))) await on(tab, send, { do: 'run', id: 'undo' });
    if (process.env.SHOTS) (await import('node:fs')).writeFileSync(`${process.env.SHOTS}/below-${light}-${up}.png`, shot, 'base64');
    return seen;
  };
  for (const light of ['soft', 'sun']) {
    const above = await box(500, 0, light);
    check(above.dark > 100, `below: in a ${light} light a box on the ground leaves a shade: ${above.dark}`);
    const through = await box(1000, -500, light);
    const off = Math.max(...through.all.map((a, i) => Math.abs(a - above.all[i])));
    check(off <= 2, `below: in a ${light} light one that goes through it leaves that of its part above: ${off} of 255 off`);
    const under = await box(1500, -2000, light);
    check(under.dark === 0, `below: in a ${light} light one under it leaves none: ${under.dark}`);
  }
} finally {
  await close();
}
