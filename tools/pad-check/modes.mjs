// The three modes in a real browser (V267, V273): one switch, each with the tool it was left with. And a mode of one's own
// (M1): copied from one of ours, a tool of another put into it, named, on the switch after a reload, and still the one
// a drawing comes back in from 3D.

import { check } from './common.mjs';
import { on, ready, served, until } from './page.mjs';

const wait = (ms) => new Promise((ok) => setTimeout(ok, ms));

const { url, browser, close } = await served();
const middle = (selector, text) => {
  const all = [...document.querySelectorAll(selector)].filter((e) => e.checkVisibility());
  const el = text ? all.find((e) => e.textContent === text) : all[0];
  if (!el) return null;
  el.scrollIntoView({ block: 'nearest' });
  const r = el.getBoundingClientRect();
  return [r.x + r.width / 2, r.y + r.height / 2];
};
const press = async (tab, ...what) => {
  await on(tab, () => window.pad.send({ do: 'display', display: { ...window.pad.pad.chrome().display, rest: { idle_s: 0, group_s: 0, plain_s: 0 } } }));
  for (let i = 0; i < 100 && !(await on(tab, middle, ...what)); i++) await wait(20);
  return tab.click(...(await on(tab, middle, ...what)));
};
const words = () => [...document.querySelectorAll('#modes > button')].map((b) => b.textContent + (b.getAttribute('aria-pressed') === 'true' ? '*' : '')).join(' ');
const hues = () => [...document.querySelectorAll('#tools .key')].map((k) => k.dataset.hue).join(' ');
const pressed = (text) => [...document.querySelectorAll('.mode-tools button')].find((b) => b.textContent === text)?.getAttribute('aria-pressed');
const watch = () => {
  window.faults = [];
  addEventListener('error', (e) => window.faults.push(e.message));
  addEventListener('unhandledrejection', (e) => window.faults.push(String(e.reason)));
};

/** Copies the mode of this name, puts `tool` in and names the copy. */
async function make(tab, name, tool, called) {
  await press(tab, '#modes .more button');
  await until(tab, () => Boolean(document.querySelector('#mode-sets.on .offer')), Boolean, 'the panel opens');
  await press(tab, `#mode-sets .offer[title$="starts as ${name}"]`);
  await until(tab, () => Boolean(document.querySelector('.mode-tools button')), Boolean, 'a copy shows its tools');
  await until(tab, words, (w) => w.endsWith(`${name} copy*`), 'a copy is on the switch and in hand');
  const was = await on(tab, pressed, tool);
  await press(tab, '.mode-tools button', tool);
  for (let i = 0; i < 50 && (await on(tab, pressed, tool)) !== 'true'; i++) await wait(20);
  check((await on(tab, pressed, tool)) === 'true', `${tool} is in`);
  check(was === 'false', `${tool} was not in ${name}: ${was}`);
  await on(tab, (text) => {
    const el = document.querySelector('#mode-sets input');
    el.focus();
    el.value = text;
    el.blur();
  }, called);
  await until(tab, words, (w) => w.endsWith(`${called}*`), 'its new name is on the switch');
}

