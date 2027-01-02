// Water laid exactly in a slab does not flicker (4.12): where a face one sees through and a solid one lie in one plane, the solid one shows,
// from wherever it is seen. So a pane let into a slab looks as the same piece made of the slab's own stone.

import { check } from './common.mjs';
import { hands, on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const call = (id, args) => {
  const { pad } = window.pad;
  window.pad.chrome.on.fx(pad.commit(pad.call({ id, args }))); // as the page does it for an agent
};
const parts = () => JSON.parse(window.pad.pad.book()).parts.map((p) => p.meta.id);

try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.still();
  await tab.open(url());
  await ready(tab);
  await on(tab, call, 'box', { corners: [[0, 0], [6000, 4000]], height: 500 });
  await on(tab, call, 'box', { corners: [[1310, 870], [4170, 3130]], height: 500 });
  const [slab, water] = await on(tab, parts);
  await on(tab, call, 'describe', { part: slab, material: 'LW-STONE' });
  await tab.key('Escape');
  await hands(tab, '3d');
  const stands = (many) => until(tab, () => !window.pad.solids.stale && window.pad.solids.rows.filter((r) => r.places?.length).length, (n) => n === many, `flush: ${many} stand in 3D`);
  /** The pictures from many places, each time the same ones, in a look; or how many px of each are not as in the ones taken before. */
  const round = (style, keeps) => on(tab, async (style, keeps) => {
    const { picture } = await import('./picture3d.js');
    const { solids } = window.pad;
    solids.wears(solids.eye, style === 'wireframe' ? { style: 'x-ray', xray: [0, 0, 50] } : { style });
    const now = [];
    for (let i = 0; i < 12; i++) {
      solids.keys.orbit(30, i % 2 ? 7 : -7);
      const seen = picture(solids, { view: solids.eye }, 600, 400);
      now.push(seen.getContext('2d').getImageData(0, 0, 600, 400).data);
    }
    const was = window.seen?.[style];
    if (keeps) return void ((window.seen ??= {})[style] = now);
    return now.map((data, n) => data.reduce((sum, v, i) => sum + (i % 4 === 0 && Math.abs(v - was[n][i]) > 2), 0));
  }, style, keeps);

  await on(tab, call, 'describe', { part: water, material: 'LW-STONE' });
  await stands(2);
  await round('model', true);
  const same = await round('model');
  check(same.every((n) => n === 0), `flush: twelve places, twice the same: ${same}`);
  await on(tab, call, 'describe', { part: water, material: 'LW-GLASS' });
  await stands(2);
  const flat = await round('model');
  // The line of its far edge may be another tone of grey; two faces in turn were up to 13,487 px of a picture.
  check(flat.every((n) => n < 250), `flush: the pane in the slab shows nothing of itself: ${flat}`);

  // Water against a wall looks as water that ends a millimetre before it, in each look (4.17).
  const looks = ['model', 'white', 'x-ray', 'wireframe', 'element'];
  const pool = async (to) => {
    await on(tab, call, 'box', { corners: [[1000, 7000], [5000, to]], height: 600 });
    const part = (await on(tab, parts)).at(-1);
    await on(tab, call, 'describe', { part, material: 'LW-GLASS' });
    await tab.key('Escape');
    return part;
  };
  await on(tab, call, 'box', { corners: [[0, 10000], [6000, 10300]], height: 900 });
  await on(tab, call, 'describe', { part: (await on(tab, parts)).at(-1), material: 'LW-STONE' });
  const near = await pool(9999);
  await stands(4);
  await on(tab, () => window.pad.solids.keys.zoom_all());
  for (const look of looks) await round(look, true);
  await on(tab, call, 'delete_solid', { parts: [near] });
  await pool(10000);
  await stands(4);
  for (const look of looks) {
    const off = await round(look);
    check(off.every((n) => n < 250), `flush: in ${look}, water against a wall: ${off}`);
  }
} finally {
  await close();
}
