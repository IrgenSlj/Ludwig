// In the wireframe a face stops no click (2.45, V448): a small box inside a large one is picked by its line, by a second click on the same
// place, and by a window round it. In a look with faces the large one hides it.

import { check } from './common.mjs';
import { drawn, hands, on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
const last = () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Ground').items.at(-1).meta.id;
/** The names of what is picked. */
const picked = () => window.pad.solids.lit.map((l) => window.pad.solids.rows.find((r) => r.id === l.part).name).join();
/** Px of the window from the middle of the only view, which is the middle of both boxes. */
const from = (dx, dy) => {
  const { eye } = window.pad.solids;
  const r = eye.el.getBoundingClientRect();
  return [r.left + r.width / 2 + dx, r.top + r.height / 2 + dy];
};
/** How many px of the small box's half width show, by where its line is met. */
const half = () => {
  const { solids } = window.pad;
  const [, , w, h] = solids.eye.box;
  solids.x.solid_look(solids.eye.n);
  for (let x = 20; x < w / 2; x++) if (solids.json(solids.x.solid_pick(w / 2 + x, h / 2, 6))?.name === 'Small') return x + 6;
  return 0;
};

try {
  const tab = await browser.tab();
  await tab.still();
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Ground' });
  // A click beside the solids would begin a window there.
  const none = () => on(tab, send, { do: 'part', part: null, place: null });
  for (const [name, a, b] of [['Large', 0, 3000], ['Small', 1000, 2000]]) {
    await on(tab, call, 'rectangle', { corners: [[a, a], [b, b]] });
    await on(tab, call, 'extrude', { outline: await on(tab, last), depth: b - a, holes: [], name });
  }
  await hands(tab, '3d');
  await on(tab, () => window.pad.solids.changed());
  await until(tab, () => window.pad.solids.rows?.filter((r) => r.places?.length).length, (n) => n === 2, 'through: both boxes stand');
  // The small one goes up to the middle of the large one.
  await on(tab, () => window.pad.send({ do: 'part', part: window.pad.solids.rows.find((r) => r.name === 'Small').id }));
  await on(tab, send, { do: 'run', id: 'move' });
  for (const text of ['0,0,0', '0,0,1000']) await on(tab, send, { do: 'typed', text });
  await until(tab, () => JSON.parse(window.pad.pad.book()).parts.find((p) => p.name === 'Small').places[0].origin[2], (z) => z === 1000, 'through: the small box is up');
  await on(tab, send, { do: 'run', id: 'select' });
  await none();
  await until(tab, () => window.pad.solids.stale, (s) => !s, 'through: it is drawn there');
  await on(tab, () => window.pad.windows.show(window.pad.solids.eye, { place: 1 }));
  const wears = async (style, xray) => {
    await on(tab, (style, xray) => window.pad.solids.wears(window.pad.solids.eye, { style, xray }), style, xray);
    await drawn(tab);
  };
  const click = async (dx, dy) => {
    await tab.click(...(await on(tab, from, dx, dy)));
    await drawn(tab);
    return on(tab, picked);
  };
  await wears('white');
  const met = [await click(40, 30), await click(40, 30)];
  check(met.join(' ') === 'Large Large', `through: a painted face hides what lies in the box: ${met}`);
  // Tab goes on to what the face hides, which shows through it, and back (V511).
  const key = async (shift) => {
    await tab.key('Tab', shift ? 8 : 0);
    await drawn(tab);
    return [await on(tab, picked), await on(tab, () => window.pad.solids.covered)].join();
  };
  const tabs = [await key(false), await key(false), await key(true)];
  check(tabs.join(' ') === 'Small,true Large,false Small,true', `through: Tab takes what a face hides, and Shift Tab goes back: ${tabs}`);
  await none();
  await wears('x-ray', [0, 0, 50]);
  const edge = await on(tab, half);
  check(edge > 20, `through: the small box is found by its line: ${edge}`);
  check((await click(edge, 30)) === 'Small', `through: a click on its line picks it: ${await on(tab, picked)}`);
  await none();
  const deeper = [await click(40, 30), await click(40, 30), await click(40, 30)];
  await on(tab, send, { do: 'cycle' });
  await drawn(tab);
  deeper.push(await on(tab, picked));
  check(deeper.join(' ') === 'Large Small Large Small', `through: each click goes one deeper, and Tab too: ${deeper}`);
  await none();
  for (const [ends, way] of [[[-1, 1], 'to the right'], [[1, -1], 'to the left']]) {
    const [a, b] = [await on(tab, from, ends[0] * (edge + 20), -edge - 20), await on(tab, from, ends[1] * (edge + 20), edge + 20)];
    await none();
    await tab.drag(a, b);
    await drawn(tab);
    check((await on(tab, picked)) === 'Small', `through: a window round it, ${way}, takes it alone: ${await on(tab, picked)}`);
  }
} finally {
  await close();
}
