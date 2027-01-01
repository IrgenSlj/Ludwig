// The points of what is picked (V442). On a drawing the end of a line is dragged, and Undo brings it back in one step. In 3D none show at
// first; F9 gives the corners of one solid, and its menu turns them off for 3D alone.
// SHOT=file keeps a picture of them.

import { writeFileSync } from 'node:fs';
import { check } from './common.mjs';
import { hands, on, ready, served, until } from './page.mjs';
import { shaded } from './shade.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  window.pad.chrome.on.fx(pad.commit(pad.call({ id, args })));
};
const last = () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.meta.id === window.pad.pad.chrome().sheet).items.at(-1).meta.id;
const solid = (i) => window.pad.solids.rows[i]?.id;
const steady = () => !window.pad.solids.stale && window.pad.solids.rows.filter((r) => r.places?.length).length;
const marked = () => window.pad.solids.sight.marks.points.map(String).sort();

try {
  const tab = await browser.tab();
  await tab.still();
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Room' });
  await on(tab, call, 'line', { refs: [[0, 0], [3000, 0]] });
  await on(tab, send, { do: 'pick', tool: 'select' });
  const ends = () => {
    const { pad } = window.pad;
    const { items } = JSON.parse(pad.book()).sheets.find((s) => s.head.meta.id === pad.chrome().sheet);
    return items.at(-1).body.spans?.[0].to.map(Math.round).join();
  };
  const was = await on(tab, ends);
  const px = (at) => tab.run(`(() => { const [a, , , d, e, f] = window.pad.pad.view(); const [x, y] = ${JSON.stringify(at)}; return [a * x + e, d * y + f]; })()`);
  await tab.click(...(await px([900, 0])));
  const [from, to] = [await px([3000, 0]), await px([3000, 1000])];
  await tab.drag(from, to);
  const pulled = await until(tab, ends, (now) => now !== was, 'points: the end of the line went');
  check(pulled === '3000,1000', `points: it went up by a metre: ${pulled}`);
  await on(tab, send, { do: 'undo' });
  await until(tab, ends, (now) => now === was, 'points: one Undo brings it back');
  await on(tab, send, { do: 'undo' });
  for (const [name, corners] of [['Wall', [[0, 2000], [4000, 2300]]], ['Post', [[0, 0], [300, 1000]]]]) {
    await on(tab, call, 'rectangle', { corners });
    await on(tab, call, 'extrude', { outline: await on(tab, last), depth: 2700, holes: [], name });
  }
  await hands(tab, '3d');
  await until(tab, steady, (n) => n === 2, 'points: two solids stand in 3D');
  await shaded(tab);
  const [wall, post] = [await on(tab, solid, 0), await on(tab, solid, 1)];
  await on(tab, send, { do: 'pick', tool: 'select' });
  await on(tab, send, { do: 'part', part: wall });
  check((await on(tab, marked)).length === 0, 'points: 3D shows none before it is asked');

  await tab.key('F9');
  const eight = [0, 4000].flatMap((x) => [2000, 2300].flatMap((y) => [0, 2700].map((z) => String([x, y, z])))).sort();
  await until(tab, marked, (now) => now.join(';') === eight.join(';'), 'points: F9 shows the eight corners of the wall');
  if (process.env.SHOT) writeFileSync(process.env.SHOT, Buffer.from(await tab.shot(), 'base64'));
  // The wall goes, and they go along.
  await on(tab, call, 'move', { parts: [wall], rise: 300 });
  await until(tab, marked, (now) => now.length === 8 && now.every((p) => /,300$|,3000$/.test(p)), 'points: they follow the solid');

  await on(tab, () => window.pad.windows.keys.keys.find((k) => k.classList.contains('worked') || !k.hidden).click());
  const inMenu = () => document.querySelector('#views [aria-label=Picked] button')?.ariaPressed;
  await until(tab, inMenu, (is) => is === 'true', 'points: the menu of 3D says that it shows them');
  await on(tab, () => document.querySelector('#views [aria-label=Picked] button').click());
  await until(tab, marked, (now) => now.length === 0, 'points: a press there takes them off in 3D');
  check(await on(tab, () => window.pad.pad.chrome().points.drawing), 'points: and a drawing still shows them');
  await on(tab, () => document.querySelector('#views [aria-label=Picked] button').click());
  await until(tab, marked, (now) => now.length === 8, 'points: and brings them back');
  await tab.key('Escape');
  await on(tab, send, { do: 'part', part: post, more: true });
  await until(tab, marked, (now) => now.length === 0, 'points: two solids show none');
} finally {
  await close();
}
