// The building's grid in 3D (DS6): its names stand on the ground's near side, a press on one chooses its line, a drag from there
// moves it with the post that stands on it, and a drag from anywhere else turns the view as ever.

import { seen, sized, stood } from '../../apps/pad/gridspace.js';
import { check } from './common.mjs';
import { hands, on, ready, served, until, wait } from './page.mjs';

const is = (what, got, want) => check(JSON.stringify(got) === JSON.stringify(want), `grid-space: ${what}: ${JSON.stringify(got)}, not ${JSON.stringify(want)}`);
// An eye 10 over the ground and 10 before it, looking level along y: x to the right, z up, as deep as y is far.
const eye = [1, 0, 0, 0, 0, 0, 1, 1, 0, 1, 0, 0, 0, -10, 0, 10];
const whole = [0, 0, 200, 200];
is('a line that goes away from the eye, the near end first', seen(eye, { from: [0, 90], to: [0, 0] }, whole, [200, 200]).map((p) => p.map(Math.round)), [[100, 200], [100, 110]]);
is('one that begins behind the eye', seen(eye, { from: [0, -30], to: [0, 90] }, whole, [200, 200])[0].map(Math.round), [100, 200]);
is('one all behind it', seen(eye, { from: [0, -30], to: [0, -20] }, whole, [200, 200]), null);
const rows = stood([0, 1, 2, 3].map((key) => ({ key, name: `${key}`, from: [key / 10, 0], to: [key / 10, 90] })), eye, [200, 200]);
is('names too near each other stand in three rows, the next one has none', rows.map((n) => n.steps), [0, 1, 2]);
is('a name is as large as the model is from there', [sized(0.016), sized(0.02)], [7.2, 9]);
is('at least so large that it can be read, and at most as it is from near by', [sized(0.01), sized(1), sized(1, true)], [6, 10, 11]);
is('and from very far none stands there', sized(0.005), 0);

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => window.pad.pad.commit(window.pad.pad.call({ id, args }));
const names = () => [...(window.pad.solids.grid?.names.values() ?? [])].flatMap((n) => n.shown).map(({ name, at }) => ({ name, at }));
const rested = async () => {
  for (let [still, was] = [0, '']; still < 15; still++) {
    await new Promise(requestAnimationFrame);
    const now = JSON.stringify([...window.pad.solids.grid.names.values()].map((n) => n.shown));
    if (now !== was) [still, was] = [0, now];
  }
};
const chosen = () => ((s) => `${Boolean(s.grid)} ${s.grid_lines?.length ?? 0}`)(window.pad.pad.chrome().status);
const place = () => JSON.parse(window.pad.pad.book()).grids[0].across.map((l) => Math.round(l.place)).join();
// Where the eye puts things on the screen, but not how deep: that follows the solids, which come a moment after a step.
const eyes = () => [...window.pad.solids.brush.seen(window.pad.solids.eye)].filter((_, i) => i % 4 !== 2).map((n) => n.toFixed(4)).join();
const held = { button: 'left', buttons: 1, clickCount: 1 };
try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  await hands(tab, 'design');
  await on(tab, call, 'grid', { steps_across: '7200 7200', steps_up: '8000', binds: 'all' });
  await on(tab, call, 'rectangle', { corners: [[7000, -200], [7400, 200]] });
  const outline = await on(tab, () => {
    const { pad } = window.pad;
    return JSON.parse(pad.book()).sheets.find((s) => (s.id ?? s.meta?.id ?? s.head.meta?.id) === pad.chrome().sheet).items.at(-1).meta.id;
  });
  await on(tab, call, 'extrude', { outline, depth: 3000, name: 'Post' });
  await on(tab, send, { do: 'pick', tool: 'select' });
  await hands(tab, '3d');
  await until(tab, () => window.pad.solids.rows?.length, (n) => n === 1, 'grid-space: 3D shows the post');
  await on(tab, () => window.pad.solids.closer(0.25)); // the post fills the view, the grid is larger
  await until(tab, names, (all) => all.map((n) => n.name).join() === '1,2,3,A,B', 'grid-space: every line has its name');
  await on(tab, rested);
  const large = () => Math.max(...[...window.pad.solids.grid.names.values()].flatMap((n) => n.shown).map((n) => n.r));
  check((await on(tab, large)) <= 10, 'grid-space: and is smaller than on a drawing, where it is 13');
  const at = async (name) => (await on(tab, names)).find((n) => n.name === name).at;
  const two = await at('2');
  await tab.mouse('mouseMoved', ...two);
  await until(tab, () => window.pad.solids.grid.over.length, (n) => n === 1, 'grid-space: the pointer on a name has its line stand out');
  await tab.click(...two);
  await until(tab, chosen, (t) => t === 'true 1', 'grid-space: a press on a name takes its line');
  await wait(600);
  await tab.click(...two);
  await until(tab, chosen, (t) => t === 'true 0', 'grid-space: and the next one the whole grid');
  await on(tab, send, { do: 'cancel' });
  // A drag from the name moves the line on the ground; the view stays.
  const before = await on(tab, eyes);
  await tab.mouse('mouseMoved', ...two);
  await tab.mouse('mousePressed', ...two, held);
  for (const x of [20, 60]) await tab.mouse('mouseMoved', two[0] + x, two[1], held);
  const gone = () => window.pad.solids.grid.now.shift;
  const shift = await until(tab, gone, (s) => s?.by, 'grid-space: a drag from a name moves the line');
  is('the post goes along', shift?.along, [0, 0, 1]);
  is('and stands there', shift?.went.map(({ place, by }) => [place, by]), [[0, [shift?.by, 0, 0]]]);
  await tab.mouse('mouseReleased', two[0] + 60, two[1], { button: 'left', clickCount: 1 });
  await until(tab, place, (t) => t === `0,${7200 + Math.round(shift?.by ?? 0)},14400`, 'grid-space: let go, it stands there');
  check((await on(tab, eyes)) === before, 'grid-space: and the view did not turn');
  await on(tab, send, { do: 'undo' });
  await on(tab, send, { do: 'cancel' });
  // From where nothing lies a drag draws a window, and with the right button it turns the view.
  await tab.drag([600, 740], [660, 740]);
  check((await on(tab, eyes)) === before, 'grid-space: nor does it from beside');
  await tab.turn([600, 740], [660, 740]);
  await until(tab, eyes, (now) => now !== before, 'grid-space: the right button turns it');
  check((await on(tab, place)) === '0,7200,14400', 'grid-space: and moves no line');
} finally {
  close();
}
