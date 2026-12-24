// Stretch and Align in a real browser (PLAN F2): a window dragged over a room's end wall, and a room put on a
// line, to size; then Extrude, its depth typed after the outline.

import { writeFileSync } from 'node:fs';
import { on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
const place = (x, y) => {
  const m = window.pad.pad.view();
  const r = document.getElementById('pad').getBoundingClientRect();
  return [r.left + m[0] * x + m[2] * y + m[4], r.top + m[1] * x + m[3] * y + m[5]];
};
/** The first path's corners, to the mm. */
const corners = () => {
  const { body } = JSON.parse(window.pad.pad.book()).sheets.flatMap((s) => s.items).find((i) => i.body.kind === 'path');
  return body.spans.map((s) => (s.to ?? s.line ?? s).map(Math.round).join(',')).join(' ');
};
const hint = () => document.querySelector('#hint span').textContent;
const choice = () => document.getElementById('tool-mode').textContent;

try {
  const tab = await browser.tab();
  await tab.size(1200, 900);
  await tab.open(url('ludwig'));
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Ground' });
  await on(tab, call, 'rectangle', { corners: [[0, 0], [4000, 3000]] });
  await on(tab, call, 'line', { refs: [[5000, 0], [5000, 6000]] });
  await on(tab, send, { do: 'home' });
  const at = (x, y) => on(tab, place, x, y);
  const pick = async (x, y) => tab.click(...await at(x, y));

  await on(tab, send, { do: 'pick', tool: 'stretch' });
  await until(tab, hint, (v) => v.startsWith('Drag a window'), 'the words that ask for a window');
  await tab.drag(await at(4400, 3400), await at(3600, -400));
  await until(tab, hint, (v) => v === 'Pick where from', 'the window taken');
  await pick(4000, 0);
  await pick(5000, 0);
  await until(tab, corners, (v) => v === '5000,0 5000,3000 0,3000 0,0', 'the end wall gone out, its neighbours longer');

  // With nothing selected Align asks for it, and Enter goes on.
  await on(tab, send, { do: 'run', id: 'align' });
  await until(tab, hint, (v) => v.startsWith('Pick what to work on'), 'the words that ask what to align');
  await tab.drag(await at(-300, -300), await at(5300, 3300));
  await until(tab, hint, (v) => v.startsWith('1 picked'), 'the room picked');
  await tab.key('Enter');
  await until(tab, choice, (v) => v === 'Scale to fit: no', 'the choice to scale');
  for (const [x, y] of [[0, 0], [5000, 0], [0, 3000], [5000, 6000]]) await pick(x, y);
  await until(tab, corners, (v) => v === '10000,0 10000,3000 5000,3000 5000,0', 'the room beside the line');

  // Extrude: the outline first, then its depth in the field, and Enter there makes the part.
  await on(tab, send, { do: 'pick', tool: 'extrude' });
  await pick(7000, 0);
  await until(tab, hint, (v) => v.startsWith('Type its depth'), 'the outline held');
  await on(tab, () => document.getElementById('corner-length').focus());
  await tab.type('600');
  await tab.key('Enter');
  const depth = () => JSON.parse(window.pad.pad.book()).parts?.map((p) => JSON.stringify(p)).join();
  await until(tab, depth, (v) => v?.includes('600'), 'a part 600 deep');
  if (process.env.SHOT) writeFileSync(`${process.env.SHOT}.png`, Buffer.from(await tab.shot(), 'base64'));
} finally {
  await close();
}
