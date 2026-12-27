// The site names at the head of the page every script that the page loads by itself, so that they come at once (tools/site.mjs):
// the list it writes is what a first visit asks for, no more and no less.

import { readFileSync } from 'node:fs';
import { scripts } from '../scripts.mjs';
import { check } from './common.mjs';
import { ready, served } from './page.mjs';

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
