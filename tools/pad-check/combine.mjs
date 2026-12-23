// A door taken out of a wall in the page (PLAN K2c): two picks in 2D, one solid in 3D that follows both drawings, and one
// undo gives each its own again.

import { check } from './common.mjs';
import { on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
const facts = () => document.getElementById('solid-facts').innerText;
const hint = () => document.querySelector('#hint span').textContent;
const place = (x, y) => {
  const m = window.pad.pad.view();
  const r = document.getElementById('pad').getBoundingClientRect();
  return [r.left + m[0] * x + m[2] * y + m[4], r.top + m[1] * x + m[3] * y + m[5]];
};

try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.open(url('ludwig'));
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Ground floor' });
  await on(tab, call, 'rectangle', { corners: [[0, 0], [4000, 200]] });
  await on(tab, call, 'rectangle', { corners: [[1000, -50], [1900, 250]] });
  const [plan, wall, door] = await on(tab, () => {
    const figure = JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Ground floor');
    return [figure.head.meta.id, ...figure.items.map((i) => i.meta.id)];
  });
  await on(tab, call, 'extrude', { outline: wall, depth: 2700, holes: [], name: 'Wall' });
  await on(tab, call, 'extrude', { outline: door, depth: 2100, name: 'Door' });
  await on(tab, send, { do: 'home' });

  await on(tab, send, { do: 'pick', tool: 'subtract' });
  await until(tab, hint, (t) => t.includes('the part to change'), 'combine: the hint asks for the wall');
  await tab.click(...(await on(tab, place, 3000, 200)));
  await until(tab, hint, (t) => t.includes('take out of it'), 'combine: then for the door');
  await tab.click(...(await on(tab, place, 1450, 250)));

  await on(tab, send, { do: 'mode', mode: '3d' });
  // 4 × 0.2 × 2.7 m less 0.9 × 0.2 × 2.1 m.
  const cut = await until(tab, facts, (t) => t.includes('1.782 m³'), 'combine: the door is out of the wall');
  check(cut === undefined || /Cut by Door/.test(await on(tab, facts)), 'combine: the wall says what cuts it');
  check(!/Door in one place/.test(await on(tab, facts)), 'combine: the door is seen in the wall alone');
  if (process.env.SHOT) {
    (await import('node:fs')).writeFileSync(process.env.SHOT, Buffer.from(await tab.shot(), 'base64'));
  }

  await on(tab, send, { do: 'row', id: 'move_edge', sheet: plan, args: { edges: [{ item: door, span: 1 }], by: 100 } });
  await until(tab, facts, (t) => t.includes('1.74 m³'), 'combine: a wider door takes more out');
  await on(tab, send, { do: 'undo' });
  await on(tab, send, { do: 'undo' });
  await until(tab, facts, (t) => t.includes('2.16 m³') && t.includes('Door in one place'), 'combine: undone, each is a solid of its own');
} finally {
  await close();
}
