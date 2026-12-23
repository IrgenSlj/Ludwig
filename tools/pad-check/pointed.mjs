// Level marks and leaders in a real browser (PLAN F4): the height of a point in its figure, there and through a view on a
// page, over another line after Tab, and words typed where their arrow starts.

import { writeFileSync } from 'node:fs';
import { check } from './common.mjs';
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
const marks = () => JSON.parse(window.pad.pad.book()).sheets.flatMap((s) => s.items)
  .filter((i) => i.body.kind === 'dimension' && !i.meta.deleted).map((i) => i.body.text).join(' ');
const hint = () => document.querySelector('#hint span').textContent;
const type = (text) => {
  const field = document.querySelector('#note');
  field.value = text;
  field.dispatchEvent(new Event('input', { bubbles: true }));
};

try {
  const tab = await browser.tab();
  await tab.size(1200, 900);
  await tab.open(url('ludwig'));
  await ready(tab);
  const pick = async (...points) => {
    for (const [x, y] of points) await tab.click(...(await on(tab, place, x, y)));
  };
  await on(tab, send, { do: 'new_figure', name: 'Section' });
  await on(tab, call, 'rectangle', { corners: [[0, -150], [4000, 2700]] });
  await on(tab, send, { do: 'home' });

  await on(tab, send, { do: 'pick', tool: 'level_mark' });
  await until(tab, hint, (t) => t.includes('Pick the point'), 'pointed: the hint asks for the point');
  await pick([0, 2700], [-400, 2700], [0, -150], [-400, -100]);
  await until(tab, marks, (t) => t === '+2.700 -0.150', 'pointed: two heights with their signs');
  await on(tab, send, { do: 'cycle' });
  await until(tab, hint, (t) => t.includes('counts as zero'), 'pointed: Tab asks for the zero');
  await pick([4000, -150], [4000, 2700], [4400, 2700]);
  await until(tab, marks, (t) => t === '+2.700 -0.150 +2.850', 'pointed: a height over the line picked first');
  await on(tab, send, { do: 'cycle' });

  await on(tab, send, { do: 'pick', tool: 'leader' });
  await pick([2000, 2700], [2500, 3000]);
  await until(tab, () => document.querySelector('#note').checkVisibility(), Boolean, 'pointed: the words are asked for');
  await on(tab, type, 'Oak, oiled');
  await on(tab, send, { do: 'pick', tool: 'select' });
  await until(tab, marks, (t) => t.endsWith('Oak, oiled'), 'pointed: and kept');
  await on(tab, send, { do: 'home' });
  if (process.env.SHOT) writeFileSync(`${process.env.SHOT}-figure.png`, Buffer.from(await tab.shot(), 'base64'));

  // On the page, through its view.
  const figure = await on(tab, () => window.pad.pad.chrome().sheets.find((s) => s.name === 'Section').id);
  await on(tab, send, { do: 'new_sheet', kind: 'paper', name: 'Sheet 1' });
  const id = await on(tab, () => window.pad.pad.chrome().sheets.find((s) => s.name === 'Sheet 1').id);
  await on(tab, send, { do: 'look', sheet: id, format: 'A4' });
  const [x0, y0, x1, y1] = await on(tab, () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Sheet 1').head.rect);
  const middle = [(x0 + x1) / 2, (y0 + y1) / 2];
  await on(tab, call, 'place_view', { figure, scale: 50, middle });
  await on(tab, send, { do: 'home' });
  await on(tab, send, { do: 'pick', tool: 'level_mark' });
  const seen = (x, y) => [middle[0] + (x - 2000) / 50, middle[1] + (y - 1275) / 50];
  await pick(seen(0, 2700), seen(-500, 2700));
  await until(tab, marks, (t) => (t.match(/\+2\.700/g) ?? []).length === 2, 'pointed: the page says the height of the figure');
  check((await on(tab, () => document.getElementById('toast').textContent)) === '', 'pointed: with nothing refused');
  if (process.env.SHOT) writeFileSync(`${process.env.SHOT}-page.png`, Buffer.from(await tab.shot(), 'base64'));
} finally {
  await close();
}
