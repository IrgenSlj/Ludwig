// Hatches and texts in 3D (2.33): what is drawn on Top lies there, a click in it picks it, it is blue as on the drawing, Delete takes it
// away, and a solid hides what lies behind it.
// SHOT=name keeps the pictures name-drawn.png, name-picked.png and name-hidden.png.

import { writeFileSync } from 'node:fs';
import { check } from './common.mjs';
import { drawn, hands, on, ready, served, until } from './page.mjs';
import { shaded } from './shade.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  window.pad.chrome.on.fx(pad.commit(pad.call({ id, args })));
};
const last = () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.meta.id === window.pad.pad.chrome().sheet).items.at(-1).meta.id;
/** The point of the screen that sees this place of the ground best. */
const ground = ([x, y]) => {
  const { x: module, eye, json } = window.pad.solids;
  const { left, top, width, height } = eye.el.getBoundingClientRect();
  module.solid_look(eye.n);
  let best = [Infinity];
  for (let v = 100; v < height - 100; v += 3) {
    for (let u = 100; u < width - 100; u += 3) {
      const { through, eye: to } = json.call(window.pad.solids, module.solid_sight(u, v, 6)) ?? {};
      if (!to || to[2] <= 0) continue;
      const far = through[2] / to[2];
      const off = Math.hypot(through[0] - to[0] * far - x, through[1] - to[1] * far - y);
      if (off < best[0]) best = [off, left + u, top + v];
    }
  }
  return best.slice(1);
};

try {
  const tab = await browser.tab();
  await tab.still();
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Room' });
  await on(tab, call, 'rectangle', { corners: [[0, 0], [4000, 3000]] });
  const laid = (args) => {
    const { pad } = window.pad;
    try {
      pad.commit(pad.call({ id: 'hatch', args }));
      return 'laid';
    } catch (e) {
      return e.message; // the module that finds the area is still on its way
    }
  };
  await until(tab, laid, (said) => said === 'laid', 'areas: the rectangle is filled', { at: [100, 100], material: 'LW-METAL' });
  const area = await on(tab, last);
  await on(tab, call, 'text', { start: [0, 4500], height: 700, text: 'Hall 12' });
  await on(tab, send, { do: 'pick', tool: 'select' });
  await hands(tab, '3d');
  await until(tab, () => !window.pad.solids.stale, Boolean, 'areas: 3D is there');
  await shaded(tab);
  /** Of what colours the middle of the view is: how many px are as dark as ink, and how many blue. */
  const seen = async (name) => {
    await drawn(tab);
    const shot = await tab.shot();
    if (process.env.SHOT) writeFileSync(`${process.env.SHOT}-${name}.png`, Buffer.from(shot, 'base64'));
    return on(tab, async (shot) => {
      const image = await createImageBitmap(await (await fetch(`data:image/png;base64,${shot}`)).blob());
      const g = Object.assign(document.createElement('canvas'), { width: image.width, height: image.height }).getContext('2d');
      g.drawImage(image, 0, 0);
      const { data } = g.getImageData(100, 100, image.width - 200, image.height - 200);
      const count = { dark: 0, blue: 0 };
      for (let i = 0; i < data.length; i += 4) {
        const [r, , b] = data.subarray(i, i + 3);
        if (r + b < 200) count.dark++;
        else if (b - r > 90) count.blue++;
      }
      return count;
    }, shot);
  };
  const before = await seen('drawn');
  check(before.dark > 20_000, `areas: the filled area lies in 3D: ${JSON.stringify(before)}`);

  const at = await on(tab, ground, [2000, 1500]);
  await tab.click(...at);
  const selected = () => window.pad.pad.chrome().status.selected;
  await until(tab, selected, (n) => n === 1, 'areas: a click in the middle of it picks it');
  const picked = await seen('picked');
  check(picked.blue > before.blue + 200, `areas: it is marked in blue: ${JSON.stringify([before, picked])}`);
  await tab.key('Delete');
  const there = (id) => JSON.parse(window.pad.pad.book()).sheets.flatMap((s) => s.items).some((i) => i.meta.id === id && !i.meta.deleted);
  await until(tab, selected, (n) => n === 0, 'areas: Delete lets it go');
  check(!(await on(tab, there, area)), 'areas: Delete takes it');
  check((await seen('gone')).dark < before.dark / 4, 'areas: and 3D shows it no more');
  await on(tab, send, { do: 'undo' });

  await on(tab, call, 'rectangle', { corners: [[-500, -600], [4500, -500]] });
  await on(tab, call, 'extrude', { outline: await on(tab, last), depth: 6000, holes: [], name: 'Wall' });
  await until(tab, () => !window.pad.solids.stale && window.pad.solids.rows.filter((r) => r.places?.length).length, (n) => n === 1, 'areas: a wall stands before it');
  await shaded(tab);
  const hidden = await seen('hidden');
  check(hidden.dark < before.dark / 2, `areas: the wall hides what lies behind it: ${JSON.stringify([before, hidden])}`);
} finally {
  await close();
}
