// One selection (2.23, V412): with real clicks a line and a post are picked together in 3D, both stay picked on the plan and back,
// Delete takes both and one undo brings them back, and one Move carries both from either view, with one undo.

import { check } from './common.mjs';
import { drawn, hands, on, post, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const SHIFT = 8;
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
/** How many lines and solids are picked, and how many solids the page lights. */
const held = () => {
  const { status, solids } = window.pad.pad.chrome();
  return [status?.selected ?? 0, solids?.length ?? 0, window.pad.solids.lit.length].join(' ');
};
/** The heights on the plan of the line and of each post. */
const stand = () => {
  const book = JSON.parse(window.pad.pad.book());
  const line = book.sheets.find((s) => s.head.name === 'Ground floor').items.at(-1);
  const drawn = line.meta.deleted ? 'no line' : Math.round(line.body.start[1]);
  const posts = book.parts.filter((p) => !p.meta.deleted).flatMap((p) => p.places.map((at) => Math.round(at.origin[1])));
  return `${drawn}: ${posts}`;
};
/** Where this place of the ground shows in 3D. */
const spot = (to) => {
  const { x, eye, json } = window.pad.solids;
  const { left, top, width, height } = eye.el.getBoundingClientRect();
  x.solid_look(eye.n);
  const meets = (u, v) => {
    const { through: p, eye: e } = json.call(window.pad.solids, x.solid_sight(u, v, 0, 0));
    return [p[0] - (e[0] * p[2]) / e[2], p[1] - (e[1] * p[2]) / e[2]];
  };
  let [u, v] = [width / 2, height / 2];
  for (let i = 0; i < 30; i++) {
    const [at, right, down] = [meets(u, v), meets(u + 1, v), meets(u, v + 1)];
    const [a, b, c, d] = [right[0] - at[0], down[0] - at[0], right[1] - at[1], down[1] - at[1]];
    const [p, q] = [to[0] - at[0], to[1] - at[1]];
    const det = a * d - b * c;
    [u, v] = [u + (d * p - b * q) / det, v + (a * q - c * p) / det];
  }
  return [left + u, top + v];
};

try {
  const tab = await browser.tab();
  await tab.still();
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Ground floor' });
  await on(tab, call, 'rectangle', { corners: [[0, 0], [400, 400]] });
  const outline = await on(tab, () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Ground floor').items[0].meta.id);
  await on(tab, call, 'extrude', { outline, depth: 1000, name: 'Post' });
  await on(tab, () => {
    const { pad, send } = window.pad;
    const part = JSON.parse(pad.book()).parts[0].meta.id;
    send({ do: 'row', id: 'array', sheet: pad.chrome().sheet, args: { part, columns: 2, rows: 1, spacing: [2000, 0] } });
  });
  await on(tab, call, 'line', { refs: [[0, -1500], [2400, -1500]] });
  await hands(tab, '3d');
  await until(tab, () => window.pad.solids.rows?.map((r) => r.places?.length ?? 0).join(), (t) => t === '2', 'one set: 3D shows two posts');
  await on(tab, () => (window.pad.solids.keys.zoom_all(), window.pad.solids.closer(0.4)));
  await drawn(tab);

  /** A real click, with Shift where it is one more. */
  const click = async ([x, y], modifiers = 0) => {
    const left = { button: 'left', clickCount: 1, modifiers };
    await tab.mouse('mouseMoved', x, y, { modifiers });
    await drawn(tab);
    await tab.mouse('mousePressed', x, y, { ...left, buttons: 1 });
    await tab.mouse('mouseReleased', x, y, left);
    await drawn(tab);
  };
  const [line, second] = [await on(tab, spot, [1200, -1500]), await on(tab, post, 1)];
  const both = async () => {
    await click(line);
    await until(tab, held, (t) => t === '1 0 0', 'one set: a click in 3D picks the line');
    await click(second, SHIFT);
    await until(tab, held, (t) => t === '1 1 1', 'one set: with Shift the post is picked beside it');
  };
  const was = await on(tab, stand);
  check(was === '-1500: 0,0', `one set: a line and two posts: ${was}`);

  await both();
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(`${process.env.SHOT}-3d.png`, Buffer.from(await tab.shot(), 'base64'));
  await hands(tab, '2d');
  await until(tab, held, (t) => t === '1 1 1', 'one set: on the plan both are picked still');
  await drawn(tab);
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(`${process.env.SHOT}-2d.png`, Buffer.from(await tab.shot(), 'base64'));
  await hands(tab, '3d');
  await until(tab, held, (t) => t === '1 1 1', 'one set: and in 3D again');

  await tab.key('Delete');
  await until(tab, stand, (t) => t === 'no line: 0', 'one set: Delete takes the line and the post');
  await on(tab, send, { do: 'undo' });
  await until(tab, stand, (t) => t === was, 'one set: one undo brings both back');

  for (const view of ['3d', '2d']) {
    await tab.key('Escape');
    await hands(tab, '3d');
    await both();
    await hands(tab, view);
    await on(tab, send, { do: 'run', id: 'move' });
    for (const text of ['0,0', '0,500']) await on(tab, send, { do: 'typed', text });
    await until(tab, stand, (t) => t === '-1000: 0,500', `one set: Move carries both, begun in ${view}`);
    await until(tab, held, (t) => t === '0 0 0', 'one set: and is done with them');
    await on(tab, send, { do: 'undo' });
    await until(tab, stand, (t) => t === was, 'one set: one undo brings both back');
  }

  // Two presses open a solid's outline, though the page is too busy to paint what the first one picked.
  await tab.key('Escape');
  await hands(tab, '3d');
  await drawn(tab);
  const [x, y] = await on(tab, spot, [200, 0]);
  await on(tab, () => {
    const paint = window.requestAnimationFrame;
    const late = [];
    window.requestAnimationFrame = (f) => late.push(f);
    window.paints = () => ((window.requestAnimationFrame = paint), late.forEach((f) => paint(f)));
  });
  for (const clickCount of [1, 2]) {
    await tab.mouse('mousePressed', x, y - 10, { button: 'left', buttons: 1, clickCount });
    await tab.mouse('mouseReleased', x, y - 10, { button: 'left', clickCount });
  }
  await on(tab, () => window.paints());
  await until(tab, held, (t) => t === '1 0 0', 'one set: two quick presses open the outline of the solid');
} finally {
  await close();
}
