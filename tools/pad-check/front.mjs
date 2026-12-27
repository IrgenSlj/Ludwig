// The pad in front of Ludwig, opened by its launch key as a person does. From 2026-12-25 to 12-27 it never started there:
// a constant had the name of an import, and every other part opens the pad alone. So the names are looked at here too.

import { readdir, readFile } from 'node:fs/promises';
import { check } from './common.mjs';
import { on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.open(url('ludwig'));
  await ready(tab);
  await until(tab, () => !!document.getElementById('launch'), (there) => there, 'the launch key is there');
  await on(tab, () => document.getElementById('launch').click());
  const pad = () => {
    const w = document.getElementById('front')?.contentWindow;
    return w?.pad?.send ? 'started' : (w?.document.body?.innerText.match(/did not start.*/)?.[0] ?? '');
  };
  await until(tab, pad, (s) => s !== '', 'the pad in front of Ludwig says how it goes');
  check((await on(tab, pad)) === 'started', `the pad in front of Ludwig: ${await on(tab, pad)}`);
} finally {
  await close();
}

// A name that is imported and declared again in the same file: inside that block the import can't be reached, and a use of it
// above the declaration stops the page.
const files = new URL('../../apps/pad/', import.meta.url);
for (const file of (await readdir(files)).filter((f) => f.endsWith('.js'))) {
  const text = await readFile(new URL(file, files), 'utf8');
  const imported = [...text.matchAll(/^import\s*\{([^}]*)\}/gm)].flatMap((m) => m[1].split(',')).map((n) => n.trim().split(/\s+as\s+/).pop()).filter(Boolean);
  for (const name of imported) {
    const again = new RegExp(`\\b(?:const|let|var|function|class)\\s+${name.replaceAll('$', '\\$')}(?![\\w$])`).exec(text);
    if (again) check(false, `${file}:${text.slice(0, again.index).split('\n').length} declares ${name}, which it imports`);
  }
}
