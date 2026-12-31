// A tray and a table top in the page (K5a, K5b): Shell and Rim take a number and a way, then a pick, in 2D and in 3D.

import { check } from './common.mjs';
import { on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
/** What a pick of each part would say, all of them together: with none picked the view itself says one line. */
const facts = () => {
  const all = document.createElement('div');
  all.innerHTML = window.pad.solids.rows.map((r) => window.pad.solids.row(r)).join(' ');
  return all.textContent;
};
const hint = () => document.querySelector('#hint span').textContent;
const way = () => document.getElementById('tool-mode').textContent;
const type = (n) => {
  const field = document.getElementById('corner-length');
  field.value = String(n);
  field.dispatchEvent(new Event('input', { bubbles: true }));
};
const place = (x, y) => {
  const m = window.pad.pad.view();
  const r = document.getElementById('pad').getBoundingClientRect();
  return [r.left + m[0] * x + m[2] * y + m[4], r.top + m[1] * x + m[3] * y + m[5]];
};
/** A point of the 3D view where that part is under the pointer. */
const seen = (name) => {
  const { solids } = window.pad;
  solids.x.solid_look(solids.eye.n);
  for (let y = 100; y < 700; y += 10) {
    for (let x = 100; x < 1100; x += 10) if (solids.json(solids.x.solid_pick(x, y))?.name === name) return [x, y];
  }
  return null;
};

try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Things' });
  await on(tab, call, 'rectangle', { corners: [[0, 0], [400, 200]] });
  await on(tab, call, 'circle', { center: [700, 100], radius: 100 });
  await on(tab, call, 'arc', { start: [1200, 0], center: [1000, 0], end: [800, 0], ccw: true });
  await on(tab, call, 'line', { refs: [[800, 0], [1200, 0]] });
  const [box, disc, arc, line] = await on(tab, () => {
    const figure = JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Things');
    return figure.items.map((i) => i.meta.id);
  });
  await on(tab, call, 'join', { items: [arc, line] });
  await on(tab, call, 'extrude', { outline: box, depth: 100, holes: [], name: 'Tray' });
  await on(tab, call, 'extrude', { outline: disc, depth: 100, holes: [], name: 'Top' });
  await on(tab, call, 'extrude', { outline: arc, depth: 100, holes: [], name: 'Half' });
  await on(tab, send, { do: 'home' });

  await on(tab, send, { do: 'pick', tool: 'shell' });
  await until(tab, hint, (t) => t.includes('Type the wall'), 'finish: the hint asks for the wall');
  check((await on(tab, way)) === 'Top open', 'finish: a shell on a plan is open at the top at first');
  await on(tab, type, 10);
  await tab.click(...(await on(tab, place, 200, 0)));
  await on(tab, send, { do: 'pick', tool: 'rim' });
  await tab.click(...(await on(tab, place, 1000, 0)));
  await until(tab, () => document.getElementById('toast').textContent, (t) => t.includes('sharp corner beside an arc'), 'finish: a round says why it cannot turn a sharp corner beside an arc');

  // 0.4 × 0.2 × 0.1 m less the hollow, 0.38 × 0.18 × 0.09 m.
  await on(tab, send, { do: 'mode', mode: '3d' });
  await until(tab, facts, (t) => t.includes('0.001844 m³'), 'finish: the tray is hollow');
  await on(tab, send, { do: 'pick', tool: 'rim' });
  await until(tab, () => document.getElementById('hint').checkVisibility({ visibilityProperty: true }), Boolean, 'finish: 3D says what to do');
  check(await on(tab, () => document.getElementById('corner-length').checkVisibility({ visibilityProperty: true })), 'finish: and has the number');
  await until(tab, () => Boolean(window.pad.solids.eye), Boolean, 'finish: 3D is drawn');
  await on(tab, type, 20);
  await tab.click(...(await on(tab, seen, 'Top')));
  // π × 0.1² × 0.1 m less the round, whose section of (1 − π/4) × 20² mm² goes once about the axis.
  await until(tab, facts, (t) => /Top[^]*0\.00309007 m³/.test(t), 'finish: the top has a round rim');
  await on(tab, send, { do: 'cycle' });
  await until(tab, way, (t) => t === 'Cut top', 'finish: Tab goes to the next way');
  await on(tab, type, 3);
  await tab.click(...(await on(tab, seen, 'Tray')));
  await until(tab, facts, (t) => !t.includes('0.001844 m³') && !t.includes('no solid'), 'finish: the rim of the tray is cut');
  // Its sharp corners are mitred: each side of its flat rim loses (1 − π/4) × 3² mm² along its whole length but for the corners.
  await on(tab, send, { do: 'undo' });
  await until(tab, facts, (t) => t.includes('0.001844 m³'), 'finish: undo brings its rim back');
  await on(tab, send, { do: 'cycle' });
  await on(tab, send, { do: 'cycle' });
  await on(tab, send, { do: 'cycle' });
  await until(tab, way, (t) => t === 'Round top', 'finish: Tab comes round to the first way');
  await tab.click(...(await on(tab, seen, 'Tray')));
  await until(tab, facts, (t) => !t.includes('0.001844 m³') && !t.includes('no solid') && !t.includes('sharp'), 'finish: the sharp rim of the tray is rounded');
  if (process.env.SHOT) {
    (await import('node:fs')).writeFileSync(process.env.SHOT, Buffer.from(await tab.shot(), 'base64'));
  }
  await on(tab, send, { do: 'undo' });
  await until(tab, facts, (t) => t.includes('0.001844 m³'), 'finish: and as it was, undone');
} finally {
  await close();
}
