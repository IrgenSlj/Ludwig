// Ludwig's own pointer (PLAN OC19) says what a click does, over the drawing and over 3D: an arrow selects, blue over a thing that a
// click takes; with a command's sign it picks what that command works on; a cross with the sign takes a place for it; a hand holds
// the view.

import { check } from './common.mjs';
import { on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
/** What the pointer looks like at a point of the screen: its shape, whether it is blue and whether it has a sign. */
const look = ([x, y]) => {
  const css = decodeURIComponent(getComputedStyle(document.elementFromPoint(x, y)).cursor);
  const shape = { default: 'arrow', crosshair: 'cross', grabbing: 'hand' }[css.split(', ').at(-1)] ?? css;
  return [shape, css.includes('#3E63C4') && 'blue', css.includes('<rect') && 'sign'].filter(Boolean).join(' ');
};
/** The places on the screen of a point of the sheet. */
const place = (at) => {
  const [a, b, c, d, e, f] = window.pad.pad.view();
  const { left, top } = document.getElementById('pad').getBoundingClientRect();
  return [left + a * at[0] + c * at[1] + e, top + b * at[0] + d * at[1] + f];
};
/** Two points of the 3D view: one on a solid, and one beside them all. */
const solid = () => {
  const { solids } = window.pad;
  if (!solids.x || !solids.eye) return null;
  const { left, top, width, height } = solids.eye.el.getBoundingClientRect();
  solids.x.solid_look(solids.eye.n);
  for (let y = 10; y < height; y += 10) {
    for (let x = 10; x < width; x += 10) {
      const inside = [[0, 0], [8, 0], [0, 8], [-8, 0], [0, -8]].every(([u, v]) => solids.x.solid_pick(x + u, y + v));
      if (inside) return [[left + x, top + y], [left + width / 2, top + 30]];
    }
  }
  return null;
};

try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.open(url('ludwig'));
  await ready(tab);
  const sees = async (at, want, text) => {
    await tab.mouse('mouseMoved', ...at);
    await until(tab, look, (t) => t === want, `pointer: ${text}`, at);
  };
  const run = (id) => on(tab, send, { do: 'run', id });

  await on(tab, send, { do: 'new_figure', name: 'Ground floor' });
  await on(tab, call, 'rectangle', { corners: [[0, 0], [4000, 4000]] });
  await on(tab, send, { do: 'run', id: 'zoom_all' });
  const [line, free] = [await on(tab, place, [2000, 0]), await on(tab, place, [2000, 1300])];
  await run('select');
  await sees(free, 'arrow', 'with nothing in hand it is an arrow');
  await sees(line, 'arrow blue', 'and blue over a line');
  await run('move');
  await sees(free, 'arrow sign', 'Move waits for its things: an arrow with its sign');
  await sees(line, 'arrow blue sign', 'and blue over a line');
  if (process.env.SHOT) {
    const css = await on(tab, () => ['drawing', 'drawing-over', 'hold'].map((n) => getComputedStyle(document.documentElement).getPropertyValue(`--${n}`)));
    (await import('node:fs')).writeFileSync(process.env.SHOT, JSON.stringify(css));
  }
  await tab.click(...line);
  await tab.key('Enter');
  await sees(line, 'cross sign', 'then a place is asked for: a cross with its sign, over a line too');
  await tab.key('Escape');
  await tab.key('Escape');
  await run('line');
  await sees(free, 'cross sign', 'a command that draws has the cross at once');
  await tab.key('Escape');
  await tab.key('Escape');
  await sees(free, 'arrow', 'and Escape brings the arrow back');
  await run('pan');
  await sees(free, 'hand', 'Pan has the hand');
  await run('select');
  await tab.mouse('mousePressed', ...free, { button: 'middle', buttons: 4, clickCount: 1 });
  await until(tab, look, (t) => t === 'hand', 'pointer: and so has the middle button while it holds the drawing', free);
  await tab.mouse('mouseReleased', ...free, { button: 'middle', clickCount: 1 });
  await sees(free, 'arrow', 'until it is let go');

  const outline = await on(tab, () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Ground floor').items[0].meta.id);
  await on(tab, call, 'extrude', { outline, depth: 3000, name: 'Block' });
  await on(tab, send, { do: 'mode', mode: '3d' });
  await until(tab, () => window.pad.solids.rows?.length, (n) => n === 1, 'pointer: 3D shows the block');
  await on(tab, () => window.pad.solids.keys.zoom_all());
  const [on3, beside] = await until(tab, solid, Boolean, 'pointer: the block is in sight');
  await sees(beside, 'arrow', 'in 3D it is an arrow too');
  await sees(on3, 'arrow blue', 'and blue over a solid');
  await run('move');
  await sees(beside, 'arrow sign', 'in 3D Move waits for a solid');
  await tab.click(...on3);
  await tab.key('Enter');
  await sees(on3, 'cross sign', 'and then for a place');
  await tab.key('Escape');
  await tab.key('Escape');
  await tab.mouse('mousePressed', ...beside, { button: 'left', buttons: 1, clickCount: 1 });
  await tab.mouse('mouseMoved', beside[0] + 30, beside[1] + 10, { button: 'left', buttons: 1 });
  await until(tab, look, (t) => t === 'hand', 'pointer: a hand turns the view', beside);
  await tab.mouse('mouseReleased', beside[0] + 30, beside[1] + 10, { button: 'left', clickCount: 1 });
  await sees(beside, 'arrow', 'and lets it go');
} finally {
  await close();
}
