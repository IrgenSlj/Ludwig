// An elevation in the page, in a real browser (PLAN K4): three picks on the plan, and the parts are seen from there; it
// follows the drawing in one step; a tap in the list of views brings the house behind the wall in dashed lines, on a layer
// of their own; a page has it to scale; a reload brings it back.

import { writeFileSync } from 'node:fs';
import { check } from './common.mjs';
import { on, ready, served, until } from './page.mjs';

const { url, browser, asked, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
/** The lines of a kind (`seen`, `hidden`, `cut`), each as `x, y, x, y`, in the order of their names. */
const lines = (kind = 'seen') => {
  const { sheets } = JSON.parse(window.pad.pad.book());
  const drawn = sheets.find((s) => s.head.name === 'Elevation 1' && !s.head.meta.deleted);
  return (drawn?.items ?? [])
    .filter((i) => !i.meta.deleted && i.meta.id.startsWith(`${kind}/`))
    .map(({ body: { start, spans } }) => [...start, ...spans.at(-1).to].map(Math.round).join())
    .sort().join(' ');
};
const hint = () => document.querySelector('#hint span').textContent;
/** A point of the figure, in model mm, on the screen. */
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
  // A house of 4 by 3 m, 2.5 m high, and a wall before it, 1 m high.
  await on(tab, call, 'rectangle', { corners: [[1000, 2000], [5000, 5000]] });
  await on(tab, call, 'rectangle', { corners: [[0, 1000], [3000, 1200]] });
  const [house, wall] = await on(tab, () => JSON.parse(window.pad.pad.book()).sheets
    .find((s) => s.head.name === 'Ground').items.map((i) => i.meta.id));
  await on(tab, call, 'extrude', { outline: house, depth: 2500, name: 'House' });
  await on(tab, call, 'extrude', { outline: wall, depth: 1000, name: 'Wall' });
  await on(tab, send, { do: 'home' });
  check(!asked.includes('solid.wasm'), 'elevation: parts alone do not bring the 3D module');

  // Along the wall's front, looked at from below on the plan.
  await on(tab, send, { do: 'pick', tool: 'elevation' });
  await until(tab, hint, (t) => t.includes('where the line starts that you look from'), 'the hint asks where to look from');
  await tab.click(...(await on(tab, place, 0, 1000)));
  await until(tab, hint, (t) => t.includes('where it ends'), 'then for the end');
  await tab.click(...(await on(tab, place, 3000, 1000)));
  await until(tab, hint, (t) => t.includes('the side to look at'), 'then for the side');
  await tab.click(...(await on(tab, place, 2000, 3500)));

  const SEEN = '0,0,0,1000 0,0,3000,0 0,1000,3000,1000 1000,1000,1000,2500 1000,2500,5000,2500 3000,0,3000,1000 3000,0,5000,0 5000,0,5000,2500';
  await until(tab, lines, (l) => l === SEEN, 'elevation: the lines that are seen');
  check((await on(tab, lines, 'hidden')) === '', `elevation: hidden lines are off: ${await on(tab, lines, 'hidden')}`);
  check(asked.includes('solid.wasm'), 'elevation: the 3D module came for it');
  check(await on(tab, () => document.getElementById('solid').hidden), 'elevation: and 3D stays closed');

  // The wall drawn to 4 m: more of the house is hidden, in the same step; one undo takes both back.
  await on(tab, call, 'move_edge', { edges: [{ item: wall, span: 1 }], by: 1000 });
  check((await on(tab, lines, 'seen')).includes('4000,0,5000,0'), `elevation: it follows: ${await on(tab, lines, 'seen')}`);
  await on(tab, send, { do: 'undo' });
  check((await on(tab, lines, 'seen')) === SEEN, 'elevation: one undo takes both back');

  // The project's views list it by kind, and one tap opens it.
  const views = () => [...document.querySelectorAll('#views [role=group]')].filter((g) => /^(Plans|Elevations)$/.test(g.ariaLabel))
    .map((g) => `${g.ariaLabel}: ${[...g.querySelectorAll('button')].map((b) => b.textContent + (b.ariaPressed === 'true' ? '*' : ''))}`).join('; ');
  await on(tab, () => document.querySelector('.view-key').click());
  await until(tab, views, (v) => v.endsWith('Elevations: Elevation 1'), 'the views list it');
  await on(tab, () => [...document.querySelectorAll('#views button')].find((b) => b.textContent === 'Elevation 1').click());
  await until(tab, views, (v) => v.endsWith('Elevations: Elevation 1*'), 'one tap opens it');
  // It is what lies beyond its line, so there is one thing to switch: the house behind the wall.
  check((await on(tab, () => [...document.querySelectorAll('#views [aria-label=Shows] button')].map((b) => b.textContent).join())) === 'Hidden lines', 'elevation: its one switch');
  await on(tab, () => document.querySelector('#views [aria-label=Shows] button').click());
  await until(tab, () => document.querySelector('#views [aria-label=Shows] button').ariaPressed, (p) => p === 'true', 'one tap shows hidden lines');
  check((await on(tab, lines, 'hidden')) === '1000,0,1000,1000', `elevation: the house behind the wall: ${await on(tab, lines, 'hidden')}`);
  await on(tab, () => document.querySelector('.view-key').click());
  await on(tab, send, { do: 'home' });

  // A length is read on it as on any figure.
  const top = await on(tab, () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Elevation 1')
    .items.find((i) => [...i.body.start, ...i.body.spans[0].to].map(Math.round).join() === '1000,2500,5000,2500').meta.id);
  const end = (t) => ({ on: 'end', curve: { item: top }, t });
  await on(tab, call, 'dimension', { a: end(0), b: end(1), line: [1000, 3000], along: 0 });
  for (const step of ['undo', 'redo']) await on(tab, send, { do: step });
  await on(tab, frames);
  await shot(tab, 'elevation');

  // The layer of the hidden lines: one step hides them all, here and wherever the elevation is shown.
  const layer = await on(tab, () => JSON.parse(window.pad.pad.book()).layers.find((l) => l.name === 'Hidden lines')?.dash);
  check(layer === 'dashed', `elevation: hidden lines have a dashed layer of their own: ${layer}`);

  const id = await on(tab, () => window.pad.pad.chrome().sheets.find((s) => s.name === 'Elevation 1').id);
  await on(tab, send, { do: 'new_sheet', kind: 'paper', name: 'Sheet 1' });
  const middle = await on(tab, () => {
    const [x0, y0, x1, y1] = JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Sheet 1').head.rect;
    return [(x0 + x1) / 2, (y0 + y1) / 2];
  });
  await on(tab, call, 'place_view', { figure: id, scale: 50, middle });
  for (const step of ['undo', 'redo', 'home']) await on(tab, send, { do: step });
  await on(tab, frames);
  await shot(tab, 'page');

  const before = await on(tab, lines, 'seen');
  await new Promise((r) => setTimeout(r, 900)); // the book is kept 400 ms after a change
  await tab.open(url('ludwig'));
  await ready(tab);
  check((await on(tab, lines, 'seen')) === before && before.length > 0, 'elevation: a reload has it');
} finally {
  await close();
}
