// The names on the lines of the building's grid (DS6): one size at any zoom, always in sight, never on a key or on each other.

import { laid, shifted } from '../../apps/pad/gridnames.js';
import { check } from './common.mjs';
import { on, ready, served, until, wait } from './page.mjs';

const still = [1, 0, 0, 1, 0, 0];
const room = [0, 0, 1000, 800];
const line = (name, from, to) => ({ grid: 1, key: name, name, from, to });
const spots = (...args) => laid(...args).map(({ name, at }) => `${name} ${at.map(Math.round)}`).join(' ');
const up = line('1', [500, 700], [500, 100]);
const is = (what, got, wanted) => check(got === wanted, `grid-names: ${what}: ${got}, not ${wanted}`);

is('a name stands just past the end of its line', spots([up], still, room), '1 500,87');
is('and slides to the edge of the view when that end is out of sight', spots([up], [2, 0, 0, 2, -500, -300], room), '1 500,40');
is('and is gone when its line is', spots([up], [1, 0, 0, 1, 600, 0], room), '');
is('a second one that is too near stands in the row behind', spots([up, line('2', [520, 700], [520, 100])], still, room), '1 500,87 2 520,121');
const four = [0, 5, 10, 15].map((x) => line(`${x}`, [500 + x, 700], [500 + x, 100]));
is('three rows are all there are', laid(four, still, room).length, 3);
is('a line that several plans show at one place is named once', spots([up, line('1', [500, 700], [500, 100])], still, room), '1 500,87');
is('a name steps on past a key', spots([up], still, room, [[480, 60, 520, 110]]), '1 500,155');

is('the words on a line that is moved', shifted({ by: 1000, along: [2, 1, 0] }), '+1\u202f000 · 2 posts, 1 wall go along');
is('the short ones', shifted({ by: 1000, along: [2, 1, 0] }, true), '+1\u202f000 · 2 posts, 1 wall');
is('of one post', shifted({ by: -12_500, along: [1, 0, 0] }), '\u221212\u202f500 · 1 post goes along');
is('of nothing', shifted({ by: 800, along: [0, 0, 0] }), '+800');
is('of what is neither', shifted({ by: 0, along: [0, 0, 3] }), '0 · 3 things go along');

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
/** Runs a call as the app does: a commit alone does not tell the page. */
const call = (id, args) => window.pad.send({ do: 'row', id, sheet: window.pad.pad.chrome().sheet, args });
const shown = () => window.pad.painter.names?.shown.map(({ name, at, held }) => ({ name, at, held })) ?? [];
/** The names once they have stood still for 15 frames: one steps to another row as the keys around it come and go. */
const rested = async () => {
  const { names } = window.pad.painter;
  for (let [still, was] = [0, '']; still < 15; still++) {
    await new Promise(requestAnimationFrame);
    const now = JSON.stringify(names.shown);
    if (now !== was) [still, was] = [0, now];
  }
  return names.shown.map(({ name, at }) => ({ name, at }));
};
/** The names that lie on a key or leave the view. */
const amiss = () => {
  const keys = [...document.querySelectorAll('button')].filter((b) => !b.closest('.panel') && b.getBoundingClientRect().width);
  const r = matchMedia('(pointer: coarse)').matches ? 16 : 13;
  const bad = ([x, y]) => x < r || y < r || x > innerWidth - r || y > innerHeight - r
    || keys.some((k) => ((b) => x + r > b.left && x - r < b.right && y + r > b.top && y - r < b.bottom)(k.getBoundingClientRect()));
  return window.pad.painter.names.shown.filter((n) => bad(n.at)).map((n) => n.name).join();
};

/** All of the drawing and three zooms from there: none may leave the view or lie on a key. */
const looked = async (tab, size, names) => {
  await on(tab, send, { do: 'home' });
  await until(tab, shown, (all) => all.map((n) => n.name).join() === names, `grid-names: ${names} stand on the drawing, ${size}`);
  for (const k of [1.6, 0.4, 0.3]) {
    await on(tab, send, { do: 'zoom', k });
    await until(tab, amiss, (all) => all === '', `grid-names: in sight and off the keys at zoom ${k}, ${size}`);
  }
};

