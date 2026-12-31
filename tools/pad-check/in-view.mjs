// A command works in the view in hand (V428), and a line is picked in 3D as a solid is (V410): by clicks in 3D alone a line
// in front of a post is picked and one behind it is not, a window takes lines and solid, Trim shortens a line, a stair
// rises between two places, and Pan moves the view. No click lands in a drawing, for none is in sight.

import { check } from './common.mjs';
import { drawn, hands, on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
const chrome = () => {
  const { current, in_space: space, status, solids, notice } = window.pad.pad.chrome();
  return { current, space: Boolean(space), lines: status?.selected ?? 0, solids: solids?.length ?? 0, notice: notice?.text };
};
const parts = () => JSON.parse(window.pad.pad.book()).parts.filter((p) => !p.meta.deleted).length;
/** The point of the screen where the line of sight meets the plan at this place. */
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
  await on(tab, call, 'rectangle', { corners: [[0, 0], [3000, 300]] });
  const outline = await on(tab, () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Ground floor').items[0].meta.id);
  await on(tab, call, 'extrude', { outline, depth: 3000, name: 'Post' });
  // Before the post, across that one, and behind the post.
  for (const refs of [[[-1000, -2000], [4000, -2000]], [[1000, -3000], [1000, -1000]], [[1000, 1000], [2000, 1000]]]) await on(tab, call, 'line', { refs });
  await hands(tab, '3d');
  await until(tab, () => window.pad.solids.rows?.length, (n) => n === 1, 'in view: 3D shows the post');
  // All of the solids, and round them the lines.
  await on(tab, () => (window.pad.solids.keys.zoom_all(), window.pad.solids.closer(0.3)));
  await drawn(tab);
  const click = async (to) => {
    await tab.click(...(await on(tab, spot, to)));
    await drawn(tab);
  };
  const lines = () => {
    const sheet = JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Ground floor');
    return sheet.items.filter((i) => !i.meta.deleted).length;
  };

  await click([3000, -2000]);
  await until(tab, chrome, (c) => c.lines === 1 && !c.solids && c.space, 'in view: a click takes the line before the post');
  await click([1500, 1000]);
  await until(tab, chrome, (c) => !c.lines && c.solids === 1, 'in view: the line behind the post is not there for a click: the post is');
  await tab.key('Escape');
  await until(tab, chrome, (c) => !c.lines && !c.solids, 'in view: Escape lets it go');
  await click([2000, -3500]);
  await tab.click(...(await on(tab, spot, [-1500, 2500])));
  await until(tab, chrome, (c) => c.lines >= 2, 'in view: a window to the left takes the lines it touches');
  await tab.key('Escape');

  const had = await on(tab, lines);
  await on(tab, send, { do: 'run', id: 'trim' });
  await click([3500, -2000]);
  await until(tab, () => {
    const sheet = JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Ground floor');
    const ends = sheet.items.filter((i) => !i.meta.deleted).map((i) => JSON.stringify(i));
    return ends.filter((t) => t.includes('4000')).length;
  }, (n) => n === 0, 'in view: Trim takes the end of a line in 3D');
  check((await on(tab, lines)) === had, 'in view: and leaves the rest of it');
  await tab.key('Escape');

  await on(tab, send, { do: 'run', id: 'stair' });
  check((await on(tab, chrome)).space, 'in view: Stair stays in 3D');
  await click([-1000, -5000]);
  await click([3000, -5000]);
  await tab.key('Enter');
  const made = await on(tab, parts);
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(process.env.SHOT, Buffer.from(await tab.shot(), 'base64'));
  check(made === 2, `in view: a stair is made by clicks in 3D: ${made} ${JSON.stringify(await on(tab, chrome))}`);
  await tab.key('Escape');
  await tab.key('Escape');

  await on(tab, send, { do: 'run', id: 'pan' });
  await drawn(tab);
  const eye = () => window.pad.solids.x && JSON.stringify(window.pad.solids.json(window.pad.solids.x.solid_sight(300, 300, 0, 0)));
  const before = await on(tab, eye);
  await tab.mouse('mousePressed', 500, 700, { button: 'left', clickCount: 1 });
  await tab.mouse('mouseMoved', 560, 720, { button: 'left', buttons: 1 });
  await tab.mouse('mouseMoved', 620, 740, { button: 'left', buttons: 1 });
  await tab.mouse('mouseReleased', 620, 740, { button: 'left', clickCount: 1 });
  // Aslant by perspective it is only nearly the same way.
  const way = (seen) => JSON.parse(seen).away;
  await until(tab, eye, (now) => now !== before && Math.abs(way(now) / way(before) - 1) < 0.5, 'in view: with Pan in hand a drag moves the view of 3D');
} finally {
  await close();
}
