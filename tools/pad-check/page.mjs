// The page itself in the system's browser, for the checks that need more than its modules.

import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import { extname } from 'node:path';
import { pathToFileURL } from 'node:url';
import { launch } from '../browser.mjs';
import { check } from './common.mjs';

const TYPES = { '.html': 'text/html', '.css': 'text/css', '.js': 'text/javascript', '.wasm': 'application/wasm' };
/** The page as `tools/pad.sh` left it, or with PAGE=folder that of another build. */
export const files = process.env.PAGE ? pathToFileURL(`${process.env.PAGE}/`) : new URL('../../apps/pad/', import.meta.url);

/** Browsers that wait for the next part. Each part has a room of its own in one: starting a browser took longer than many a part. */
const waiting = [];

/** What the tests build (`crates/cli/tests/house`): a house of concrete, as its file and as the steps it is made in. */
const BUILT = new URL('../../fixtures/play/', import.meta.url);

/** A host for `served`: the page has the concrete house in its list, after the projects that come with it, and can build it. */
export async function concrete(name, q, a) {
  const own = name === 'shown.js';
  if (!own && !name.startsWith('concrete-house')) return false;
  const body = await readFile(new URL(name, own ? files : BUILT));
  const one = `{ id: 'concrete-house', name: 'Concrete house', says: 'For the checks', file: 'concrete-house.mies', steps: 'concrete-house-steps.json', look: 'villa-vergon.webp' },`;
  const text = own && String(body).replace(/(INCLUDED = \[[^]*?)(\];)/, `$1${one}$2`);
  if (own && !text.includes(one)) throw new Error('the list of projects in shown.js is not where it was');
  a.writeHead(200, { 'Content-Type': TYPES[extname(name)] ?? 'application/octet-stream' }).end(text || body);
  return true;
}

/** Serves the page's own files and opens a room in a browser: `url()`, `browser`, `asked` (every file so far), `close()`.
 * `host(name, q, a)` answers first, as a program that opened the page does, and says whether it did. An error that the page
 * threw and nobody caught fails the check, whatever the part looked at. */
export async function served(host = () => false) {
  const asked = [];
  const server = createServer(async (q, a) => {
    const name = new URL(q.url, 'http://x').pathname.slice(1) || 'index.html';
    asked.push(name);
    if (await host(name, q, a)) return;
    try {
      if (!/^[\w-]+\.\w+$/.test(name)) throw new Error('not a file of the page');
      const body = await readFile(new URL(name, files));
      a.writeHead(200, { 'Content-Type': TYPES[extname(name)] ?? 'application/octet-stream' }).end(body);
    } catch {
      a.writeHead(404).end();
    }
  });
  await new Promise((ok) => server.listen(0, '127.0.0.1', ok));
  const house = waiting.pop() ?? launch();
  house.rest(false);
  const browser = await house.room();
  const close = async () => {
    await browser.close();
    house.rest(true);
    waiting.push(house);
    server.close();
    for (const error of browser.thrown) check(false, `the page threw: ${error}`);
  };
  return { url: () => `http://127.0.0.1:${server.address().port}/?check=1`, browser, asked, close };
}

/** Runs `f` in the page, with the values it is given. */
export const on = (tab, f, ...args) => tab.run(`(${f})(...${JSON.stringify(args)})`);
/** The page has started: until then `window.pad` is the canvas of that name. One that never does says how far it came, before the
 * browser's own patience of a minute ends (it hung twice without a word, 2026-12-26). */
export const ready = (tab) =>
  on(tab, async () => {
    const start = performance.now();
    while (!window.pad?.send) {
      if (performance.now() - start > 50_000) {
        const files = performance.getEntriesByType('resource').map((e) => `${e.name.split('/').pop()} ${Math.round(e.responseEnd)}`);
        const bases = (await Promise.race([indexedDB.databases(), new Promise((r) => setTimeout(r, 2000))]))?.length;
        throw new Error(`the page did not start: ${document.readyState}, ${document.visibilityState}, databases ${bases}, files ${files}`);
      }
      await new Promise((r) => setTimeout(r, 20));
    }
    window.pad.chrome.file.close(); // it stands open where nothing is drawn yet
  });
