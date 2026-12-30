// The exact tools under fingers alone, on a phone and on a tablet (G5): no key, no pen, nothing that hovers.

import { writeFileSync } from 'node:fs';
import { check } from './common.mjs';
import { on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
const place = (x, y) => {
  const m = window.pad.pad.view();
  const r = document.getElementById('pad').getBoundingClientRect();
  return [r.left + m[0] * x + m[2] * y + m[4], r.top + m[1] * x + m[3] * y + m[5]];
};
const paths = () => JSON.parse(window.pad.pad.book()).sheets.flatMap((s) => s.items).filter((i) => !i.meta.deleted).length;
const hint = () => document.querySelector('#hint span').textContent;
const keys = () => [...document.querySelectorAll('#taps button')].map((b) => b.textContent).join();
/** A key of the hint in the middle, screen px. */
const key = (name) => {
  const r = [...document.querySelectorAll('#taps button')].find((b) => b.textContent === name).getBoundingClientRect();
  return [r.x + r.width / 2, r.y + r.height / 2];
};
const past = () => Math.round(document.getElementById('hint').getBoundingClientRect().right - innerWidth);

try {
  for (const [name, width, height] of [['phone', 390, 844], ['tablet', 820, 1180]]) {
    const tab = await browser.tab();
    await tab.handheld(width, height);
    await tab.open(url());
    await ready(tab);
    if (name === 'phone') await until(tab, () => document.querySelector('#hint span').textContent, (t) => t === 'Pick two points', `${name}: before the first touch no hint names a mouse`);
    await on(tab, send, { do: 'new_figure', name: 'Ground' });
    const before = await on(tab, paths); // the browser keeps the phone's book for the tablet
    await on(tab, call, 'rectangle', { corners: [[2000, 0], [4000, 3000]] });
    await on(tab, call, 'rectangle', { corners: [[3000, 1000], [6000, 4000]] });
    await on(tab, send, { do: 'home' });
    await on(tab, () => document.querySelector('#rail .key.mark').click());
    const file = () => {
      const { left, right, top, bottom, width } = document.getElementById('file').getBoundingClientRect();
      return width > 0 && left >= 0 && top >= 0 && right <= innerWidth && bottom <= innerHeight;
    };
    await until(tab, file, (inside) => inside, `${name}: the file panel is on the screen whole`);
    await on(tab, () => document.querySelector('#rail .key.mark').click());
    // A finger lands beside what it means. Between two taps it rests longer than a double tap takes.
    const tap = async (x, y, off = [0, 0]) => {
      const [a, b] = await on(tab, place, x, y);
      await tab.tap(a + off[0], b + off[1]);
      await new Promise((r) => setTimeout(r, 600));
    };

    // The tablet opens with the tool the phone had, and the tool in hand is put down when it is picked again.
    await on(tab, send, { do: 'pick', tool: 'select' });
    await on(tab, send, { do: 'pick', tool: 'circle' });
    await tap(6000, 4000, [-11, -9]);
    const [a, b] = [await on(tab, place, 3500, 500), await on(tab, place, 5500, 500)];
    await tab.touch('touchStart', a);
    await tab.touch('touchStart', a, b);
    for (const d of [4, 9, 15, 20]) await tab.touch('touchMove', [a[0] + d, a[1]], [b[0] - d, b[1]]);
    await tab.touch('touchEnd');
    await tap(6000, 1000, [-10, 10]);
    await until(tab, paths, (n) => n - before === 3, `${name}: a circle by two taps, with a zoom between them`);
    const round = await on(tab, () => JSON.stringify(JSON.parse(window.pad.pad.book()).sheets.flatMap((s) => s.items).at(-1).body));
    check(round.includes('4000') && round.includes('6000'), `${name}: the finger takes the corners it is beside: ${round.slice(0, 160)}`);
    check((await on(tab, past)) <= 0, `${name}: the words stay on the screen`);

    await on(tab, send, { do: 'pick', tool: 'combine' });
    await tap(2000, 1500, [12, 0]);
    await tap(5000, 1000, [0, -12]);
    await until(tab, keys, (k) => k === 'Done', `${name}: a key ends it, as there is no Enter`);
    if (process.env.SHOT) writeFileSync(`${process.env.SHOT}-${name}.png`, Buffer.from(await tab.shot(), 'base64'));
    await tab.tap(...await on(tab, key, 'Done'));
    await until(tab, paths, (n) => n - before === 2, `${name}: two shapes are one`);
    check(!/Enter|Esc|Tab|Alt/.test(await on(tab, hint)), `${name}: no word names a key that is not there`);

    // Shift is a key that stays down, and the same keys stand in the command line while it is open.
    await on(tab, send, { do: 'pick', tool: 'trim' });
    await tap(2000, 0, [-30, 40]); // beside everything: the hand is a finger
    await until(tab, keys, (k) => k === 'Extend', `${name}: Shift has a key`);
    await tab.tap(...await on(tab, key, 'Extend'));
    const down = (q) => [...document.querySelectorAll(`${q} button`)].find((b) => b.textContent === 'Extend')?.getAttribute('aria-pressed') ?? null;
    await until(tab, () => window.pad.pad.chrome().talk.taps[0].is, Boolean, `${name}: which holds it`);
    await until(tab, down, (d) => d === 'true', `${name}: and shows it`, '#taps');
    if (process.env.SHOT) writeFileSync(`${process.env.SHOT}-${name}-shift.png`, Buffer.from(await tab.shot(), 'base64'));
    await on(tab, send, { do: 'line', open: true });
    await until(tab, () => document.getElementById('line').classList.contains('on'), Boolean, `${name}: the command line opens`);
    await until(tab, down, (d) => d === 'true', `${name}: the key stands there too`, '#line .options');
    if (process.env.SHOT) writeFileSync(`${process.env.SHOT}-${name}-line.png`, Buffer.from(await tab.shot(), 'base64'));
    await on(tab, () => [...document.querySelectorAll('#line .options button')].find((b) => b.textContent === 'Extend').click());
    await until(tab, down, (d) => d === 'false', `${name}: and lets go there`, '#line .options');
    await on(tab, send, { do: 'line', open: false });
    await tab.close();
  }
} finally {
  await close();
}
