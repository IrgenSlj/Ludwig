// The page itself in the system's browser, for the checks that need more than its modules.

import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import { extname } from 'node:path';
import { launch } from '../browser.mjs';
import { check } from './common.mjs';

const TYPES = { '.html': 'text/html', '.css': 'text/css', '.js': 'text/javascript', '.wasm': 'application/wasm' };
const files = new URL('../../apps/pad/', import.meta.url);

/** Serves the page's own files and starts a browser: `url(program)`, `browser`, `asked` (every file so far), `close()`.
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
  const browser = launch();
  const close = async () => {
    await browser.close();
    server.close();
    for (const error of browser.thrown) check(false, `the page threw: ${error}`);
  };
  return { url: (program) => `http://127.0.0.1:${server.address().port}/?program=${program}`, browser, asked, close };
}

/** Runs `f` in the page, with the values it is given. */
export const on = (tab, f, ...args) => tab.run(`(${f})(...${JSON.stringify(args)})`);
/** The page has started: until then `window.pad` is the canvas of that name. */
export const ready = (tab) =>
  on(tab, async () => {
    while (!window.pad?.send) await new Promise((r) => setTimeout(r, 20));
  });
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
