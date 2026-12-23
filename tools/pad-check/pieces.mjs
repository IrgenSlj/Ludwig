// Break, Join and Equal parts in a real browser (PLAN F2): by hand on the drawing, with the words beside the tool and the number typed.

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
/** How many spans each path has, in order. */
const paths = () => JSON.parse(window.pad.pad.book()).sheets.flatMap((s) => s.items)
  .filter((i) => i.body.kind === 'path' && !i.meta?.deleted && !i.deleted).map((i) => i.body.spans?.length ?? 0).join(' ');
const hint = () => document.querySelector('#hint span').textContent;

try {
  const tab = await browser.tab();
  await tab.size(1200, 900);
  await tab.open(url('ludwig'));
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Ground' });
  await on(tab, call, 'line', { refs: [[0, 0], [4000, 0]] });
  await on(tab, call, 'line', { refs: [[4000, 0], [4000, 3000]] });
  await on(tab, send, { do: 'home' });
  const pick = async (x, y) => tab.click(...await on(tab, place, x, y));

  await on(tab, send, { do: 'pick', tool: 'equal_parts' });
  await until(tab, () => !document.getElementById('corner-length').hidden, (v) => v, 'the field for the number of parts');
  await tab.click(...await on(tab, () => {
    const r = document.getElementById('corner-length').getBoundingClientRect();
    return [r.left + r.width / 2, r.top + r.height / 2];
  }));
  await on(tab, () => {
    const field = document.getElementById('corner-length');
    field.value = '4';
    field.dispatchEvent(new Event('input', { bubbles: true }));
  });
  await pick(1500, 0);
  await until(tab, paths, (v) => v === '4 1', 'four even parts');

  await on(tab, send, { do: 'pick', tool: 'break' });
  await until(tab, hint, (v) => v === 'Pick the path to break · Tab takes a piece out', 'the words that ask for the path');
  await pick(4000, 1000);
  await until(tab, hint, (v) => v === 'Pick where it breaks', 'the next words');
  await pick(4000, 2000);
  await until(tab, paths, (v) => v === '4 1 1', 'the wall in two');

  await on(tab, send, { do: 'pick', tool: 'select' });
  const from = await on(tab, place, 4300, 3300), to = await on(tab, place, -300, -300);
  await tab.drag(from, to);
  await on(tab, send, { do: 'run', id: 'join' });
  await until(tab, paths, (v) => v === '5', 'one path, its broken wall whole again');
  if (process.env.SHOT) writeFileSync(`${process.env.SHOT}.png`, Buffer.from(await tab.shot(), 'base64'));
} finally {
  await close();
}
