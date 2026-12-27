// The colours of the pen's key, in a real browser: white, yellow and the others beside the palette, and the last key that
// doubles them and goes back to the first, kept for the next time the page is opened; on a phone they stay in the window.

import { writeFileSync } from 'node:fs';
import { check } from './common.mjs';
import { on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const shown = () => [...document.querySelectorAll('#column .swatch')].filter((e) => e.checkVisibility()).map((e) => e.getAttribute('aria-label'));
const inside = () => {
  const r = document.getElementById('column').getBoundingClientRect();
  return r.left >= 0 && r.top >= 0 && r.right <= innerWidth && r.bottom <= innerHeight;
};
const open = () => document.querySelector('#values .key.swatch').click();
const press = (value) => document.querySelector(`#column [data-value="${value}"]`).click();
const shot = async (tab, name) => {
  if (process.env.SHOT) writeFileSync(`${process.env.SHOT}-${name}.png`, Buffer.from(await tab.shot(), 'base64'));
};
const begin = async (tab, picks) => {
  await tab.open(url());
  await ready(tab);
  await on(tab, (all) => all.forEach((cmd) => window.pad.send(cmd)), picks);
  await until(tab, () => !!document.querySelector('#values .key.swatch'), Boolean, 'colours: the pen has a key for its colour');
  await on(tab, open);
};

try {
  const tab = await browser.tab();
  await tab.size(390, 780);
  await begin(tab, [{ do: 'mode', mode: 'sketch' }, { do: 'pick', tool: 'pen' }]);
  const first = await until(tab, shown, (s) => s.length === 15, 'colours: the first fifteen');
  for (const name of ['White', 'Light grey', 'Beige', 'Yellow', 'Red']) check(first.includes(name), `colours: ${name} is one of the first`);
  await shot(tab, 'colours-16');
  await on(tab, press, 'more');
  await until(tab, shown, (s) => s.length === 31, 'colours: twice as many');
  await on(tab, press, 'more');
  const every = await until(tab, shown, (s) => s.length === 63, 'colours: and twice again');
  check(new Set(every).size === 63, 'colours: each has a name of its own');
  check(await on(tab, inside), 'colours: all of them in the window of a phone');
  await shot(tab, 'colours-64');
  await on(tab, press, '#1570d1');
  check(await on(tab, () => window.pad.pad.chrome().style.pen.colour) === '#1570d1', 'colours: one of them is the pen\'s');
  await until(tab, () => document.querySelector('#values .key.swatch').title, (t) => t.endsWith('Deep blue'), 'colours: and its key says its name');
  // Opened again, the page shows as many as were chosen.
  await begin(tab, []);
  await until(tab, shown, (s) => s.length === 63, 'colours: the choice is kept');
  await on(tab, press, 'more');
  await until(tab, shown, (s) => s.length === 15, 'colours: and back to the first');
} finally {
  await close();
}
