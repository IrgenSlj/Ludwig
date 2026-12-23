// A list of parts on a page, in a real browser (PLAN K2g): put down by a pick, it follows the model, the sheet's settings
// take it off and put it back, and a reload has it.

import { writeFileSync } from 'node:fs';
import { check } from './common.mjs';
import { on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
const lists = () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Sheet 1').head.lists
  ?.map((l) => `${l.role ?? 'all'} ${l.at.map(Math.round)}`).join('; ') ?? '';
const hint = () => document.querySelector('#hint span').textContent;
const place = (x, y) => {
  const m = window.pad.pad.view();
  const r = document.getElementById('pad').getBoundingClientRect();
  return [r.left + m[0] * x + m[2] * y + m[4], r.top + m[1] * x + m[3] * y + m[5]];
};
const frames = () => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
const shot = async (tab, name) => {
  if (process.env.SHOT) writeFileSync(`${process.env.SHOT}-${name}.png`, Buffer.from(await tab.shot(), 'base64'));
};

try {
  const tab = await browser.tab();
  await tab.size(1200, 900);
  await tab.open(url('ludwig'));
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Ground' });
  const boxes = [[[0, 0], [4000, 200]], [[500, 0], [1400, 200]], [[2500, 0], [3300, 200]]];
  for (const corners of boxes) await on(tab, call, 'rectangle', { corners });
  const [wall, one, two] = await on(tab, () => JSON.parse(window.pad.pad.book()).sheets
    .find((s) => s.head.name === 'Ground').items.map((i) => i.meta.id));
  await on(tab, call, 'extrude', { outline: wall, depth: 2500, name: 'Outer wall' });
  await on(tab, call, 'extrude', { outline: one, depth: 2100, name: 'Front door' });
  await on(tab, call, 'extrude', { outline: two, depth: 2100, name: 'Garden door' });
  const ids = await on(tab, () => JSON.parse(window.pad.pad.book()).parts.map((p) => p.meta.id));
  await on(tab, call, 'describe', { part: ids[0], role: 'wall' });
  await on(tab, call, 'describe', { part: ids[1], role: 'door', about: [{ name: 'Fire rating', to: 'EI 30' }, { name: 'Glazed', to: false }] });
  await on(tab, call, 'describe', { part: ids[2], role: 'door', about: [{ name: 'Glazed', to: true }] });
  await on(tab, call, 'subtract', { part: ids[0], with: [ids[1], ids[2]] });

  await on(tab, send, { do: 'new_sheet', kind: 'paper', name: 'Sheet 1' });
  const id = await on(tab, () => window.pad.pad.chrome().sheets.find((s) => s.name === 'Sheet 1').id);
  await on(tab, send, { do: 'look', sheet: id, format: 'A4' });
  await on(tab, send, { do: 'home' });
  const [x, y] = await on(tab, () => {
    const [x0, , , y1] = JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Sheet 1').head.rect;
    return [x0, y1];
  });
  await on(tab, send, { do: 'pick', tool: 'part_list' });
  await until(tab, hint, (t) => t.includes('top left corner'), 'list: the hint says what the pick is');
  await tab.click(...(await on(tab, place, x + 20, y - 40)));
  await until(tab, lists, (l) => l.startsWith('all '), 'list: a pick puts all parts on the page');
  await on(tab, call, 'part_list', { role: 'door', at: [x + 20, y - 100] });
  for (const step of ['undo', 'redo']) await on(tab, send, { do: step });
  await on(tab, frames);
  await shot(tab, 'list');

  // The sheet's settings: a key for each kind the book has, pressed when the page lists it.
  const kinds = () => [...document.querySelectorAll('#sheet-settings [aria-label=Lists] button')]
    .map((b) => b.textContent + (b.ariaPressed === 'true' ? '*' : '')).join(' ');
  const press = (text) => [...document.querySelectorAll('#sheet-settings [aria-label=Lists] button')].find((b) => b.textContent === text).click();
  await on(tab, () => document.querySelector('#foot [title^="Layers"]').click());
  await until(tab, () => document.querySelector('.sheet:not(.layer).on .edit') !== null, (x) => x, 'list: the page is listed');
  await on(tab, () => document.querySelector('.sheet:not(.layer).on .edit').click());
  await until(tab, kinds, (k) => k === 'Parts* Walls Doors*', 'list: the settings say what is listed');
  await on(tab, press, 'Parts');
  await until(tab, kinds, (k) => k === 'Parts Walls Doors*', 'list: a tap takes one off');
  await on(tab, press, 'Walls');
  await until(tab, kinds, (k) => k === 'Parts Walls* Doors*', 'list: and puts one on');
  await shot(tab, 'settings');

  const before = await on(tab, lists);
  await new Promise((r) => setTimeout(r, 900)); // the book is kept 400 ms after a change
  await tab.open(url('ludwig'));
  await ready(tab);
  check((await on(tab, lists)) === before && before.split(';').length === 2, `list: a reload has them: ${before}`);
} finally {
  await close();
}
