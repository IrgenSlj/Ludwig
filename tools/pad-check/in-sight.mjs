// A window has those drawings of the solids cut that are in sight (10.8): one is cut as it is opened, those beside it go with each change, and what is
// saved has them all. In Villa Vergon they take longer than its solids, so each comes in goes that a hand fits between (10.2). Where a finger draws no other is cut, for its memory.

import { check } from './common.mjs';
import { drawing, on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
/** The views of the solids by name, each with how many lines an engine drew on it. */
const cut = () => {
  const live = ({ meta }) => !meta.deleted;
  const { sheets } = JSON.parse(window.pad.pad.book());
  const views = sheets.filter((s) => live(s.head) && s.head.shows);
  return Object.fromEntries(views.map((s) => [s.head.name, s.items.filter((i) => live(i) && /^(cut|seen|hidden|fill)\//.test(i.meta.id)).length]));
};
const some = (lines) => Object.keys(lines).filter((name) => lines[name]);
/** The engine is here and nothing in sight is left behind. */
const rests = (tab) => on(tab, () => window.pad.solids.arriving);

try {
  const tab = await browser.tab();
  await tab.handheld(393, 852); // on a computer the others are cut too while no hand moves
  await tab.open(`${url()}&book=villa-vergon`);
  await ready(tab);
  await until(tab, () => document.getElementById('solid-facts').textContent, (s) => s.includes('all passed'), 'in-sight: the villa stands');
  await rests(tab);
  const names = Object.keys(await on(tab, cut));
  check(names.length > 3, `in-sight: the villa has drawings of its solids: ${names}`);
  const first = some(await on(tab, cut));
  check(!first.length, `in-sight: with 3D open none of them is cut: ${first}`);

  for (const [at, name] of ['South elevation', 'Floor plan'].entries()) {
    await on(tab, drawing, name);
    const goes = await on(tab, async () => {
      const { coming } = window.pad.solids.behind;
      await coming;
      return Boolean(coming);
    });
    check(goes, `in-sight: ${name} takes more than the press that opens it`);
    const now = some(await on(tab, cut));
    check(now.includes(name) && now.length === at + 1, `in-sight: ${name} is cut as it is opened, and no other: ${now}`);
  }
  const left = await on(tab, () => window.pad.pad.follow(false));
  check((left & (16 | 64)) === 0, `in-sight: nothing in sight is left behind: ${left}`);

  await on(tab, async () => void (await window.pad.chrome.file.whole()));
  const all = some(await on(tab, cut));
  check(all.join() === names.join(), `in-sight: what is saved has them all: ${all}, not ${names}`);
} finally {
  await close();
}
