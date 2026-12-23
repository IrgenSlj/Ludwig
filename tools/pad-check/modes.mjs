// A mode of one's own in a real browser (PLAN M1): copied from one of ours, a tool of the pad put into it, named, on the
// switch after a reload, and still the one a drawing comes back in from 3D. In the pad too, where the exact tools come later.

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

/** Copies the first mode, puts `tool` in and names it. */
async function make(tab, first, tool) {
  await press(tab, '#modes .more button');
  await until(tab, () => Boolean(document.querySelector('#mode-sets.on .offer')), Boolean, 'the panel opens');
  await press(tab, '#mode-sets .offer');
  await until(tab, () => Boolean(document.querySelector('.mode-tools button')), Boolean, 'a copy shows its tools');
  const copied = await on(tab, words);
  check(copied.endsWith(`${first} copy*`), `a copy is on the switch and in hand: ${copied}`);
  const was = await on(tab, pressed, tool);
  await press(tab, '.mode-tools button', tool);
  for (let i = 0; i < 50 && (await on(tab, pressed, tool)) !== 'true'; i++) await wait(20);
  check((await on(tab, pressed, tool)) === 'true', `${tool} is in`);
  check(was === 'false', `${tool} was not in ${first}: ${was}`);
  await on(tab, () => {
    const name = document.querySelector('#mode-sets input');
    name.focus();
    name.value = 'Detail';
    name.blur();
  });
  await until(tab, words, (w) => w.endsWith('Detail*'), 'its new name is on the switch');
}

try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.open(url('ludwig'));
  await ready(tab);
  await on(tab, watch);
  await make(tab, '2D', 'Pencil');
  check((await on(tab, hues)).split(' ').includes('draw'), `the pencil's group is on the rail: ${await on(tab, hues)}`);
  check((await on(tab, words)) === '2D 3D Detail*', `named: ${await on(tab, words)}`);
  await on(tab, () => document.querySelector('#mode-sets [aria-label=Close]').click());
  check(!(await on(tab, () => window.pad.pad.chrome().offer)), 'the list of tools goes with the panel');
  await press(tab, '#modes > button', '3D');
  await until(tab, words, (w) => w === '2D 3D* Detail', 'to 3D');
  await on(tab, () => window.pad.windows.shape('beside'));
  await until(tab, words, (w) => w === '2D 3D Detail*', 'a drawing comes back in the mode it was left in');
  const faults = await on(tab, () => window.faults);
  check(!faults.length, `the page stopped: ${faults}`);
  await tab.open(url('ludwig'));
  await ready(tab);
  await until(tab, words, (w) => w === '2D 3D Detail*', 'after a reload');

  const pad = await browser.tab();
  await pad.size(1200, 800);
  await pad.open(url('pad'));
  await ready(pad);
  await on(pad, watch);
  await make(pad, 'Sketch', 'Circle');
  check((await on(pad, words)) === 'Sketch Design Detail*', `the pad has its own: ${await on(pad, words)}`);
  await pad.open(url('pad'));
  await ready(pad);
  await until(pad, words, (w) => w === 'Sketch Design Detail*', 'the pad after a reload');
  await until(pad, hues, (all) => all.split(' ').includes('lines'), 'with its exact tool after a reload');
  await press(pad, '#modes .more button');
  await until(pad, () => Boolean(document.querySelector('#mode-sets.on .danger')), Boolean, 'the panel opens on the mode in hand');
  await press(pad, '#mode-sets .danger');
  await until(pad, words, (w) => w === 'Sketch* Design', 'removed, it leaves the one it started as');
} finally {
  await close();
}
