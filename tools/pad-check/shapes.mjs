// Combine, and the offset of a region with its island, in a real browser (PLAN F2): the analysis module answers, by hand and by call.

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
/** How many spans each path has, in order; none for a circle. */
const paths = () => JSON.parse(window.pad.pad.book()).sheets.flatMap((s) => s.items)
  .filter((i) => i.body.kind === 'path' && !i.meta?.deleted && !i.deleted).map((i) => i.body.spans?.length ?? 0).join(' ');
const way = () => document.getElementById('tool-mode').textContent;
const hint = () => document.querySelector('#hint span').textContent;

try {
  const tab = await browser.tab();
  await tab.size(1200, 900);
  await tab.open(url('ludwig'));
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Ground' });
  await on(tab, call, 'rectangle', { corners: [[0, 0], [4000, 3000]] });
  await on(tab, call, 'rectangle', { corners: [[3500, 1000], [5500, 2000]] });
  await on(tab, call, 'circle', { center: [1500, 1500], radius: 500 });
  await on(tab, send, { do: 'home' });
  const pick = async (x, y) => tab.click(...await on(tab, place, x, y));

  await on(tab, send, { do: 'pick', tool: 'combine' });
  await until(tab, way, (v) => v === 'Together', 'the way on its key');
  await pick(2000, 3000);
  await until(tab, hint, (v) => v === 'Pick each other shape · Enter ends', 'the next words');
  await pick(5500, 1500);
  await until(tab, paths, (v) => v.startsWith('8 ') && v.split(' ').length === 2, 'one outline of two');

  await on(tab, send, { do: 'pick', tool: 'offset' });
  await pick(2800, 1500);
  await until(tab, hint, (v) => v.startsWith('Pick the side'), 'the region picked');
  await pick(2800, 1600);
  await until(tab, paths, (v) => v.split(' ').length === 4, 'the region narrower, its island wider');
  if (process.env.SHOT) writeFileSync(`${process.env.SHOT}.png`, Buffer.from(await tab.shot(), 'base64'));
} finally {
  await close();
}
