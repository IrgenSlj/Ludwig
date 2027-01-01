// Zoom extents in 3D shows all that 3D paints, the lines as well as the solids (2.32, V423, V437): typed, by the command and by a right
// click on the zoom key; lines alone fill the view, and a hidden drawing counts for nothing. Zoom to selection shows all that is picked.

import { check } from './common.mjs';
import { hands, on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
const last = () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Ground').items.at(-1).meta.id;
/** Where places of the ground show in the view of 3D, as shares of its width and height: from 0 to 1 is in sight. */
const shares = (places) => {
  const { x, eye, json } = window.pad.solids;
  const [, , width, height] = eye.box;
  x.solid_look(eye.n);
  const meets = (u, v) => {
    const { through: p, eye: e } = json.call(window.pad.solids, x.solid_sight(u, v, 0, 0));
    return [p[0] - (e[0] * p[2]) / e[2], p[1] - (e[1] * p[2]) / e[2]];
  };
  const [at, right, down] = [meets(0, 0), meets(1, 0), meets(0, 1)]; // a parallel view: the ground goes on alike
  const [a, b, c, d] = [right[0] - at[0], down[0] - at[0], right[1] - at[1], down[1] - at[1]];
  const det = a * d - b * c;
  return places.map(([px, py]) => {
    const [p, q] = [px - at[0], py - at[1]];
    return [(d * p - b * q) / det / width, (a * q - c * p) / det / height];
  });
};
const sees = (all) => all.every((at) => at.every((n) => n > 0 && n < 1));

try {
  const tab = await browser.tab();
  await tab.still();
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Ground' });
  await on(tab, call, 'rectangle', { corners: [[0, 0], [4000, 3000]] });
  await on(tab, call, 'extrude', { outline: await on(tab, last), depth: 2500, holes: [], name: 'House' });
  await hands(tab, '3d');
  await on(tab, () => window.pad.solids.changed());
  await until(tab, () => window.pad.solids.rows?.filter((r) => r.places?.length).length, (n) => n === 1, 'extents: the house stands');
  await on(tab, () => window.pad.windows.show(window.pad.solids.eye, { place: 3 }));
  await on(tab, () => window.pad.solids.keys.zoom_extents());
  const [house, far] = [[[0, 0], [4000, 3000]], [[60000, -2000], [64000, 9000]]];
  check(sees(await on(tab, shares, house)) && !sees(await on(tab, shares, far)), 'extents: the house fills the view');
  await on(tab, call, 'line', { refs: far });
  await on(tab, () => window.pad.solids.changed());

  const ways = {
    'the command': () => on(tab, () => window.pad.chrome.on.act('zoom_extents')),
    'typed': () => on(tab, send, { do: 'typed', text: 'ze' }),
    'a right click on the zoom key': async () => {
      const at = await on(tab, () => {
        const r = document.querySelector('#foot .key:last-child').getBoundingClientRect();
        return [r.x + r.width / 2, r.y + r.height / 2];
      });
      await tab.mouse('mouseMoved', ...at);
      await tab.mouse('mousePressed', ...at, { button: 'right', buttons: 2, clickCount: 1 });
      await tab.mouse('mouseReleased', ...at, { button: 'right', clickCount: 1 });
    },
  };
  for (const [name, way] of Object.entries(ways)) {
    await on(tab, () => window.pad.solids.closer(8));
    check(!sees(await on(tab, shares, far)), `extents: before ${name} the line is out of sight`);
    await way();
    await until(tab, shares, sees, `extents: ${name} brings the line and the house into sight`, [...house, ...far]);
  }
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(process.env.SHOT, Buffer.from(await tab.shot(), 'base64'));

  // What is picked, a line alone and then the house with it.
  const pick = (seen) => window.pad.send({ do: 'part', touch: false, ...seen });
  await on(tab, pick, { more: false, seen: { through: [62000, 3500, 0], eye: [0, 0, 1], mm_per_px: 5 } });
  await on(tab, () => window.pad.chrome.on.act('zoom_selection'));
  await until(tab, shares, sees, 'extents: the line that is picked comes into sight', far);
  check(!sees(await on(tab, shares, house)), 'extents: and it alone');
  const row = await on(tab, () => window.pad.solids.rows[0]);
  await on(tab, pick, { more: true, part: row.id, place: row.places[0] });
  await until(tab, () => window.pad.solids.lit.length, (n) => n === 1, 'extents: the page knows that the house is picked');
  await on(tab, () => window.pad.chrome.on.act('zoom_selection'));
  await until(tab, shares, sees, 'extents: the line and the house that are picked come into sight', [...house, ...far]);

  // The lines alone, with the solid gone, fill the view.
  await on(tab, () => {
    const { pad } = window.pad;
    pad.commit(pad.call({ id: 'delete_solid', args: { parts: [JSON.parse(pad.book()).parts[0].meta.id] } }));
    const outline = JSON.parse(pad.book()).sheets.find((s) => s.head.name === 'Ground').items[0];
    if (!outline.meta.deleted) pad.commit(pad.call({ id: 'delete', args: { items: [outline.meta.id] } }));
    window.pad.solids.changed();
  });
  await until(tab, () => window.pad.solids.rows.length, (n) => n === 0, 'extents: the house is gone');
  await on(tab, () => window.pad.solids.keys.zoom_extents());
  const alone = await until(tab, shares, sees, 'extents: the line alone is in sight', far);
  const wide = Math.max(...[0, 1].map((k) => Math.abs(alone[0][k] - alone[1][k])));
  check(wide > 0.6, `extents: and fills the view: ${wide.toFixed(2)} of it`);
} finally {
  await close();
}
