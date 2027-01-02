// The public page as tools/site.mjs puts it together (10.9): how much comes before the villa stands, a second visit that asks for the page alone, one
// without a network, where a file is still written, and a new build that is seen at once and takes only what changed.

import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { gzipSync } from 'node:zlib';
import { check } from './common.mjs';
import { on, ready, served, until } from './page.mjs';

/** What may come before the villa stands on a phone, in KiB as sent. The plan's goal is 2500: the project itself, 571 of them, is the next part of the way
 * there (10.5). Hiding things by themselves (2.62) and the names from other programs (2.64) brought 42. */
const FIRST = 3160;
const SHOWN = !!process.env.SHOWN;
const root = fileURLToPath(new URL('../..', import.meta.url));
const site = `${root}target/site/`;
const build = (name) => execFileSync('node', [`${root}tools/site.mjs`, name], { cwd: root });
const TYPES = { html: 'text/html', css: 'text/css', js: 'text/javascript', wasm: 'application/wasm', svg: 'image/svg+xml' };

build('one');
let net = true;
const { url, browser, asked, close } = await served((name, q, a) => {
  if (!net) return q.socket.destroy(), true;
  try {
    a.writeHead(200, { 'Content-Type': TYPES[name.split('.').pop()] ?? 'application/octet-stream' }).end(readFileSync(site + name));
  } catch {
    a.writeHead(404).end();
  }
  return true;
});
/** What was asked for since the last time, without the browser's own look for a newer store. */
const since = () => asked.splice(0).filter((name) => name !== 'keep.js');
const stores = () => caches.keys();
/** The store of this build is full and in charge. */
const kept = (tab, name) => until(tab, async (store) => (await caches.keys()).includes(store) && !!navigator.serviceWorker.controller && (await navigator.serviceWorker.getRegistration())?.active?.state === 'activated'
  && !(await navigator.serviceWorker.getRegistration()).installing, (is) => is, `the browser keeps build ${name}`, `ludwig-${name}`);
const opened = async (tab, at = url()) => {
  await tab.open(at);
  await ready(tab);
};
const number = (tab) => on(tab, () => document.documentElement.dataset.build);

try {
  const tab = await browser.tab();
  await tab.raw('Emulation.setDeviceMetricsOverride', { width: 393, height: 852, deviceScaleFactor: 3, mobile: true });
  await tab.raw('Emulation.setTouchEmulationEnabled', { enabled: true });
  await opened(tab, `${url()}&book=villa-vergon`);
  const stands = () => until(tab, () => !!(window.pad.solids.on && window.pad.solids.loading), (is) => is, 'the villa opens in 3D');
  await stands();
  const before = await on(tab, async () => {
    await window.pad.solids.inSight();
    return performance.getEntriesByType('resource').map((e) => e.name.split('/').pop().split('?')[0]);
  });
  const sizes = ['index.html', ...new Set(before)].filter((name) => name !== 'keep.js').map((name) => [name, gzipSync(readFileSync(site + name), { level: 9 }).length / 1024]);
  const sum = sizes.reduce((all, [, size]) => all + size, 0);
  if (SHOWN) console.log(`before the villa stands: ${sum.toFixed(0)} KiB in ${sizes.length} files;`, sizes.sort((a, b) => b[1] - a[1]).slice(0, 9).map(([name, size]) => `${name} ${size.toFixed(0)}`).join(', '));
  check(sum <= FIRST, `the villa stands on a phone after ${sum.toFixed(0)} KiB, over ${FIRST}`);
  check(!before.includes('files.wasm'), 'what writes a file to hand on does not come before the villa stands');
  check(before.includes('solid.wasm') && before.includes('villa-vergon.mies'), `the villa is what was opened: ${before}`);
  await kept(tab, 'one');
  await until(tab, async () => (await Promise.all((await (await caches.open('ludwig-one')).keys()).map((r) => r.url))).some((url) => url.includes('villa-vergon.mies')), (is) => is, 'and the project that is open');

  since();
  await opened(tab, `${url()}&book=villa-vergon`);
  await stands();
  await on(tab, () => window.pad.solids.inSight());
  const second = since();
  check(second.join() === 'index.html', `a second visit asks the network for the page alone: ${second}`);

  net = false;
  await opened(tab);
  check((await number(tab)) === 'one', 'the page opens without a network');
  const written = await on(tab, () => new Promise((ok) => {
    HTMLAnchorElement.prototype.click = function () { ok(this.download); };
    window.pad.chrome.file.download();
  }));
  check(written.endsWith('.mies'), `and writes a file there: ${written}`);

  net = true;
  build('two');
  since();
  await opened(tab);
  check((await number(tab)) === 'two', 'a new build is seen at the next visit');
  await kept(tab, 'two');
  const third = since();
  check(third.includes('app.js') && !third.some((name) => name.endsWith('.wasm')), `and only what changed comes with it: ${third.filter((name) => !name.endsWith('.js'))}`);
  build('three');
  await opened(tab);
  await kept(tab, 'three');
  await until(tab, stores, (all) => all.join() === 'ludwig-two,ludwig-three', 'the build before the last is kept no longer');
} finally {
  await close();
}
