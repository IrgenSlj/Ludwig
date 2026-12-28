// The browser's database in a real browser: a book larger than the settings' store may hold, a reload, the copy an
// earlier build left, and two tabs on one book.

import { check } from './common.mjs';
import { book } from './pad.mjs';
import { on, ready, served, until, wait } from './page.mjs';

/** What one site may keep in `localStorage`, in characters (measured 2026-12-22). */
const FORMER_LIMIT = 5_242_308;

/** The check's strokes, each many times over under names of their own, until the book is too large for the old place. */
function large() {
  const b = JSON.parse(book);
  const sheet = b.sheets.reduce((a, s) => (s.items.length > a.items.length ? s : a));
  const once = sheet.items.length;
  for (let k = 1; JSON.stringify(b).length < 1.2 * FORMER_LIMIT; k++) {
    sheet.items.push(...sheet.items.slice(0, once).map((i) => ({ ...i, meta: { ...i.meta, id: `${i.meta.id}-${k}` } })));
  }
  return JSON.stringify(b);
}

const { url: address, browser, close } = await served();
const url = address('pad');

const versions = () =>
  new Promise((ok, no) => {
    const r = indexedDB.open('ludwig.books');
    r.onerror = () => no(r.error);
    r.onsuccess = () => {
      const all = r.result.transaction('versions').objectStore('versions').getAllKeys();
      all.onsuccess = () => (r.result.close(), ok(all.result));
    };
  });
const items = () => JSON.parse(window.pad.pad.book()).sheets.reduce((n, s) => n + s.items.length, 0);
/** Waits until the newest version kept is `n`; the page saves 400 ms after a change. */
const saved = async (tab, n) => {
  for (let i = 0; i < 100; i++) {
    const keys = await on(tab, versions);
    if (keys.at(-1)?.[1] === n) return keys;
    await wait(50);
  }
  return on(tab, versions);
};
const note = () => document.getElementById('toast').textContent;

export let storeReport;
try {
  const one = await browser.tab();
  await one.open(url);
  await ready(one);

  // An earlier build's copy opens, and stays until a book has read back from the database.
  await on(one, (b) => localStorage.setItem('ludwig.sketch/1:drafting', b), book);
  await one.open(url);
  await ready(one);
  const count = await on(one, items);
  check(count > 900, `store: the earlier copy opens (${count} items)`);

  const big = large();
  check(big.length > FORMER_LIMIT, `store: a book of ${big.length} characters`);
  check(await on(one, (b) => window.pad.send({ do: 'load', book: b }), big), 'store: the large book opens');
  const grown = await on(one, items);
  let keys = await saved(one, 1);
  check(JSON.stringify(keys) === '[["ludwig.sketch/1:drafting",1]]', `store: the large book is kept: ${JSON.stringify(keys)}`);
  check(await on(one, () => localStorage.getItem('ludwig.sketch/1:drafting') !== null), 'store: the earlier copy is still there');

  await one.open(url);
  await ready(one);
  const back = await on(one, items);
  check(back === grown && grown > count, `store: the large book reopens (${back} of ${grown} items)`);
  check(await on(one, () => localStorage.getItem('ludwig.sketch/1:drafting') === null), 'store: the earlier copy goes once it has');

  // Two tabs on one book: the first to save has it, the other says so and leaves it alone.
  const two = await browser.tab();
  await two.open(url);
  await ready(two);
  const add = (name) => window.pad.send({ do: 'new_sheet', kind: 'paper', name });
  await on(one, add, 'from one');
  keys = await saved(one, 2);
  check(keys.length === 1 && keys[0][1] === 2, `store: the version before goes (${JSON.stringify(keys)})`);
  await on(two, add, 'from two');
  await until(two, note, (text) => /copy changed.*autosave is paused/i.test(text), 'store: the second tab says its copy is not saved');
  keys = await on(two, versions);
  check(keys.length === 1 && keys[0][1] === 2, `store: the second tab writes nothing (${JSON.stringify(keys)})`);

  // A page that is left at once: a book too large for the settings' store makes the browser ask, another is kept.
  const asks = () => !window.dispatchEvent(new Event('beforeunload', { cancelable: true }));
  check(!(await on(one, asks)), 'store: a saved book is left without a question');
  await on(one, add, 'large, last');
  check(await on(one, asks), 'store: the browser asks before it drops a large change');
  await saved(one, 3);
  await on(one, (b) => window.pad.send({ do: 'load', book: b }), book);
  await on(one, add, 'last');
  await one.open(url);
  await ready(one);
  const names = await on(one, () => JSON.parse(window.pad.pad.book()).sheets.map((s) => s.head.name));
  check(names.includes('last') && !names.includes('from two'), `store: sheets ${names}`);
  storeReport = { bookChars: big.length, items: back };
} finally {
  await close();
}
