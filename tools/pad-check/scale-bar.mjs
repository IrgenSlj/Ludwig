// The scale bar (V285): a key at the foot beside the rail; its window says how the bar looks and how long it is, and the
// display settings keep that. Whatever its length, its words are true.

import { check } from './common.mjs';
import { on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
/** The bar as it stands: what it says, and how many sheet mm one px of it is, so that its words can be told true. */
const bar = () => {
  const el = document.querySelector('#bar');
  const r = el.getBoundingClientRect();
  const zoom = document.querySelector('#foot').lastElementChild.getBoundingClientRect();
  const { bar: told } = window.pad.pad.chrome();
  const mm = (label) => parseFloat(label) * (label.endsWith(' m') ? 1000 : 1);
  const wide = (el.querySelector('svg')?.getBoundingClientRect().width ?? 1) - 1;
  const says = el.querySelector('.read')?.textContent ?? '';
  return { tag: el.tagName, says, look: el.querySelector('rect') ? 'blocks' : 'line', wide: Math.round(wide), high: Math.round(r.height),
    level: Math.abs(r.top + r.bottom - zoom.top - zoom.bottom) <= 2, off: says ? Math.abs(mm(says) / wide / (mm(told.label) / told.px) - 1) : 0 };
};
const press = (text) => [...document.querySelectorAll('#scale-bar .f-rows button')].find((b) => b.textContent === text)?.click();
const open = () => document.querySelector('#scale-bar').classList.contains('open');

try {
  const tab = await browser.tab();
  await tab.still();
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  await until(tab, () => Boolean(document.querySelector('#bar svg')), Boolean, 'scale-bar: it comes with the sheet');
  const first = await on(tab, bar);
  check(first.tag === 'BUTTON' && first.look === 'blocks' && first.level && first.off < 0.02, `scale-bar: a key in line with the zoom key: ${JSON.stringify(first)}`);
  await tab.click(...(await on(tab, () => { const r = document.querySelector('#bar').getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })));
  await until(tab, open, Boolean, 'scale-bar: a press opens its window');
  await on(tab, press, 'Long');
  const long = await until(tab, bar, (b) => Math.abs(b.wide - 2 * first.wide) <= 2 && b.says !== first.says && b.off < 0.02, 'scale-bar: twice as long, and true');
  await on(tab, press, 'Short');
  const short = await until(tab, bar, (b) => Math.abs(b.wide - first.wide / 2) <= 2 && b.off < 0.02, 'scale-bar: half as long, and true');
  await on(tab, press, 'Line');
  await until(tab, bar, (b) => b.look === 'line', 'scale-bar: a line with strokes');
  await tab.open(url());
  await ready(tab);
  await until(tab, () => Boolean(document.querySelector('#bar svg')), Boolean, 'scale-bar: it comes again');
  const again = await on(tab, bar);
  check(again.look === 'line' && again.says === short.says, `scale-bar: kept: ${JSON.stringify(again)}`);
  await on(tab, () => document.querySelector('#bar').click());
  await on(tab, press, 'None');
  await until(tab, bar, (b) => b.says === '' && b.high === first.high, 'scale-bar: its key stays');
  // 3D has no scale of its own.
  await on(tab, () => window.pad.send({ do: 'mode', mode: '3d' }));
  await until(tab, () => getComputedStyle(document.querySelector('#bar')).visibility, (v) => v === 'hidden', 'scale-bar: gone in 3D');

  // What the browser kept apart before the settings had one record goes into it once (2.9).
  await on(tab, () => {
    const at = Object.keys(localStorage).find((k) => k.startsWith('ludwig.prefs/1'));
    const prefs = JSON.parse(localStorage.getItem(at));
    delete prefs.display.shown;
    localStorage.setItem(at, JSON.stringify(prefs));
    localStorage.setItem('ludwig.scalebar/1', '{"look":"line","long":2}');
    localStorage.setItem('ludwig.letters/1', 'off');
  });
  await tab.open(url());
  await ready(tab);
  await until(tab, bar, (b) => b.look === 'line' && b.says === long.says, 'scale-bar: as it was kept before');
  const shown = () => JSON.stringify(window.pad.pad.chrome().display.shown);
  const was = '{"bar":"line","bar_length":"long","letters":false,"plotted":true}';
  check((await on(tab, shown)) === was && (await on(tab, () => document.body.classList.contains('no-letters'))), `scale-bar: the letters too: ${await on(tab, shown)}`);
} finally {
  await close();
}
