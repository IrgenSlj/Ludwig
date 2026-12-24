// Ludwig's own file in a real browser (PLAN O11): what is saved is one file with the book, its pictures and the parts of a
// program that is not here; it opens with them all, after a reload too, and a damaged one leaves the drawing as it was.

import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { Files } from '../../apps/pad/wasm.js';
import { check } from './common.mjs';
import { on, ready, served, wait } from './page.mjs';

const files = new Files(readFileSync(new URL('../../apps/pad/files.wasm', import.meta.url)));
const PNG = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==', 'base64');
const hash = createHash('sha256').update(PNG).digest('hex');
const energy = { name: 'model/energy.bin', blob: new Blob([new Uint8Array([0, 255, 10])], { type: 'application/x-energy' }) };

const { url, browser, close } = await served();
/** Opens a file as a drop and a yes do; answers whether it is open. */
const open = (bytes) => window.pad.chrome.file.load(new Uint8Array(bytes).buffer);
/** What Save file gives: its name and its bytes. */
const save = () => new Promise((ok) => {
  const { click } = HTMLAnchorElement.prototype;
  HTMLAnchorElement.prototype.click = function () {
    HTMLAnchorElement.prototype.click = click;
    fetch(this.href).then((r) => r.arrayBuffer()).then((b) => ok([this.download, [...new Uint8Array(b)]]));
  };
  window.pad.chrome.file.download();
});
/** Whether the newest book the browser keeps names this picture. */
const kept = (hash) =>
  new Promise((ok, no) => {
    const r = indexedDB.open('ludwig.books');
    r.onerror = () => no(r.error);
    r.onsuccess = () => {
      const all = r.result.transaction('versions').objectStore('versions').getAll();
      all.onsuccess = () => (r.result.close(), ok(JSON.stringify(all.result.at(-1) ?? '').includes(hash)));
    };
  });
const names = () => window.pad.pad.chrome().pictures;
const book = () => window.pad.pad.book();
const parts = async ({ parts }) => Object.fromEntries(await Promise.all(parts.map(async ({ name, blob }) => [name, `${blob.type} ${Buffer.from(await blob.arrayBuffer()).toString('hex')}`])));

try {
  const tab = await browser.tab();
  await tab.open(url('ludwig'));
  await ready(tab);
  const plain = JSON.parse(readFileSync(new URL('../../crates/book/tests/golden/page-a4-book.json', import.meta.url), 'utf8'));
  const [name, bare] = await on(tab, save);
  const first = await files.open(new Uint8Array(bare));
  check(name === 'sketch.mies' && first.parts.length === 0 && first.book === (await on(tab, book)), 'a drawing alone is saved as one file');

  const like = plain.sheets[0].items[0];
  plain.sheets[0].items.push({ ...like, meta: { ...like.meta, id: 'photo' }, body: { kind: 'image', hash, w: 9, h: 9 } });
  const text = JSON.stringify(plain);
  const made = await files.save(text, [energy, { name: `media/${hash}`, blob: new Blob([PNG], { type: 'image/png' }) }]);
  const want = { [`media/${hash}`]: `image/png ${PNG.toString('hex')}`, [energy.name]: 'application/x-energy 00ff0a' }; // by name
  const opened = await on(tab, open, [...made]);
  check(opened && JSON.stringify(await on(tab, names)) === JSON.stringify([hash]), `a file with a picture opens: ${opened}`);
  const again = async (when) => {
    const file = await files.open(new Uint8Array((await on(tab, save))[1]));
    check(JSON.stringify(await parts(file)) === JSON.stringify(want), `${when} the picture and the unknown part are saved again: ${JSON.stringify(await parts(file))}`);
  };
  await again('at once');
  // The browser keeps the book a moment after a change.
  for (let i = 0; i < 200 && !(await on(tab, kept, hash)); i++) await wait(50);
  check(await on(tab, kept, hash), 'the browser keeps the book with its picture');
  await tab.open(url('ludwig'));
  await ready(tab);
  await again('after a reload');

  // Files of before, and one with a byte changed.
  const former = JSON.stringify({ format: 'ludwig.sketch-file/1', book: text, pictures: { [hash]: `data:image/png;base64,${PNG.toString('base64')}` } });
  check(await on(tab, open, [...Buffer.from(former)]), 'a file with pictures of before opens');
  const old = await files.open(new Uint8Array((await on(tab, save))[1]));
  check(old.parts.length === 1, `and the part of the file before it is gone: ${old.parts.map((p) => p.name)}`);
  const hurt = [...made];
  hurt[hurt.length >> 1] ^= 1;
  const before = await on(tab, book);
  check(!(await on(tab, open, hurt)) && (await on(tab, book)) === before, 'a damaged file is refused and the drawing stays');
} finally {
  await close();
}
