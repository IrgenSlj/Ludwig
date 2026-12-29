// Work plane by clicks in 3D (1.2): a face, an edge with a point, and an axis each open a new figure of their own, and the
// drawing that was open stays as it was. Then Move drawing (1.7): the drawing itself goes to another height, with its post.

import { check } from './common.mjs';
import { drawn, on, post, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
const hint = () => document.querySelector('#hint span').textContent;
const mode = () => window.pad.pad.chrome().prefs.mode;
/** The sheets that are there, and the one in hand, with its plane. */
const sheets = () => {
  const { pad } = window.pad;
  const all = JSON.parse(pad.book()).sheets.filter((s) => !s.head.meta.deleted);
  const now = all.find((s) => s.head.meta.id === pad.chrome().sheet);
  return { count: all.length, name: now?.head.name, frame: now?.head.anchor?.frame, first: JSON.stringify(all.find((s) => s.head.name === 'Ground floor')) };
};
/** A point of the screen, inside the post, where the exact reference of this kind is there and passes. */
const reference = (kind, passes) => {
  const { x, eye, json } = window.pad.solids;
  const { left, top, width, height } = eye.el.getBoundingClientRect();
  x.solid_look(eye.n);
  const good = new Function('r', `return ${passes}`);
  for (let v = 4; v < height; v += 4) {
    for (let u = 4; u < width; u += 4) {
      if (!x.solid_pick(u, v)) continue;
      const found = json.call(window.pad.solids, x.solid_reference(u, v, 6, kind));
      if (found && typeof found !== 'string' && good(found)) return [left + u, top + v];
    }
  }
  return null;
};
/** The Shift key, as the browser counts it. */
const SHIFT = 8;
const same = (a, b) => a.length === b.length && a.every((n, i) => Math.abs(n - b[i]) < 1e-9);
try {
  const tab = await browser.tab();
  await tab.still();
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Ground floor' });
  await on(tab, call, 'rectangle', { corners: [[0, 0], [400, 400]] });
  const outline = await on(tab, () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Ground floor').items[0].meta.id);
  await on(tab, call, 'extrude', { outline, depth: 3000, name: 'Post' });
  const start = await on(tab, sheets);

  /** Takes Work plane by its key in 3D, and Tab as often as it needs to come to this way: it opens in the one used last. */
  const way = () => {
    const [plane] = window.pad.pad.chrome().talk.settings;
    return document.body.classList.contains('at-work') && plane?.name === 'Plane' ? plane.ways[plane.on].name : null;
  };
  const take = async (to, wants) => {
    await on(tab, send, { do: 'mode', mode: '3d' });
    await until(tab, post, Boolean, 'work plane: 3D shows the post', 0);
    await until(tab, () => window.pad.solids.stale, (is) => !is, 'work plane: and has read the book');
    await tab.key('w');
    for (let was = await until(tab, way, Boolean, 'work plane: W takes it in hand'), i = 0; was !== to && i < 6; i++) {
      await drawn(tab);
      await tab.key('Tab');
      was = await until(tab, way, (now) => now !== was, 'work plane: Tab goes on to its next way');
    }
    await until(tab, hint, (t) => t.startsWith(wants), `work plane: it wants "${wants}"`);
  };
  const click = async (kind, passes, why) => {
    const px = await until(tab, reference, Boolean, `work plane: ${why} is in sight`, kind, passes);
    await tab.click(...px);
  };
  /** The new figure is in hand in 2D, the first is as it was, and one undo takes the new one away. */
  const opened = async (why, u, v) => {
    const now = await until(tab, sheets, (s) => s.count === start.count + 1 && s.name !== 'Ground floor', `work plane: ${why} opens a figure`);
    check(same(now.frame?.u ?? [], u) && same(now.frame?.v ?? [], v), `work plane: ${why} gives its axes: ${JSON.stringify(now.frame)}`);
    check((await on(tab, mode)) === 'design', `work plane: ${why} goes on in 2D`);
    check(now.first === start.first, `work plane: ${why} leaves the first drawing alone`);
    await on(tab, send, { do: 'undo' });
    await until(tab, sheets, (s) => s.count === start.count, `work plane: one undo takes back what ${why} opened`);
  };

  await take('Face', 'Pick a flat face');
  await click(1, 'r.v[2] === 1 && r.u[0] === 1', 'the front of the post');
  await opened('a face', [1, 0, 0], [0, 0, 1]);

  await take('Edge', 'Pick a straight edge');
  await click(2, 'r[0][2] !== r[1][2]', 'an upright edge');
  await until(tab, hint, (t) => t.startsWith('Pick a point towards the new Y'), 'work plane: an edge asks for one point more');
  await tab.key('Escape');
  await until(tab, () => Boolean(window.pad.pad.chrome().aims), (is) => !is, 'work plane: Escape puts it down');
  check((await on(tab, sheets)).count === start.count, 'work plane: and nothing is made of the edge alone');

  await take('Z', 'Pick the origin');
  await tab.click(...(await on(tab, post, 0)));
  await opened('Z', [1, 0, 0], [0, 1, 0]);

  // Move drawing, from its key to a typed height: the drawing and its post are 2800 higher, and one undo has both back.
  const heights = () => {
    const { sheets, parts } = JSON.parse(window.pad.pad.book());
    const ground = sheets.find((s) => s.head.name === 'Ground floor').head.anchor.frame;
    return [ground, parts.find((p) => (p.def ?? p).name === 'Post')].map((at) => (at.origin ? at : (at.def ?? at).places[0]).origin[2]);
  };
  await on(tab, send, { do: 'mode', mode: '3d' });
  await until(tab, post, Boolean, 'move drawing: 3D shows the post', 0);
  await tab.key('W', SHIFT);
  await until(tab, hint, (t) => t.startsWith('Pick how high Ground floor lies'), 'move drawing: Shift W asks how high');
  await on(tab, send, { do: 'typed', text: '2800' });
  await until(tab, heights, (at) => at.every((z) => z === 2800), 'move drawing: the drawing goes up with its post');
  await until(tab, () => window.pad.solids.stale, (is) => !is, 'move drawing: 3D shows it there');
  check((await on(tab, mode)) === '3d', 'move drawing: it stays in 3D');
  await on(tab, send, { do: 'undo' });
  await until(tab, heights, (at) => at.every((z) => z === 0), 'move drawing: one undo has both back');
} finally {
  await close();
}
