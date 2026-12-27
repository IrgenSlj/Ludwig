// The names in the page's files. From 2026-12-25 to 12-27 the page did not start in one place: a constant had the name of an
// import.

import { readdir, readFile } from 'node:fs/promises';
import { check } from './common.mjs';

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
