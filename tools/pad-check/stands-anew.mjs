// What stands is changed in place by hand (3.15, V463): a picked post gets another width in Properties, a spring another number of
// turns, a rectangle and a circle other sizes, and the two edges of a ring go together under real clicks.

import { check } from './common.mjs';
import { drawn, hands, on, post, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
/** The id of the path drawn last, all on the plan. */
const last = () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Plan').items.at(-1).meta.id;
/** A solid as it is: its id, the numbers of its places and how wide its outline is. */
const stands = (name) => {
  const book = JSON.parse(window.pad.pad.book());
  const part = book.parts.find((p) => p.name === name && !p.meta.deleted);
  const places = part.places.map((at, i) => at.id ?? i);
  return `${part.meta.id}: ${places} ${window.sides(part.outline)}`;
};
/** How wide and how long the path of this id is, rounded. */
const sides = (id) => {
  const item = JSON.parse(window.pad.pad.book()).sheets.flatMap((s) => s.items).find((i) => i.meta.id === id);
  const at = [item.body.start, ...item.body.spans.map((s) => s.to)];
  return [0, 1].map((k) => Math.round(Math.max(...at.map((p) => p[k])) - Math.min(...at.map((p) => p[k])))).join(' x ');
};
const row = (label) => window.field(label)?.value ?? null;
const reach = (label) => {
  const el = window.field(label);
  el.focus();
  el.select();
};
/** The field of Properties that stands beside these words. */
const field = (label) => [...document.querySelectorAll('#properties label.field')].find((l) => l.firstChild.textContent === label)?.querySelector('input');
/** Where this place of the plan is on the screen. */
const spot = (x, y) => {
  const { a, b, c, d, e, f } = new DOMMatrix(window.pad.pad.view());
  return [a * x + c * y + e, b * x + d * y + f];
};

try {
  const tab = await browser.tab();
  await tab.still();
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  await on(tab, (f) => void (window.sides = new Function(`return ${f}`)()), sides.toString());
  await on(tab, (f) => void (window.field = new Function(`return ${f}`)()), field.toString());
  await on(tab, send, { do: 'new_figure', name: 'Plan' });
  await on(tab, send, { do: 'mode', mode: 'design' });
  /** A value typed in a row of Properties, as a person does. */
  const typed = async (label, text) => {
    await until(tab, row, (v) => v !== null, `stands anew: Properties has the row ${label}`, label);
    await on(tab, reach, label);
    await tab.type(text);
    await tab.key('Enter');
  };

  await on(tab, call, 'box', { corners: [[-100, -100], [100, 100]], height: 2700, name: 'Post' });
  const id = await on(tab, () => JSON.parse(window.pad.pad.book()).parts[0].meta.id);
  await on(tab, call, 'array', { part: id, columns: 3, rows: 1, spacing: [2000, 0] });
  const was = await on(tab, stands, 'Post');
  check(was === `${id}: 0,1,2 200 x 200`, `stands anew: three posts: ${was}`);
  await hands(tab, '3d');
  await until(tab, () => window.pad.solids.rows?.map((r) => r.places?.length ?? 0).join(), (t) => t === '3', 'stands anew: 3D shows them');
  await on(tab, () => (window.pad.solids.keys.zoom_all(), window.pad.solids.closer(0.6)));
  await drawn(tab);
  await tab.click(...(await on(tab, post, 1)));
  await until(tab, () => document.getElementById('props-key').disabled, (off) => off === false, 'stands anew: a post is picked');
  if ((await on(tab, () => document.getElementById('properties').checkVisibility())) === false) await on(tab, () => document.getElementById('props-key').click());
  await typed('Width, mm', '400');
  await until(tab, stands, (t) => t === `${id}: 0,1,2 400 x 200`, 'stands anew: all three are wider, in their places', 'Post');
  await typed('Length, mm', '300');
  await until(tab, stands, (t) => t === `${id}: 0,1,2 400 x 300`, 'stands anew: and longer', 'Post');
  await on(tab, send, { do: 'undo' });
  await on(tab, send, { do: 'undo' });
  await until(tab, stands, (t) => t === was, 'stands anew: a step each', 'Post');

  // The number of turns is a number, and was sent as a text.
  await on(tab, call, 'helix', { center: [0, 3000], radius: 300, height: 900, turns: 5, tube: 20, name: 'Spring' });
  await on(tab, () => window.pad.send({ do: 'part', part: JSON.parse(window.pad.pad.book()).parts.at(-1).meta.id }));
  await typed('Turns', '7');
  await until(tab, row, (v) => v === '7', 'stands anew: the spring goes round seven times', 'Turns');
  check((await on(tab, () => document.querySelector('#properties .wrong')?.textContent ?? '')) === '', 'stands anew: and nothing is refused');

  // On the plan a rectangle and a circle have their sizes too.
  await hands(tab, 'design');
  await tab.key('Escape');
  await on(tab, call, 'rectangle', { corners: [[0, 5000], [3000, 7000]] });
  const outer = await on(tab, last);
  await on(tab, call, 'rectangle', { corners: [[200, 5200], [2800, 6800]] });
  const inner = await on(tab, last);
  await on(tab, call, 'circle', { center: [5000, 6000], radius: 500 });
  const round = await on(tab, last);
  await on(tab, send, { do: 'pick', tool: 'select' });
  await on(tab, send, { do: 'run', id: 'zoom_fit' });
  await drawn(tab);
  await tab.click(...(await on(tab, spot, 5500, 6000)));
  await typed('Radius', '600');
  await until(tab, row, (v) => v === '600', 'stands anew: the circle has another radius', 'Radius');
  check(await on(tab, (id) => JSON.parse(window.pad.pad.book()).sheets.some((s) => s.items.some((i) => i.meta.id === id && !i.meta.deleted)), round), 'stands anew: and is the same circle');

  // A ring: Tab twice has its other edge go along.
  await on(tab, call, 'extrude', { outline: outer, holes: [inner], depth: 100, name: 'Band' });
  await tab.key('Escape');
  await on(tab, send, { do: 'pick', tool: 'move_edge' });
  await tab.tabKey();
  await tab.tabKey();
  await until(tab, () => document.getElementById('hint').textContent, (t) => t.includes('Ring’s other edge') || t.includes("Ring's other edge"), 'stands anew: the line says what goes along');
  await tab.click(...(await on(tab, spot, 3000, 6000)));
  for (const c of '500') await tab.key(c);
  await tab.key('Enter');
  const both = () => [window.sides(window.ring[0]), window.sides(window.ring[1])].join(' | ');
  await on(tab, (ring) => void (window.ring = ring), [outer, inner]);
  await until(tab, both, (t) => t === '3500 x 2000 | 3100 x 1600', 'stands anew: the ring is longer and as wide as it was');
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(`${process.env.SHOT}-ring.png`, Buffer.from(await tab.shot(), 'base64'));
  await on(tab, send, { do: 'undo' });
  await until(tab, both, (t) => t === '3000 x 2000 | 2600 x 1600', 'stands anew: one undo brings both back');
} finally {
  await close();
}
