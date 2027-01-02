// Water laid exactly in a slab does not flicker (4.12): where a see-through face and a solid one lie in one plane, the solid one shows,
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
  /** The pictures from many places, each way the same, or how many px of each are not as in the ones before. */
  const round = async (material) => {
    if (material) await on(tab, call, 'describe', { part: water, material });
    await until(tab, () => !window.pad.solids.stale && window.pad.solids.rows.filter((r) => r.places?.length).length, (n) => n === 2, 'flush: both stand in 3D');
    return on(tab, async () => {
      const { picture } = await import('./picture3d.js');
      const { solids } = window.pad;
      const now = [];
      for (let i = 0; i < 12; i++) {
        solids.keys.orbit(30, i % 2 ? 7 : -7);
        const seen = picture(solids, { view: solids.eye }, 600, 400);
        now.push(seen.getContext('2d').getImageData(0, 0, 600, 400).data);
      }
      const was = window.seen;
      window.seen = now;
      return was && now.map((data, n) => data.reduce((sum, v, i) => sum + (i % 4 === 0 && Math.abs(v - was[n][i]) > 2), 0));
    });
  };
  await round('LW-STONE');
  const same = await round();
  check(same.every((n) => n === 0), `flush: twelve places, twice the same: ${same}`);
  const flat = await round('LW-GLASS');
  // The line of its far edge may be another tone of grey; two faces in turn were up to 13,487 px of a picture.
  check(flat.every((n) => n < 250), `flush: the pane in the slab shows nothing of itself: ${flat}`);
} finally {
  await close();
}
