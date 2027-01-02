// The window of a view stays short (2.61): with many scenes its foot is one line, which goes to the one before and the next and
// opens all of them by name; and what sets the light and the camera stands there only once it is asked for.

import { writeFileSync } from 'node:fs';
import { check } from './common.mjs';
import { hands, on, ready, served, until } from './page.mjs';

const MANY = 37;
const { url, browser, close } = await served();
const call = (id, args) => window.pad.pad.commit(window.pad.pad.call({ id, args }));
const middle = (selector) => {
  const b = document.querySelector(selector)?.getBoundingClientRect();
  return b && [b.x + b.width / 2, b.y + b.height / 2];
};
const press = async (tab, selector) => tab.click(...(await until(tab, middle, Boolean, `view-menu: ${selector} is there`, selector)));
/** The window: how high it is, whether all of it is seen, how high its foot is, and its rows. */
const menu = () => {
  const [el, body, foot] = ['#views', '#views .body', '#views .foot'].map((q) => document.querySelector(q));
  const rows = [...body.children].map((r) => r.ariaLabel).filter(Boolean);
  return { high: el.offsetHeight, hides: body.scrollHeight - body.clientHeight, foot: foot.offsetHeight, rows: rows.join() };
};
const scene = () => document.querySelector('#views [aria-label=Scene] .all')?.textContent;
const ends = () => [...document.querySelectorAll('#views .step')].map((b) => b.disabled).join();
const shot = async (tab, name) => process.env.SHOTS && writeFileSync(`${process.env.SHOTS}/view-menu-${name}.png`, Buffer.from(await tab.shot(), 'base64'));

try {
  const tab = await browser.tab();
  await tab.still();
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  await on(tab, call, 'rectangle', { corners: [[0, 0], [4000, 3000]] });
  const outline = await on(tab, () => JSON.parse(window.pad.pad.book()).sheets.flatMap((s) => s.items).at(-1).meta.id);
  await on(tab, call, 'extrude', { outline, depth: 2700, name: 'Room' });
  for (let i = 1; i <= MANY; i++) {
    await on(tab, call, 'view', { kept: `Scene ${i}`, stand: { middle: [2000, 1500, 1000], turn: i * 9, tilt: 20, height: 9000 } });
  }
  await hands(tab, '3d');
  await until(tab, () => window.pad.solids.names.length, (n) => n === MANY, 'view-menu: all scenes are there');

  await press(tab, '.view-key');
  await until(tab, scene, (t) => t === `${MANY} scenes`, 'view-menu: none stands, so it says how many there are');
  const short = await on(tab, menu);
  await shot(tab, 'wide');
  check(short.hides <= 0 && short.foot <= 44, `view-menu: all of it is seen, and its foot is one line: ${JSON.stringify(short)}`);
  check(!/Lens|Format|Layers|Shadows/.test(short.rows), `view-menu: what is seldom set is folded: ${short.rows}`);

  // The one after, the one before, and the ends of the list.
  await press(tab, '#views .step.right');
  await until(tab, scene, (t) => t === 'Scene 1', 'view-menu: the next from none is the first');
  check((await on(tab, ends)) === 'true,false', `view-menu: none is before the first: ${await on(tab, ends)}`);
  await press(tab, '#views .step.right');
  await until(tab, scene, (t) => t === 'Scene 2', 'view-menu: then the second');
  await press(tab, '#views .step.left');
  await until(tab, scene, (t) => t === 'Scene 1', 'view-menu: and back');

  // Opened, the rows stand under their key, and stay open for the next time.
  await press(tab, '#views [aria-label=Camera] .fold');
  await until(tab, () => document.querySelector('#views [aria-label=Lens]') !== null, Boolean, 'view-menu: the lens is there when asked for');
  await shot(tab, 'open');
  await press(tab, '#views [aria-label=Camera] .fold');
  await until(tab, () => document.querySelector('#views [aria-label=Lens]') === null, Boolean, 'view-menu: and goes');

  // Its name opens all of them.
  await press(tab, '#views .all');
  await until(tab, () => [...document.querySelectorAll('.panel')].some((p) => p.checkVisibility() && p.id !== 'views' && p.textContent.includes('Scene 37')), Boolean, 'view-menu: all scenes, in their window');
  check(!(await on(tab, () => document.querySelector('#views').classList.contains('on'))), 'view-menu: which takes the place of this one');

  // On a phone.
  await tab.size(390, 844);
  await on(tab, () => document.querySelector('.view-key').click());
  await until(tab, scene, Boolean, 'view-menu: the foot on a phone');
  const phone = await on(tab, menu);
  await shot(tab, 'phone');
  check(phone.foot <= 56, `view-menu: one line at the foot on a phone too: ${JSON.stringify(phone)}`);

  // The villa that comes with Ludwig, with all its drawings.
  const own = await browser.tab();
  await own.still();
  await own.size(1200, 800);
  await own.open(`${url()}&book=villa-vergon`);
  await ready(own);
  await until(own, () => document.getElementById('solid-facts').textContent, (t) => t.includes('all passed'), 'view-menu: the villa stands');
  for (const [name, w, h] of [['villa', 1200, 800], ['villa-phone', 390, 844]]) {
    await own.size(w, h);
    if (!(await on(own, () => document.querySelector('#views').classList.contains('on')))) await on(own, () => document.querySelector('.view-key').click());
    await until(own, () => document.querySelectorAll('#views .foot button').length, Boolean, 'view-menu: the villa has its window');
    const seen = await on(own, menu);
    await shot(own, name);
    check(seen.hides <= 0, `view-menu: ${name}: all of it is seen without scrolling: ${JSON.stringify(seen)}`);
  }
} finally {
  await close();
}