try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.open(url('ludwig'));
  await ready(tab);
  await on(tab, call, 'grid', { steps_across: '7200 7200', steps_up: '8000' });
  await on(tab, send, { do: 'pick', tool: 'select' });
  await looked(tab, 'on a wide screen', '1,2,3,A,B');
  // A line and its name answer the pointer, with their row in the window; a press on the name takes the line.
  await on(tab, send, { do: 'home' });
  await until(tab, shown, (all) => all.length === 5, 'grid-names: all are back');
  await tab.click(...(await on(tab, () => {
    const { left, top, width, height } = document.getElementById('grid-key').getBoundingClientRect();
    return [left + width / 2, top + height / 2];
  })));
  const two = (await on(tab, rested)).find((n) => n.name === '2').at;
  const lit = () => [window.pad.painter.names.over, [...document.querySelectorAll('#grid .lit')]].map((all) => all.map((n) => n.name ?? n.dataset.lines.replace('\n', '+')).join()).join(' ');
  for (const [where, spot] of [['its name', two], ['the line', [two[0] + 4, 500]]]) {
    await tab.mouse('mouseMoved', ...spot);
    await until(tab, lit, (now) => now === '2 2+3', `grid-names: the pointer on ${where} lights the line and its row`);
    await tab.mouse('mouseMoved', two[0] + 150, 500);
    await until(tab, lit, (now) => now === ' ', `grid-names: and off ${where} neither`);
  }
  const row = () => {
    const { left, top } = document.querySelector('#grid .grid-line').getBoundingClientRect();
    return [left + 60, top + 8];
  };
  await tab.mouse('mouseMoved', ...(await on(tab, row)));
  await on(tab, () => Promise.all(document.getElementById('grid').getAnimations({ subtree: true }).map((a) => a.finished.catch(() => {}))));
  await tab.mouse('mouseMoved', ...(await on(tab, row)));
  await until(tab, lit, (now) => now === '2,3 2+3', 'grid-names: the pointer on a row lights its lines');
  const picked = () => window.pad.pad.chrome().status.grid_lines?.length;
  await tab.click(...two);
  await until(tab, picked, (n) => n === 1, 'grid-names: a press on a name takes its line');
  await wait(600);
  await tab.click(...two);
  await until(tab, picked, (n) => n === 0, 'grid-names: and the next one the whole grid');
  await on(tab, send, { do: 'cancel' });
  // A drag from the line moves it, and its name with it; the drawing keeps the line where it was until it is let go.
  const place = () => JSON.parse(window.pad.pad.book()).grids[0].across.map((l) => l.place).join();
  const moving = () => [window.pad.painter.names.shift?.by ?? 0, window.pad.painter.names.shown.find((n) => n.name === '2').at[0]].map(Math.round);
  const held = { button: 'left', buttons: 1, clickCount: 1 };
  await tab.mouse('mouseMoved', two[0], 500);
  await tab.mouse('mousePressed', two[0], 500, held);
  for (const x of [30, 90]) await tab.mouse('mouseMoved', two[0] + x, 520, held);
  const [by] = await until(tab, moving, ([far, x]) => far > 0 && Math.abs(x - two[0] - 90) < 3, 'grid-names: the name goes with the line that is dragged');
  check((await on(tab, place)) === '0,7200,14400', 'grid-names: and nothing is kept before it is let go');
  await tab.mouse('mouseReleased', two[0] + 90, 520, held);
  await until(tab, place, (now) => now === `0,${7200 + by},14400`, 'grid-names: let go, the line stands there');
  await on(tab, send, { do: 'undo' });
  await until(tab, place, (now) => now === '0,7200,14400', 'grid-names: and one undo has it back');
  await on(tab, send, { do: 'cancel' });
  await tab.click(two[0], 500);
  await until(tab, picked, (n) => n === 1, 'grid-names: a press on the line takes it');
  await tab.key('ArrowRight');
  await until(tab, place, (now) => Number(now.split(',')[1]) > 7200, 'grid-names: an arrow key moves the line that is chosen');
  await tab.key('ArrowLeft');
  await until(tab, place, (now) => now === '0,7200,14400', 'grid-names: and the other one back');
  await on(tab, send, { do: 'cancel' });
  // More plans show the same lines: each is named once, and a page where nothing happens comes to rest.
  for (const name of ['Ground floor', 'First floor']) await on(tab, send, { do: 'new_figure', name });
  await looked(tab, 'with three plans', '1,2,3,A,B');
  await on(tab, send, { do: 'home' });
  const asks = () => new Promise((done) => {
    const { requestAnimationFrame: ask } = window;
    let n = 0;
    window.requestAnimationFrame = (f) => (n++, ask.call(window, f));
    setTimeout(() => (window.requestAnimationFrame = ask, done(n)), 300);
  });
  await until(tab, asks, (n) => n === 0, 'grid-names: nothing is drawn again while all stands still');
  await tab.handheld(390, 760);
  await until(tab, () => innerWidth, (w) => w === 390, 'grid-names: the page is as wide as a phone');
  await looked(tab, 'on a phone', '2,A,B');
  await on(tab, call, 'grid', { grid_line: '2', held: true });
  await until(tab, shown, (all) => all.find((n) => n.name === '2')?.held, 'grid-names: a line that is locked says so');
  await on(tab, call, 'layer', { layer: 'Grid', hidden: true });
  await until(tab, shown, (all) => !all.length, 'grid-names: none stand where the layer is hidden');
} finally {
  await close();
}
