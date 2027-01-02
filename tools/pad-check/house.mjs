// A project that comes with the page (FH1): it opens from the file panel at an address of its own, seen from its Home, and the
// person's own drawing stays as it was. The villa is opened once, as it is large; what one does then is tried on a smaller house.

import { check } from './common.mjs';
import { concrete, on, painted, ready, served, until, wait } from './page.mjs';

/** Ms from the address to a house whose parts are all checked, on a computer whose graphics card paints; about a third of that here. */
const SOON = 4000;
/** And to the villa, which has four times as many parts and works out its drawings as it opens. */
const VILLA_SOON = 20000;
export let houseReport;

/** While it is set, the house's file is on its way: `held` ends when it may arrive. */
let held = null;
const { url, browser, close } = await served(async (name, q, a) => {
  if (name === 'concrete-house.mies') await held;
  return concrete(name, q, a);
});
const names = () => JSON.parse(window.pad.pad.book()).sheets.map((s) => s.head.name);
const parts = () => JSON.parse(window.pad.pad.book()).parts?.length ?? 0;
const facts = () => document.getElementById('solid-facts').textContent;
const press = (says) => {
  window.pad.chrome.file.open || window.pad.chrome.file.toggle();
  [...document.querySelectorAll('#file .pictured')].find((b) => b.querySelector('.says').textContent === says).click();
};
/** The names of the books the browser keeps. */
const saved = () =>
  new Promise((ok, no) => {
    const r = indexedDB.open('ludwig.books');
    r.onerror = () => no(r.error);
    r.onsuccess = () => {
      const all = r.result.transaction('versions').objectStore('versions').getAllKeys();
      all.onsuccess = () => ok(all.result.map(([name]) => name).join());
    };
  });
/** Asked of the session, as a tab behind another draws nothing. */
const mode = () => window.pad.pad.chrome().prefs.mode;
const add = (name) => window.pad.send({ do: 'new_figure', name });
const fresh = async (address) => {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.open(address);
  await ready(tab);
  return tab;
};

