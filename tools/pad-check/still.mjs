// Nothing moves under the pointer (PLAN SC3): the switch of the modes stands still as the value keys come and go, on a window so
// short that they take a column of their own too; and a list that opened by itself stays open on a slanted way to it.

import { check } from './common.mjs';
import { on, ready, served, until } from './page.mjs';

const wait = (ms) => new Promise((ok) => setTimeout(ok, ms));
const { url, browser, close } = await served();

/** Where the switch is, and whether a value key lies under it. */
const stands = () => {
  const box = (el) => el.getBoundingClientRect();
  const bar = box(document.getElementById('modes'));
  const keys = [...document.querySelectorAll('#values .key')].map(box);
  const under = keys.some((k) => k.left < bar.right && k.right > bar.left && k.top < bar.bottom && k.bottom > bar.top);
  return { left: bar.left, under, columns: new Set(keys.map((k) => Math.round(k.left + k.width / 2))).size, inside: keys.every((k) => k.bottom <= innerHeight), values: keys.length, tools: document.querySelectorAll('#tools .key').length };
};
const pick = (tool) => window.pad.send({ do: 'pick', tool });
const list = () => {
  const el = document.getElementById('column');
  const r = el.getBoundingClientRect();
  return el.classList.contains('on') && [r.left, r.top, r.right, r.bottom];
};
const group = () => {
  const r = [...document.querySelectorAll('#tools .key')].find((k) => k.dataset.hue === 'draw').getBoundingClientRect();
  return [r.left + r.width / 2, r.top + r.height / 2];
};

try {
  const tab = await browser.tab();
  let wrapped = 0;
  for (const height of [900, 700, 620, 560]) {
    await tab.size(1200, height);
    await tab.open(url());
    await ready(tab);
    await on(tab, () => window.pad.send({ do: 'mode', mode: 'sketch' }));
    await on(tab, () => window.pad.send({ do: 'display', display: { ...window.pad.pad.chrome().display, rest: { idle_s: 0, group_s: 0, plain_s: 0 } } }));
    await on(tab, pick, 'select');
    // In its first frames the page has the mark's key alone, and no values either (one start in 25, 2026-12-24).
    const bare = await until(tab, stands, (at) => at.tools > 0 && at.values === 0, 'still: Select has no values');
    await on(tab, pick, 'pencil');
    const full = await until(tab, stands, (at) => at.values > 0, 'still: the pencil brings its values');
    check(bare.left === full.left, `still: at ${height} px the switch goes from ${bare.left} to ${full.left}`);
    check(!full.under && full.columns === 1 && full.inside, `still: at ${height} px the values lie clear, in one column: ${JSON.stringify(full)}`);
    const apart = await on(tab, () => document.querySelector('#values .key').getBoundingClientRect().left > document.querySelector('#tools .key').getBoundingClientRect().right);
    if (apart) wrapped++;
    if (process.env.SHOT) (await import('node:fs')).writeFileSync(`${process.env.SHOT}-${height}.png`, Buffer.from(await tab.shot(), 'base64'));
  }
  check(wrapped > 0, 'still: on the shortest window the values have a column of their own');

  // A list comes by itself after a second, and the way to its far corner takes longer than it waits for one that left.
  await tab.size(1200, 900);
  const [x, y] = await on(tab, group);
  const rest = async () => {
    await tab.mouse('mouseMoved', 600, 500);
    await until(tab, list, (l) => !l, 'still: no list is open');
    await tab.mouse('mouseMoved', x, y);
    return until(tab, list, Boolean, 'still: a list opens by itself');
  };
  const [left, top] = await rest();
  // The page sends itself the moves: it then takes them and its own timer in the order they are due, on a slow computer too
  // (2026-12-24: a move through the browser's driver took longer than the list waits).
  const stays = await on(tab, async (from, to) => {
    const steps = 12, key = document.elementFromPoint(...from).closest('.key'), edge = key.getBoundingClientRect().right;
    let out = false;
    for (let i = 1; i <= steps; i++) {
      const [clientX, clientY] = from.map((a, k) => a + ((to[k] - a) * i) / steps);
      if (!out && clientX > edge) out = key.dispatchEvent(new PointerEvent('pointerleave', { clientX, clientY, pointerType: 'mouse' }));
      window.dispatchEvent(new PointerEvent('pointermove', { clientX, clientY, pointerType: 'mouse' }));
      if (out) await new Promise((ok) => setTimeout(ok, 120));
    }
    return out && document.getElementById('column').classList.contains('on');
  }, [x, y], [left - 3, top + 4]);
  check(stays, 'still: the list is open when a slow, slanted move comes to it');
  await rest();
  await tab.mouse('mouseMoved', 600, 850);
  await tab.mouse('mouseMoved', 700, 880);
  await wait(700);
  check(!(await on(tab, list)), 'still: and closes behind a pointer that goes elsewhere');
} finally {
  await close();
}
