// The house that comes with the page (FH1): it opens from the file panel at an address of its own, outside over the
// terrace, and the person's own drawing stays as it was.

import { check } from './common.mjs';
import { on, ready, served, until, wait } from './page.mjs';

/** Ms from the address to a house whose parts are all checked, on a computer whose graphics card paints; about a third of that here. */
const SOON = 4000;
export let houseReport;

/** While it is set, the house's file is on its way: `held` ends when it may arrive. */
let held = null;
const { url, browser, close } = await served(async (name) => {
  if (name === 'steel-house.mies') await held;
  return false;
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
  const own = await fresh(url('ludwig'));
  await on(own, add, 'Mine');
  const opens = (name) => {
    let to = null;
    window.open = (at) => (to = String(at), null);
    window.pad.chrome.file.key().click(); // the window stands open, as when a person presses
    [...document.querySelectorAll('#file .pictured')].find((b) => b.querySelector('.of').textContent === name).click();
    return to;
  };
  const built = await on(own, opens, 'See it built');
  check(built === `${url('ludwig')}&book=steel-house&build=`, `house: the address where it is built: ${built}`);
  const address = await on(own, opens, 'Steel house');
  check(address === `${url('ludwig')}&book=steel-house`, `house: its address: ${address}`);
  await wait(600); // the drawing is saved

  const asked = Date.now();
  const tab = await fresh(address);
  await until(tab, facts, (f) => /^88 parts · all passed/.test(f), 'house: every part is there and checked');
  const took = Date.now() - asked;
  // Where the processor paints, as on the check's own machine, the time says nothing about a person's: it is only told.
  const painter = await on(tab, () => {
    const { gl } = window.pad.solids;
    return gl.getParameter(gl.getExtension('WEBGL_debug_renderer_info')?.UNMASKED_RENDERER_WEBGL ?? gl.RENDERER);
  });
  const card = !/swiftshader|llvmpipe|software/i.test(painter);
  houseReport = { opened_ms: took, card };
  check(!card || took < SOON, `house: it opened in ${took} ms`);
  check((await on(tab, mode)) === '3d', 'house: it opens in 3D');
  await until(tab, () => document.querySelector('.view-key').textContent, (k) => k === 'Home', 'house: from the view called Home');
  check((await on(tab, () => document.title)).startsWith('Steel house'), 'house: the tab says what it is');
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
  await until(slow, facts, (f) => /^88 parts · all passed/.test(f), 'house: 3D shows a house that arrives late');
  await until(slow, () => document.querySelector('.view-key').textContent, (k) => k === 'Home', 'house: a late one too is seen from Home');
  await slow.close();
  await on(tab, () => new Promise(requestAnimationFrame));

  // Looked at only, it is kept nowhere, so the next look is at the newest house; and the own drawing's window is its own.
  await wait(600);
  check((await on(tab, saved)) === 'ludwig.sketch/1:drafting', `house: looking at it saves nothing: ${await on(tab, saved)}`);
  await own.open(url('ludwig'));
  await ready(own);
  await until(own, mode, (m) => m === 'design', 'house: the own drawing opens in 2D as before');

  // What is drawn on it is kept with it, until it is asked for as it came.
  await on(tab, add, 'Drawn on it');
  await wait(600);
  await tab.open(address);
  await ready(tab);
  await until(tab, names, (n) => n.includes('Drawn on it'), 'house: what was drawn on it is kept');
  await on(tab, press, 'As it came');
  await until(tab, () => document.querySelector('#instead.on .title')?.textContent, (a) => a === 'Steel house', 'house: it asks, as what was drawn on it goes');
  await on(tab, () => [...document.querySelectorAll('#instead.on button')].find((b) => b.textContent === 'Open').click());
  await until(tab, names, (n) => n.length > 1 && !n.includes('Drawn on it'), 'house: as it came');
  check((await on(tab, parts)) >= 88, 'house: with its parts');

  await own.open(url('ludwig'));
  await ready(own);
  await until(own, names, (n) => n.includes('Mine'), 'house: the own drawing is as it was');
  check((await on(own, parts)) === 0, 'house: and has nothing of the house');
  check((await on(await fresh(url('pad')), () => (window.pad.chrome.file.toggle(), /house/i.test(document.getElementById('file').textContent)))) === false, 'house: the pad, which has no 3D, does not offer it');
} finally {
  await close();
}
