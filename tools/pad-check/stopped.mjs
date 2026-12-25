// The module that holds the drawing stops (LC9): the page says so, takes nothing more, and opens the saved drawing again.

import { FileBook } from '../../apps/pad/filebook.js';
import { check } from './common.mjs';
import { on, ready, served, until, wait } from './page.mjs';

// Where a program on this computer keeps the file: the same words, and leaving the page is not asked about.
const reply = { ok: true, arrayBuffer: async () => new ArrayBuffer(0) };
const file = new FileBook({ call: async () => reply, pack: async () => '', unpack: async () => '', report: () => {} });
const before = file.halt();
await file.restore(() => true);
const [all, changed] = [file.halt(), (file.paused = false, file.change())];
check([before, all, changed, file.halt(), file.leave()].join() === 'none,all,true,most,true', 'a file says what it has of the drawing');

const { url, browser, close } = await served();
/** Has the module trap, as a fault in it would: it is asked for more memory than there is. */
const fault = () => {
  try {
    window.pad.pad.x.io_reserve(-1);
  } catch (e) {
    return e.cause instanceof WebAssembly.RuntimeError;
  }
  return false;
};
const sheet = (name) => window.pad.send({ do: 'new_sheet', kind: 'paper', name });
const names = () => window.pad.pad.chrome().sheets.map((s) => s.name);
const says = () => document.querySelector('#stopped p')?.textContent ?? null;
const keys = () => [...document.querySelectorAll('#stopped button')].map((b) => b.textContent);
/** The book of the newest version that the browser keeps for the program. */
const kept = (program) =>
  new Promise((ok) => {
    const r = indexedDB.open('ludwig.books');
    r.onsuccess = () => {
      const name = `ludwig.sketch/1${program === 'ludwig' ? ':drafting' : ''}`;
      const all = r.result.transaction('versions').objectStore('versions').getAll(IDBKeyRange.bound([name, 0], [name, Infinity]));
      all.onsuccess = () => (r.result.close(), ok(all.result.at(-1) ?? ''));
    };
  });

try {
  for (const [program, name] of [['ludwig', 'Ludwig'], ['pad', 'Ludwig Pad']]) {
    const tab = await browser.tab();
    await tab.size(1200, 800);
    await tab.open(url(program));
    await ready(tab);
    const opens = async () => {
      await on(tab, () => {
        window.isBefore = true;
        [...document.querySelectorAll('#stopped button')][0].click();
      });
      for (let i = 0; i < 200 && (await on(tab, () => window.isBefore ?? false).catch(() => true)); i++) await wait(50);
      await ready(tab);
    };

    // All is saved: the words say so, and what a person does now reaches nothing.
    await on(tab, sheet, 'Kept');
    await until(tab, kept, (b) => b.includes('"Kept"'), `${program}: the drawing is saved`, program);
    await wait(100);
    const whole = await on(tab, () => window.pad.pad.book());
    check(await on(tab, fault), `${program}: the module stopped`);
    check((await on(tab, says)) === `${name} stopped. Your drawing is saved.`, `${program}: it is said: ${await on(tab, says)}`);
    check((await on(tab, keys)).join() === 'Open it again,Save a copy', `${program}: and what can be done: ${await on(tab, keys)}`);
    await tab.click(500, 500);
    await tab.drag([300, 300], [600, 500]);
    for (const k of ['l', 'z', 'Escape', 'Escape']) await tab.key(k);
    await tab.size(390, 800);
    await wait(300);
    const box = await on(tab, () => document.getElementById('stopped').getBoundingClientRect().toJSON());
    check(box.left >= 8 && box.right <= 382 && box.height > 40 && box.height < 200, `${program}: on a phone it stands inside: ${JSON.stringify(box)}`);
    await tab.size(1200, 800);
    if (process.env.SHOT) (await import('node:fs')).writeFileSync(`${process.env.SHOT}-${program}.png`, Buffer.from(await tab.shot(), 'base64'));
    check(await on(tab, () => document.getElementById('stopped').open), `${program}: no key closes it`);
    await opens();
    check((await on(tab, () => window.pad.pad.book())) === whole, `${program}: opened again, the drawing is whole`);
    check((await on(tab, says)) === null, `${program}: and the window is gone`);

    // It stops before the last step is saved: the words say that too, and the drawing before it is there.
    await on(tab, sheet, 'Before');
    await until(tab, kept, (b) => b.includes('"Before"'), `${program}: the next step is saved`, program);
    await wait(100);
    const lost = `(${sheet})('Last') && (${fault})() && (${says})()`;
    const said = await tab.run(lost);
    check(said === `${name} stopped. Your drawing is saved, but not what you drew last.`, `${program}: a step is lost: ${said}`);
    await opens();
    const there = await on(tab, names);
    check(there.includes('Before') && !there.includes('Last'), `${program}: the drawing before it: ${there}`);
    await tab.close();
  }
} finally {
  await close();
}
