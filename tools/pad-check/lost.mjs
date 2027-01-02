// A solid that cannot be made is never lost in silence (V229): a program's step that would lose one is refused with the
// reason, and the hand that loses one is told at once and can undo. Two pipes, one of which touches the other from within, meet in a
// figure of eight, which is no edge of a solid.

import { check } from './common.mjs';
import { hands, on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  pad.commit(pad.call({ id, args }));
  return JSON.parse(pad.book()).parts.map((p) => p.meta.id);
};
const refused = (id, args) => {
  try {
    window.pad.pad.call({ id, args });
    return 'accepted';
  } catch (e) {
    return e.message;
  }
};
const byHand = (id, args) => window.pad.send({ do: 'row', id, sheet: window.pad.pad.chrome().sheet, args });
const shown = () => window.pad.solids.rows.map((r) => `${r.name}: ${r.refused ? 'lost' : 'stands'}`).join(', ');
const toast = () => document.querySelector('#toast').textContent;

try {
  const tab = await browser.tab();
  await tab.size(1200, 900);
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Pipes' });
  await on(tab, call, 'bar', { lines: [[[0, -500, 0], [0, 500, 0]]], radius: 100, name: 'Along' });
  const [along, across] = await on(tab, call, 'bar', { lines: [[[-500, 0, 20], [500, 0, 20]]], radius: 80, name: 'Across' });
  await hands(tab, '3d');
  await until(tab, shown, (t) => t === 'Along: stands, Across: stands', 'lost: two pipes stand');
  const join = { part: along, with: [across] };
  const said = await on(tab, refused, 'union', join);
  check(said.includes('no solid comes of it. Along: '), `lost: a program is refused with the reason: ${said}`);
  check((await on(tab, shown)) === 'Along: stands, Across: stands', 'lost: and both still stand');
  await on(tab, byHand, 'union', join);
  await until(tab, toast, (t) => t.startsWith('No solid: Along: '), 'lost: the hand is told');
  await on(tab, send, { do: 'undo' });
  await until(tab, shown, (t) => t === 'Along: stands, Across: stands', 'lost: undo brings both back');
} finally {
  await close();
}
