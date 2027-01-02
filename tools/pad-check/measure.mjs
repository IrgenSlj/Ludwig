// Measure by clicks in 3D (1.8): from corner to corner of a post, an angle at its corner, and the post whole. Each time the hint says
// what the call says and what the post's own sizes come to.

import { check } from './common.mjs';
import { corner, hands, on, post, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
const hint = () => document.querySelector('#hint span').textContent;
const book = () => window.pad.pad.book();
/** The Shift key, as the browser counts it. */
const SHIFT = 8;
try {
  const tab = await browser.tab();
  await tab.still();
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Ground floor' });
  await on(tab, call, 'rectangle', { corners: [[0, 0], [400, 300]] });
  const outline = await on(tab, () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Ground floor').items[0].meta.id);
  await on(tab, call, 'extrude', { outline, depth: 1200, name: 'Post' });
  await hands(tab, '3d');
  await until(tab, post, Boolean, 'measure: 3D shows the post', 0);
  await on(tab, () => window.pad.solids.keys.zoom_all());
  await on(tab, async () => void (await window.pad.solids.arriving)); // the views are cut after 3D shows the post, which changes the book
  const before = await on(tab, book);

  const at = async (to) => tab.click(...(await until(tab, corner, Boolean, `measure: the corner ${to} is in sight`, to)));
  await tab.key('U', SHIFT);
  await until(tab, hint, (t) => t.startsWith('Pick two places'), 'measure: its key takes it up');
  // 400, 300 and 1200: 1300 from the one corner to the other.
  await at([400, 0, 0]);
  await at([0, 300, 1200]);
  const length = 'Length 1\u2009300 mm · x -400 mm · y 300 mm · z 1\u2009200 mm';
  await until(tab, hint, (t) => t.startsWith(length), 'measure: from corner to corner through the post');

  await tab.key('Tab');
  await until(tab, hint, (t) => t.startsWith('Pick a place on one side'), 'measure: Tab goes on to an angle');
  for (const to of [[400, 0, 1200], [0, 0, 1200], [0, 300, 1200]]) await at(to);
  await until(tab, hint, (t) => t.startsWith('Angle 90°'), 'measure: the corner of the post is square');

  await tab.key('Tab');
  await until(tab, hint, (t) => t.startsWith('Pick a solid'), 'measure: and Tab to a whole solid');
  await tab.click(...(await until(tab, post, Boolean, 'measure: the post is under the pointer', 0)));
  await until(tab, hint, (t) => t.startsWith('Volume 0.144 m³ · surface 1.92 m²'), 'measure: the volume and surface of the post');
  check((await on(tab, book)) === before, 'measure: it keeps nothing');
} finally {
  await close();
}
