// Ludwig's own pointer (PLAN OC19) says what a click does, over the drawing and over 3D: an arrow selects, blue over a thing that a
// click takes; with a command's sign it picks what that command works on; a cross with the sign takes a place for it; a hand holds
// the view.

import { check } from './common.mjs';
import { on, ready, served, solid, until } from './page.mjs';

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
  return [shape, css.includes('#3266C4') && 'blue', css.includes('<svg x=') && 'sign'].filter(Boolean).join(' ');
};
/** The places on the screen of a point of the sheet. */
const place = (at) => {
  const [a, b, c, d, e, f] = window.pad.pad.view();
  const { left, top } = document.getElementById('pad').getBoundingClientRect();
  return [left + a * at[0] + c * at[1] + e, top + b * at[0] + d * at[1] + f];
};
/** A point of the 3D view beside every solid. */
const aside = () => {
  const { left, top, width } = window.pad.solids.eye.el.getBoundingClientRect();
  return [left + width / 2, top + 30];
};

/** A place for each part of the instruments on the desk, by the number that the pad has for it. */
const held = () => {
  const all = {};
  for (let y = 60; y < innerHeight - 60; y += 5) for (let x = 90; x < innerWidth - 90; x += 5) {
    const what = window.pad.pad.takes([x, y]);
    if (what < 0) all[what] ??= [x, y];
  }
  return all;
};
/** A place that is on none. */
const clear = () => {
  for (let x = innerWidth - 100; x > 100; x -= 20) if (window.pad.pad.takes([x, 120]) >= 0) return [x, 120];
};

try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.open(url());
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
  const on3 = await until(tab, solid, Boolean, 'pointer: the block is in sight');
  const beside = await on(tab, aside);
  await sees(beside, 'arrow', 'in 3D it is an arrow too');
  await sees(on3, 'arrow blue', 'and blue over a solid');
  await run('move');
  await sees(beside, 'arrow sign', 'in 3D Move waits for a solid');
  await tab.click(...on3);
  await tab.key('Enter');
  await sees(on3, 'cross sign', 'and then for a place');
  await tab.key('Escape');
  await tab.key('Escape');
  await tab.mouse('mousePressed', ...beside, { button: 'right', buttons: 2, clickCount: 1 });
  await tab.mouse('mouseMoved', beside[0] + 30, beside[1] + 10, { button: 'right', buttons: 2 });
  await until(tab, look, (t) => t === 'hand', 'pointer: a hand turns the view', beside);
  await tab.mouse('mouseReleased', beside[0] + 30, beside[1] + 10, { button: 'right', clickCount: 1 });
  await sees(beside, 'arrow', 'and lets it go');

  // Over an instrument it says what a press there does: its signs by the drawing of the pointer, the rest by a hand.
  await on(tab, send, { do: 'mode', mode: 'sketch' });
  const sheet = () => window.pad.pad.chrome().sheets.find((s) => s.id === window.pad.pad.chrome().sheet).name;
  await until(tab, sheet, (name) => name === 'Sketch 1', 'pointer: a sketch lies over the model');
  await run('pen');
  await on(tab, send, { do: 'pick', tool: 'square45' });
  await until(tab, held, (all) => all['-1'] && all['-2'] && all['-3'], 'pointer: a set square has a place to move, turn and size it');
  const parts = await on(tab, held);
  const shapes = [''];
  for (const [what, at] of Object.entries(parts)) {
    await tab.mouse('mouseMoved', ...at);
    shapes.push(await until(tab, () => document.getElementById('pad').style.cursor, (c) => !shapes.includes(c), `pointer: a sign of its own over part ${what}`));
  }
  await tab.mouse('mouseMoved', ...(await on(tab, clear)));
  await until(tab, () => document.getElementById('pad').style.cursor, (c) => c === '', 'pointer: and beside it the pen is back');
} finally {
  await close();
}
