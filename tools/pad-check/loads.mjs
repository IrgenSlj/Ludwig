// The site names at the head of the page every script that the page loads by itself, so that they come at once (tools/site.mjs):
// the list it writes is what a first visit asks for, no more and no less. And in no script does a class name two parts alike.

import { readFileSync, readdirSync } from 'node:fs';
import { scripts } from '../scripts.mjs';
import { check } from './common.mjs';
import { ready, served } from './page.mjs';

/** What a class of `text` names twice. The second takes the first's place without a word: a method `near` hid the getter of that
 * name, so that every view was taken for one of 3D and a drawing could not be saved (2026-12-28). */
const twice = (text) => {
  const found = [];
  let seen = null;
  for (const line of text.split('\n')) {
    if (/^(export )?(default )?class /.test(line)) seen = new Set();
    else if (line.startsWith('}')) seen = null;
    const [, kind, name] = (seen && /^ {2}(?:static |async )*(?:(get|set) )?(#?\w+)\(.*\{/.exec(line)) || [];
    if (!name) continue;
    const part = kind === 'set' ? `set ${name}` : name; // a getter and its setter are one
    if (seen.has(part)) found.push(name);
    seen.add(part);
  }
  return found;
};
const PAGE = new URL('../../apps/pad/', import.meta.url);
for (const file of readdirSync(PAGE).filter((f) => f.endsWith('.js'))) {
  const found = twice(readFileSync(new URL(file, PAGE), 'utf8'));
  check(!found.length, `loads: ${file} names twice in one class: ${found.join()}`);
}

const { url, browser, asked, close } = await served();
try {
  const tab = await browser.tab();
  await tab.open(url());
  await ready(tab);
  const named = scripts((f) => readFileSync(new URL(`../../apps/pad/${f}`, import.meta.url), 'utf8'), 'app.js');
  const came = [...new Set(asked.filter((f) => f.endsWith('.js')))];
  const [late, idle] = [came.filter((f) => !named.includes(f)), named.filter((f) => !came.includes(f))];
  check(named.length > 50 && !late.length && !idle.length, `loads: the scripts named are those asked for: ${named.length}; not named ${late.join()}; named and not asked for ${idle.join()}`);
  check(asked.includes('drafting.wasm'), 'loads: and so is the module that is named with them');
} finally {
  await close();
}