try {
  const tab = await browser.tab();
  await tab.size(1200, 900);
  await tab.open(url());
  await ready(tab);
  await on(tab, watch);
  // Each mode has the tool it was left with; at first it is one that draws.
  const tool = () => window.pad.pad.chrome().current;
  await until(tab, words, (w) => w === 'Sketch 2D* 3D', 'one switch for all');
  // Each word has the room it needs (V290), and the thumb lies under the chosen one.
  const rooms = () => [...document.querySelectorAll('#modes > button, #modes > .thumb')].map((b) => [b.offsetLeft, b.offsetWidth]);
  await until(tab, rooms, ([thumb, , flat]) => thumb.join() === flat.join(), 'modes: the thumb lies under 2D');
  const [, sketch, flat, deep] = await on(tab, rooms);
  check(flat[1] < 0.75 * sketch[1] && flat[1] >= 40 && Math.abs(flat[1] - deep[1]) < 2, `modes: a short word takes less room: ${[sketch, flat, deep].map((b) => b[1])}`);
  await on(tab, () => window.pad.send({ do: 'pick', tool: 'circle' }));
  await press(tab, '#modes > button', 'Sketch');
  await until(tab, words, (w) => w === 'Sketch* 2D 3D', 'to Sketch');
  await until(tab, rooms, ([thumb, first]) => thumb.join() === first.join(), 'modes: the thumb goes along');
  await until(tab, tool, (t) => t === 'pencil', 'Sketch opens with the pencil');
  await on(tab, () => window.pad.send({ do: 'pick', tool: 'brush' }));
  await press(tab, '#modes > button', '2D');
  await until(tab, tool, (t) => t === 'circle', '2D has its circle still');
  await press(tab, '#modes > button', 'Sketch');
  await until(tab, tool, (t) => t === 'brush', 'and Sketch its brush');
  // The switch stands still, however many keys a mode has.
  for (const [w, h] of [[1200, 800], [1368, 780], [390, 844], [1200, 900]]) {
    await tab.size(w, h);
    const lefts = [];
    for (const mode of ['design', '3d', 'sketch']) {
      await on(tab, (mode) => window.pad.send({ do: 'mode', mode }), mode);
      await wait(120);
      lefts.push(await on(tab, () => Math.round(document.getElementById('modes').getBoundingClientRect().left)));
    }
    check(new Set(lefts).size === 1, `the switch stands still at ${w} by ${h}: ${lefts}`);
  }
  // An exact circle in Sketch, without another program or module.
  await on(tab, () => window.pad.send({ do: 'pick', tool: 'circle' }));
  const count = () => JSON.parse(window.pad.pad.book()).sheets.flatMap((s) => s.items ?? []).length;
  const before = await on(tab, count);
  await tab.click(600, 400);
  await tab.click(680, 400);
  await until(tab, count, (n) => n === before + 1, 'a circle in Sketch');
  // It lies on a sketch that was laid over the drawing for it, and one undo takes back both.
  const stack = () => window.pad.pad.chrome().sheets.map((s) => `${s.name} ${s.kind}`).join(', ');
  const key = () => document.querySelector('.view-key').textContent;
  const laid = 'Plan paper, Sketch 1 trace';
  check((await on(tab, stack)) === laid, `the first mark lays a sketch: ${await on(tab, stack)}`);
  await until(tab, key, (k) => k === 'Sketch 1', 'the sketch is in hand');
  await on(tab, () => window.pad.send({ do: 'undo' }));
  await until(tab, stack, (s) => s === 'Plan paper', 'the sketch goes with its first mark');
  await on(tab, () => window.pad.send({ do: 'redo' }));
  await until(tab, stack, (s) => s === laid, 'and comes back with it');
  await press(tab, '#modes > button', '2D');
  await until(tab, key, (k) => k === 'Plan', 'in 2D the drawing is in hand');

  await make(tab, '2D', 'Pencil', 'Detail');
  check((await on(tab, hues)).split(' ').includes('draw'), `the pencil's group is on the rail: ${await on(tab, hues)}`);
  check((await on(tab, words)) === 'Sketch 2D 3D Detail*', `named: ${await on(tab, words)}`);
  await on(tab, () => document.querySelector('#mode-sets [aria-label=Close]').click());
  check(!(await on(tab, () => window.pad.pad.chrome().offer)), 'the list of tools goes with the panel');
  await press(tab, '#modes > button', '3D');
  await until(tab, words, (w) => w === 'Sketch 2D 3D* Detail', 'to 3D');
  await on(tab, () => window.pad.windows.shape('beside'));
  await wait(300);
  check((await on(tab, words)) === 'Sketch 2D 3D* Detail', 'a drawing that comes in sight leaves the keys (V411)');
  await press(tab, '#modes > button', 'Detail');
  await until(tab, words, (w) => w === 'Sketch 2D 3D Detail*', 'back to the own one');
  await make(tab, 'Sketch', 'Fillet', 'Study');
  check((await on(tab, words)) === 'Sketch 2D 3D Detail Study*', `one from Sketch beside it: ${await on(tab, words)}`);
  const faults = await on(tab, () => window.faults);
  check(!faults.length, `the page stopped: ${faults}`);
  await tab.open(url());
  await ready(tab);
  await until(tab, words, (w) => w === 'Sketch 2D 3D Detail Study*', 'after a reload');
  await press(tab, '#modes .more button');
  await until(tab, () => Boolean(document.querySelector('#mode-sets.on .danger')), Boolean, 'the panel opens on the mode in hand');
  await press(tab, '#mode-sets .danger');
  await until(tab, words, (w) => w === 'Sketch* 2D 3D Detail', 'removed, it leaves the one it started as');
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(process.env.SHOT, Buffer.from(await tab.shot(), 'base64'));
} finally {
  await close();
}
