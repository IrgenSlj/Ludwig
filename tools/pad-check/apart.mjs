// A copy of the page that stands beside another at one address (a trial, `tools/site.mjs --trial`) keeps nothing where the other
// keeps its own: what is drawn, set and saved in the one is never seen in the other.

import { readFileSync, readdirSync } from 'node:fs';
import { check } from './common.mjs';
import { on, ready, served, until } from './page.mjs';

const files = new URL('../../apps/pad/', import.meta.url);

// Every name the page keeps something under goes through `own`; the rest are the kinds of what is kept.
const KINDS = ["const KIND = 'ludwig.", "table: 'ludwig.projects'"];
for (const f of readdirSync(files).filter((f) => f.endsWith('.js'))) {
  for (const line of readFileSync(new URL(f, files), 'utf8').split('\n')) {
    if (/['"`]ludwig\.[a-z]/.test(line) && !/^\s*(\/\/|\*|\/\*)/.test(line) && !line.includes('ours(')) {
      check(KINDS.some((k) => line.includes(k)), `apart: ${f} keeps something under a name that a trial shares: ${line.trim()}`);
    }
  }
}

const page = readFileSync(new URL('index.html', files), 'utf8').replace('<html', '<html data-apart="trial"');
const { url, browser, close } = await served((name, q, a) => {
  if (name !== 'index.html' || !q.url.includes('trial')) return false;
  a.writeHead(200, { 'Content-Type': 'text/html' }).end(page);
  return true;
});
const sheet = (name) => window.pad.send({ do: 'new_sheet', kind: 'paper', name });
const names = () => window.pad.pad.chrome().sheets.map((s) => s.name).join();
const keeps = async () => [...Object.keys(localStorage), ...(await indexedDB.databases()).map((d) => d.name)].sort();

try {
  const plain = await browser.tab();
  await plain.open(url());
  await ready(plain);
  await on(plain, sheet, 'Mine');
  await until(plain, keeps, (k) => k.includes('ludwig.books') && k.some((name) => name.startsWith('ludwig.prefs/')), 'apart: the page keeps its drawing and how it is set');
  const before = await on(plain, keeps);

  const trial = await browser.tab();
  await trial.open(`${url()}&trial`);
  await ready(trial);
  check(!(await on(trial, names)).includes('Mine'), 'apart: a trial begins empty');
  await on(trial, sheet, 'Tried');
  await on(trial, () => window.pad.windows.shape('beside'));
  await until(trial, keeps, (k) => k.includes('trial.ludwig.books') && k.includes('trial.ludwig.window/1'), 'apart: it keeps its own');
  const shared = (await on(trial, keeps)).filter((k) => !k.startsWith('trial.'));
  check(shared.join() === before.join(), `apart: and nothing under the names of the other: ${shared}, before ${before}`);

  await trial.open(`${url()}&trial`);
  await ready(trial);
  await until(trial, names, (n) => n.includes('Tried'), 'apart: opened again it has what was drawn in it');
  await plain.open(url());
  await ready(plain);
  const mine = await until(plain, names, (n) => n.includes('Mine'), 'apart: and the other has its own');
  check(!mine?.includes('Tried'), `apart: alone: ${mine}`);
} finally {
  await close();
}
