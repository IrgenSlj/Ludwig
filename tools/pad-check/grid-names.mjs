// The names on the lines of the building's grid (DS6): one size at any zoom, always in sight, never on a key or on each other.

import { laid } from '../../apps/pad/gridnames.js';
import { check } from './common.mjs';
import { on, ready, served, until } from './page.mjs';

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
is('a name steps on past a key', spots([up], still, room, [[480, 60, 520, 110]]), '1 500,155');

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
/** Runs a call as the app does: a commit alone does not tell the page. */
const call = (id, args) => window.pad.send({ do: 'row', id, sheet: window.pad.pad.chrome().sheet, args });
const shown = () => window.pad.painter.names?.shown.map(({ name, at, held }) => ({ name, at, held })) ?? [];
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
