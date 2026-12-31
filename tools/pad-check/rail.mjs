// The lists beside the rail's keys (V398): the sign one points at is the sign one gets, as nothing moves when the pointer comes; and
// from any key a hand that goes straight to the right comes into its list.

import { check } from './common.mjs';
import { on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const middles = (selector) => [...document.querySelectorAll(selector)].map((k) => {
  const r = k.getBoundingClientRect();
  return [r.x + r.width / 2, r.y + r.height / 2, k.title || k.textContent];
});
const under = (x, y) => {
  const k = document.elementFromPoint(x, y)?.closest('#column .key');
  return k && (k.title || k.textContent);
};
const settled = () => {
  const el = document.getElementById('column');
  return el.classList.contains('on') && !el.getAnimations().length && { top: el.getBoundingClientRect().top, foot: el.getBoundingClientRect().bottom };
};
const FAR = [700, 60];

try {
  const tab = await browser.tab();
  await tab.size(1500, 740);
  await tab.open(url());
  await ready(tab);
  let lists = 0;
  for (const [mode, own] of [['design', 'Trim'], ['3d', 'Union']]) {
    await on(tab, send, { do: 'mode', mode });
    const rail = await until(tab, middles, (all) => all.some(([, , name]) => name.startsWith(own)), `rail: the keys of ${mode} stand`, '#rail .key');
    for (const [x, y, name] of rail) {
      if (!/hold for (draw|tools|more)/.test(name)) continue; // the longest, the first and the last of them
      await tab.mouse('mouseMoved', ...FAR);
      await until(tab, () => !document.getElementById('column').classList.contains('on'), Boolean, `rail: ${name}'s list is shut`);
      await tab.mouse('mouseMoved', x, y);
      await until(tab, settled, Boolean, `rail: ${name}'s list opens`);
      const signs = await on(tab, middles, '#column .key');
      const at = signs[0][0];
      for (let to = x; to < at; to += 9) await tab.mouse('mouseMoved', to, y);
      await tab.mouse('mouseMoved', at, y);
      check(await on(tab, () => document.querySelector('#column:hover') !== null), `rail, ${mode}: straight to the right from ${name} one is in its list`);
      lists += 1;
      // The first and the last tell of all of them.
      for (const [sx, sy, sign] of [signs[0], signs.at(-1)]) {
        await tab.mouse('mouseMoved', sx, sy);
        await new Promise((r) => setTimeout(r, 60));
        const now = await until(tab, settled, Boolean, `rail: ${name}'s list stays`);
        const got = await on(tab, under, sx, sy);
        check(got === sign, `rail, ${mode}: aimed at ${sign} of ${name}, got ${got}`);
        check(now.top >= 0 && now.foot <= 740, `rail, ${mode}: ${name}'s list is in the window: ${now.top} to ${now.foot}`);
      }
    }
  }
  // No key of any mode is without its sign, those on a page too.
  await on(tab, send, { do: 'new_sheet', kind: 'paper' });
  const bare = await on(tab, async () => {
    const { icon } = await import(new URL('icons.js', location));
    return window.pad.pad.chrome().groups.flatMap((g) => g.entries.map((e) => e.id)).filter((id) => !icon(id, 24));
  });
  check(bare.length === 0, `rail: without a sign: ${bare}`);
  check(lists === 6, `rail: ${lists} lists open on resting`);
} finally {
  await close();
}