try {
  const own = await fresh(url());
  await on(own, add, 'Mine');
  const opens = (name) => {
    let to = null;
    window.open = (at) => (to = String(at), null);
    window.pad.chrome.file.key().click(); // the window stands open, as when a person presses
    [...document.querySelectorAll('#file .pictured')].find((b) => b.querySelector('.of').textContent === name).click();
    return to;
  };
  const built = await on(own, opens, 'See it built');
  check(built === `${url()}&book=concrete-house&build=`, `house: the address where it is built: ${built}`);
  const address = await on(own, opens, 'Concrete house');
  check(address === `${url()}&book=concrete-house`, `house: its address: ${address}`);
  await wait(600); // the drawing is saved

  const asked = Date.now();
  const tab = await fresh(address);
  await until(tab, facts, (f) => /^13 parts · all passed/.test(f), 'house: every part is there and checked');
  const took = Date.now() - asked;
  const card = await painted(tab);
  houseReport = { opened_ms: took, card };
  check(!card || took < SOON, `house: it opened in ${took} ms`);
  check((await on(tab, mode)) === '3d', 'house: it opens in 3D');
  await until(tab, () => document.querySelector('.view-key').textContent, (k) => k === 'Home', 'house: from the view called Home');
  check((await on(tab, () => document.title)).startsWith('Concrete house'), 'house: the tab says what it is');
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(process.env.SHOT, Buffer.from(await tab.shot(), 'base64'));

  // A house that comes after 3D has read the empty drawing is seen too.
  let arrive;
  held = new Promise((ok) => (arrive = ok));
  const slow = await browser.tab();
  await slow.size(1200, 800);
  await slow.open(address);
  await until(slow, facts, (f) => /^No parts yet/.test(f), 'house: 3D stands before the house arrives');
  held = null;
  arrive();
  await until(slow, facts, (f) => /^13 parts · all passed/.test(f), 'house: 3D shows a house that arrives late');
  await until(slow, () => document.querySelector('.view-key').textContent, (k) => k === 'Home', 'house: a late one too is seen from Home');
  await slow.close();
  await on(tab, () => new Promise(requestAnimationFrame));

  // Looked at only, it is kept nowhere, so the next look is at the newest house; and the own drawing's window is its own.
  await wait(600);
  check((await on(tab, saved)) === 'ludwig.sketch/1:drafting', `house: looking at it saves nothing: ${await on(tab, saved)}`);
  await own.open(url());
  await ready(own);
  await until(own, mode, (m) => m === 'design', 'house: the own drawing opens in 2D as before');

  // What is drawn on it is kept with it, until it is asked for as it came.
  await on(tab, add, 'Drawn on it');
  await wait(600);
  await tab.open(address);
  await ready(tab);
  await until(tab, names, (n) => n.includes('Drawn on it'), 'house: what was drawn on it is kept');
  await on(tab, press, 'As it came');
  await until(tab, () => document.querySelector('#instead.on .title')?.textContent, (a) => a === 'Concrete house', 'house: it asks, as what was drawn on it goes');
  await on(tab, () => [...document.querySelectorAll('#instead.on button')].find((b) => b.textContent === 'Open').click());
  await until(tab, names, (n) => n.length > 1 && !n.includes('Drawn on it'), 'house: as it came');
  check((await on(tab, parts)) >= 13, 'house: with its parts');

  // The villa's file has no lines of its drawings: they are worked out as it opens (V549).
  const villa = await on(own, opens, 'Villa Vergon');
  check(villa === `${url()}&book=villa-vergon`, `house: the villa's address: ${villa}`);
  const since = Date.now();
  const other = await fresh(villa);
  await until(other, facts, (f) => /^349 parts · all passed/.test(f), 'house: every part of the villa is there and checked');
  houseReport.villa_ms = Date.now() - since;
  check(!card || houseReport.villa_ms < VILLA_SOON, `house: the villa opened in ${houseReport.villa_ms} ms`);
  await until(other, () => document.querySelector('.view-key').textContent, (k) => k === 'Home', 'house: the villa is seen from Home');
  const lines = () => JSON.parse(window.pad.pad.book()).sheets.filter((s) => s.head.shows).map((s) => s.items.length);
  await until(other, lines, (n) => n.length === 4 && n.every((of) => of > 900), 'house: the four drawings of the villa are drawn');
  check((await on(other, names)).filter((n) => /^Sketch \d$/.test(n)).length === 9, 'house: the nine sketches of the villa are there');
  await wait(1500); // longer than a save waits for the hand to rest
  check(!(await on(other, saved)).includes('villa-vergon'), `house: looking at the villa saves nothing, though its drawings are worked out: ${await on(other, saved)}`);
  // Its lists hold the drawings one looks at. Two presses on a solid open the outline it is made from, which is no drawing
  // and says so; the next drawing that is opened takes it out of the lists again (ON1).
  const told = () => {
    const s = window.pad.pad.chrome();
    const at = s.sheets.find((sh) => sh.id === s.sheet);
    return { mode: s.prefs.mode, sheets: s.sheets.length, outlines: Boolean(at?.outlines), chosen: s.status.selected, key: document.querySelector('.view-key').textContent, name: at?.name };
  };
  const first = await on(other, told);
  check(first.mode === '3d' && first.sheets === 15 && !first.outlines, `house: two pages, four drawings and nine sketches: ${JSON.stringify(first)}`);
  for (const clickCount of [1, 2]) {
    await other.mouse('mousePressed', 600, 420, { button: 'left', buttons: 1, clickCount });
    await other.mouse('mouseReleased', 600, 420, { button: 'left', clickCount });
  }
  const opened = await until(other, told, (t) => t.mode === '3d' && t.outlines && t.chosen === 1 && t.key.startsWith('Outlines'), 'house: two presses on a solid open its outline, and the keys stay (V411)');
  check(opened?.key === `Outlines · ${opened?.name}` && opened.sheets === 16, `house: which says what it is: ${JSON.stringify(opened)}`);
  if (process.env.OUTLINE) (await import('node:fs')).writeFileSync(process.env.OUTLINE, Buffer.from(await other.shot(), 'base64'));
  await on(other, () => {
    const s = window.pad.pad.chrome();
    window.pad.send({ do: 'select', sheet: s.sheets.find((sh) => sh.name === 'Floor plan').id });
  });
  await until(other, told, (t) => t.sheets === 15 && t.key === 'Floor plan', 'house: and it leaves the lists with the next drawing');
  await other.close();

  await own.open(url());
  await ready(own);
  await until(own, names, (n) => n.includes('Mine'), 'house: the own drawing is as it was');
  check((await on(own, parts)) === 0, 'house: and has nothing of the house');
} finally {
  await close();
}