/** Exports what is open as `format`, by the keys of the file window, and closes it; `beam` is typed first. */
export const exported = (format, beam) => {
  const { file } = window.pad.chrome;
  if (!file.open) file.toggle();
  if (!file.ways) file.out();
  const press = (is) => [...file.el.querySelectorAll('button')].find(is).click();
  press((b) => b.querySelector('b')?.textContent === format);
  if (beam) {
    const input = file.el.querySelector('.field input');
    input.focus();
    input.value = beam;
    input.blur();
  }
  press((b) => b.classList.contains('yes'));
  file.close();
};
/** The same, and what the browser was handed to save: the file's name, a space and its text. */
export const handed = async (tab, format, beam) => {
  await on(tab, () => {
    window.saved = new Promise((ok) => (HTMLAnchorElement.prototype.click = function () { ok([this.download, this.href]); }));
  });
  await on(tab, exported, format, beam);
  return on(tab, async () => {
    const [name, href] = await window.saved;
    return `${name} ${await (await fetch(href)).text()}`;
  });
};
/** Opens a drawing from the menu of a view, the first one unless another part's is open, as a person does: its kind, then its name. */
export const drawing = (name) => {
  const at = (is) => [...document.querySelectorAll('#views.on [aria-label=Drawing] button, #views.on .names button')].find(is);
  const press = (el) => (el.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, cancelable: true })), el.click(), window.dispatchEvent(new PointerEvent('pointerup')));
  if (!document.querySelector('#views.on')) document.querySelector('.view-key').click();
  const own = () => at((b) => b.title === name);
  for (const kind of [...document.querySelectorAll('#views [aria-label=Drawing] button')].map((b) => b.title)) {
    if (own()) break;
    if (/^(Plans|Sections|Elevations|Sheets)$/.test(kind)) press(at((b) => b.title === kind));
  }
  press(own());
};
/** What that menu lists: the kinds with how many there are, and the names of the one chosen; a star at what is in sight. */
export const listed = () =>
  [...document.querySelectorAll('#views.on [aria-label=Drawing] button, #views.on .names button')]
    .filter((b) => b.title && !/^(A call|The solids)/.test(b.title)).map((b) => b.textContent + (b.ariaPressed === 'true' ? '*' : '')).join(', ');
/** Opens the window of lists, as a person does, at its `sketches`, its `drawings` or its `layers`. */
export const list = (tab, id) => on(tab, (id) => {
  if (!document.querySelector('#layers.on')) document.getElementById('layers-key').click();
  document.querySelector(`#layers [data-list=${id}]`).click();
}, id);

/** Opens the window of the grid, from its row among the layers. */
export const grid = async (tab) => {
  await list(tab, 'layers');
  await until(tab, () => Boolean(document.querySelector('#layers [aria-label=Grid]')), (is) => is, 'the grid has its row among the layers');
  await on(tab, () => document.querySelector('#layers .layer[aria-label=Grid] .more, #layers .smart .name').click());
  await until(tab, () => Boolean(document.querySelector('#grid.on')), (is) => is, 'and its window opens there');
};

/** What was sent is drawn: the page reads its keys, and writes what it keeps, at its next frame. */
export const drawn = (tab) => on(tab, () => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(() => r(true)))));
/** Takes 3D in hand, or the drawing, with the keys that go with it: the view and the keys are two things (V411). The module of the solids has come
 * by then: beside other browsers on the check's own machine it once took longer than a wait for what 3D shows (2027-01-01). */
export const hands = (tab, mode) => on(tab, async (mode) => {
  window.pad.send({ do: 'in_view', space: mode === '3d' });
  const took = window.pad.send({ do: 'mode', mode });
  if (mode === '3d') await window.pad.solids.load();
  return took;
}, mode);
/** What `find` answers in the page once it is the same for six frames on end: a place to press, on a window that slides or a view that still moves. A wait of so
 * many ms was too short on a busy computer (2027-01-02). */
export const rested = async (tab, find, ...args) => {
  let [was, same] = [null, 0];
  for (let i = 0; i < 400 && same < 6; i++) {
    const now = await on(tab, find, ...args);
    const text = JSON.stringify(now);
    [was, same] = [text, now && text === was ? same + 1 : 0];
    await on(tab, () => new Promise((done) => requestAnimationFrame(() => done(true))));
  }
  check(same === 6, `it comes to rest: ${was}`);
  return JSON.parse(was);
};
/** A click on the key or field of the hint whose middle `find` answers: the pointer rests on it first, for one that passes goes through to
 * the drawing (V440), and goes after it while the hint still moves to its place. */
export const pressed = async (tab, find, ...args) => {
  const lit = (x, y) => {
    const el = document.elementFromPoint(x, y);
    return Boolean(el?.closest('#hint:not(.through)') && el.matches('button, input, select'));
  };
  for (let i = 0; i < 100; i++) {
    const at = await on(tab, find, ...args);
    if (at) await tab.mouse('mouseMoved', ...at);
    await wait(50);
    if (at && i > 8 && (await on(tab, lit, ...at))) return tab.click(...at);
  }
  check(false, 'the hint lights under a pointer that rests');
};
/** The versions of the books that the browser keeps, oldest first: the `name` of each, its number `n`, and whether it `has` a text. The store is the page's
 * to make: asked before it did, this leaves none behind, as an empty one would stay and answer nobody. */
