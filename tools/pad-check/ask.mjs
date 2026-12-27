// A press held on an instrument's centre mark with a pen in hand (D21): two keys beside the finger, chosen by a slide or a tap.

import { writeFileSync } from 'node:fs';
import { check } from './common.mjs';
import { on, ready, served, until, wait } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const keys = () => [...document.querySelectorAll('#ask .mark-key')].map((k) => {
  const r = k.getBoundingClientRect();
  return { id: k.dataset.ask, on: k.classList.contains('on'), at: [r.x + r.width / 2, r.y + r.height / 2], in: r.left >= 0 && r.right <= innerWidth && r.top >= 0 };
});
const desk = () => window.pad.pad.chrome().prefs.desk[0];
const marks = () => JSON.parse(window.pad.pad.book()).sheets.flatMap((s) => s.items).filter((i) => !i.meta.deleted).length;
/** The protractor's centre mark on the screen: on its centre until it is moved. A rule's would lie among the keys on a phone. */
const mark = () => {
  const [a, b, c, d, e, f] = window.pad.pad.view();
  const { left, top } = document.getElementById('pad').getBoundingClientRect();
  const [x, y] = window.pad.pad.chrome().prefs.desk[0].at;
  return [left + a * x + c * y + e, top + b * x + d * y + f];
};

try {
  const tab = await browser.tab();
  await tab.handheld(390, 844);
  await tab.open(url());
  await ready(tab);
  await on(tab, () => window.pad.send({ do: 'mode', mode: 'sketch' }));
  await on(tab, send, { do: 'pick', tool: 'pen' });
  await on(tab, send, { do: 'pick', tool: 'protractor' });
  const before = await on(tab, marks);
  const at = await on(tab, mark);
  const hold = async () => {
    await tab.touch('touchStart', at);
    await wait(700);
    return until(tab, keys, (k) => k.length === 2 && k.every((x) => x.in), 'a held press brings two keys, on the screen');
  };

  let [draw, centre] = (await hold()) ?? [];
  if (process.env.ASK) writeFileSync(process.env.ASK, Buffer.from(await tab.shot(), 'base64'));
  await tab.touch('touchMove', centre.at);
  await until(tab, keys, (k) => k[1]?.on, 'the key under the finger is lit');
  await tab.touch('touchMove', [centre.at[0] - 60, centre.at[1] - 60]);
  await tab.touch('touchMove', [centre.at[0] - 20, centre.at[1] - 60]);
  await tab.touch('touchEnd');
  await until(tab, keys, (k) => k.length === 0, 'the keys go once the mark is moved');
  check(await on(tab, () => Boolean(window.pad.pad.chrome().prefs.desk[0].centre)), 'a slide over Move centre and on moves the mark');
  check((await on(tab, marks)) === before, 'nothing is drawn by it');

  await on(tab, () => {
    const { prefs } = window.pad.pad.chrome();
    window.pad.send({ do: 'prefs', prefs: { ...prefs, desk: prefs.desk.map(({ centre, ...d }) => d) } });
  });
  [draw, centre] = (await hold()) ?? [];
  await tab.touch('touchEnd');
  await tab.tap(...draw.at);
  await until(tab, keys, (k) => k.length === 1 && k[0].id === 'draw' && k[0].on, 'the key tapped stays lit alone');
  await wait(600);
  await tab.touch('touchStart', at);
  for (let i = 1; i <= 8; i++) await tab.touch('touchMove', [at[0] + 20 * i, at[1]]);
  await tab.touch('touchEnd');
  await until(tab, marks, (n) => n > before, 'then the pen draws from the mark');
  check((await on(tab, desk)).centre === undefined, 'and the mark stays');
} finally {
  await close();
}