export const kept = (text = '') =>
  new Promise((ok, no) => {
    const r = indexedDB.open('ludwig.books');
    r.onupgradeneeded = () => r.transaction.abort();
    r.onerror = () => (r.error.name === 'AbortError' ? ok([]) : no(r.error));
    r.onsuccess = () => {
      const table = r.result.transaction('versions').objectStore('versions');
      const [keys, books] = [table.getAllKeys(), text ? table.getAll() : null];
      const has = (book) => (typeof book === 'string' ? book : JSON.stringify(book)).includes(text);
      r.result.close(); // once these are read
      (books ?? keys).onsuccess = () => ok(keys.result.map(([name, n], i) => ({ name, n, has: !books || has(books.result[i]) })));
    };
  });
/** Every drawing of the solids is cut, as for who saves the book: one that is not in sight follows when it is opened, or once no hand moves (10.8). */
export const allCut = (tab) => on(tab, async () => void (await window.pad.chrome.file.whole()));

export const wait = (ms) => new Promise((r) => setTimeout(r, ms));
/** Asks until `f` answers what `is` takes, for the page answers at its next frame; then checks the last answer. */
export const until = async (tab, f, is, what, ...args) => {
  let got = await on(tab, f, ...args);
  for (let i = 0; i < 500 && !is(got); i++) {
    await wait(20);
    got = await on(tab, f, ...args);
  }
  check(is(got), `${what}: ${JSON.stringify(got)}`);
  return got;
};

/** The same for what the graphics make: a computer without a graphics card takes minutes for what a card has done at once. */
export const inTime = async (tab, f, is, what) => {
  const end = Date.now() + 240_000;
  let got = await on(tab, f);
  for (; !is(got) && Date.now() < end; got = await on(tab, f)) await wait(50);
  check(is(got), `${what}: ${JSON.stringify(got)}`);
  return got;
};

/** A point of the screen well inside a solid of the 3D view, 8 px from its edges; none where no solid is in sight yet. */
export const solid = () => {
  const { solids } = window.pad;
  if (!solids.x || !solids.eye) return null;
  const { left, top, width, height } = solids.eye.el.getBoundingClientRect();
  solids.x.solid_look(solids.eye.n);
  for (let y = 10; y < height; y += 10) {
    for (let x = 10; x < width; x += 10) {
      if ([[0, 0], [8, 0], [0, 8], [-8, 0], [0, -8]].every(([u, v]) => solids.x.solid_pick(x + u, y + v))) return [left + x, top + y];
    }
  }
  return null;
};
/** A point of the screen where a click takes this corner of a solid. */
export const corner = (to) => {
  const { x, eye, json } = window.pad.solids;
  const { left, top, width, height } = eye.el.getBoundingClientRect();
  x.solid_look(eye.n);
  for (let v = 4; v < height; v += 4) {
    for (let u = 4; u < width; u += 4) {
      const seen = json.call(window.pad.solids, x.solid_sight(u, v, 6));
      if (seen?.caught === 'corner' && seen.at.every((n, i) => Math.abs(n - to[i]) < 1)) return [left + u, top + v];
    }
  }
  return null;
};
/** A point of the screen where the post of this place is under the pointer. */
export const post = (place) => {
  const { solids } = window.pad;
  if (!solids.x || !solids.eye) return null;
  const { left, top, width, height } = solids.eye.el.getBoundingClientRect();
  solids.x.solid_look(solids.eye.n);
  for (let y = 10; y < height; y += 6) {
    for (let x = 10; x < width; x += 6) {
      const under = solids.json(solids.x.solid_pick(x, y));
      if (under?.name === 'Post' && under.place === place) return [left + x, top + y];
    }
  }
  return null;
};

/** The picture of 3D grows fine to its end, whatever it takes: without a graphics card the page would leave it (settle3d.js). */
export const patient = (tab) => on(tab, () => void (window.pad.solids.settle.patient = true));

/** Whether a graphics card paints the solids. Where the processor does, as on the check's own machine, a time says nothing about a person's: it is only told. */
export const painted = async (tab) => {
  const painter = await on(tab, () => {
    const { gl } = window.pad.solids;
    return gl.getParameter(gl.getExtension('WEBGL_debug_renderer_info')?.UNMASKED_RENDERER_WEBGL ?? gl.RENDERER);
  });
  return !/swiftshader|llvmpipe|software/i.test(painter);
};
