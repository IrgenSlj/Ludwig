// Collage in a real browser (PLAN A2): paper out of the drawer into a closed shape and to a line drawn round, scissors
// across a pile of it, a tear, and a window; what is painted and one undo.

import { writeFileSync } from 'node:fs';
import { check } from './common.mjs';
import { on, ready, served, until, wait } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
/** Each paper: its corners, its windows and its torn runs. */
const papers = () => JSON.parse(window.pad.pad.book()).sheets.flatMap((s) => s.items ?? [])
  .filter((i) => i.body.paper && !i.meta?.deleted && !i.deleted).map((i) => `${i.body.holes?.length ?? 0}/${i.body.torn?.length ?? 0}`).join(' ');
const way = () => document.getElementById('tool-mode').getAttribute('aria-pressed');
const hint = () => document.querySelector('#hint span').textContent;
const drawer = () => [...document.querySelectorAll('.swatch[data-value]')].filter((e) => e.checkVisibility()).map((e) => e.getAttribute('aria-label'));
const spot = (label) => {
  const r = [...document.querySelectorAll('button')].find((e) => e.checkVisibility() && e.getAttribute('aria-label')?.startsWith(label))?.getBoundingClientRect();
  return r && [r.x + r.width / 2, r.y + r.height / 2];
};
const mode = () => {
  const r = [...document.querySelectorAll('#modes > button')].find((b) => b.textContent === 'Sketch' && b.checkVisibility())?.getBoundingClientRect();
  return r && [r.x + r.width / 2, r.y + r.height / 2];
};

try {
  const tab = await browser.tab();
  await tab.size(1200, 900);
  await tab.open(url());
  await ready(tab);
  await on(tab, () => {
    window.faults = [];
    addEventListener('error', (e) => window.faults.push(e.message));
  });
  const wake = () => on(tab, () => window.pad.send({ do: 'display', display: { ...window.pad.pad.chrome().display, rest: { idle_s: 0, group_s: 0, plain_s: 0 } } }));
  await wake();
  await tab.click(...await until(tab, mode, Boolean, 'Sketch is on the switch'));
  await until(tab, () => window.pad.pad.chrome().groups.some((g) => g.entries.some((e) => e.id === 'cut_paper')), Boolean, 'the papers are in Sketch');
  await on(tab, send, { do: 'pick', tool: 'circle' });
  await tab.click(420, 420);
  await tab.click(560, 420);
  await on(tab, send, { do: 'pick', tool: 'cut_paper' });
  await until(tab, hint, (t) => t.startsWith('Draw round a piece'), 'what to do');
  await until(tab, () => window.pad.pad.chrome().controls.join(), (c) => c === 'craft', 'the drawer is its one value');
  await wait(60);
  await tab.click(...await on(tab, spot, 'Paper:'));
  const names = await until(tab, drawer, (l) => l.length >= 12, 'the drawer opens');
  check(names?.includes('Kraft') && names.includes('Rose tissue'), `its papers by name: ${names}`);
  await tab.click(...await on(tab, spot, 'Blue'));
  await tab.click(420, 420);
  await until(tab, papers, (p) => p === '0/0', 'a disc of blue paper');
  await on(tab, send, { do: 'style', craft: 'kraft' });
  await tab.drag([520, 300], [860, 300], [900, 420], [860, 600], [540, 620], [520, 310]);
  await until(tab, papers, (p) => p === '0/0 0/0', 'a piece cut by hand');

  await on(tab, send, { do: 'pick', tool: 'scissors' });
  await tab.drag([700, 240], [690, 450], [700, 680]);
  await until(tab, papers, (p) => p === '0/0 0/0 0/0', 'the upper paper in two');
  await tab.drag([800, 240], [800, 400]);
  await until(tab, () => window.pad.pad.chrome().notice?.text ?? '', (t) => t.includes('right across'), 'a cut that stops inside says so');
  await on(tab, send, { do: 'cycle' });
  await until(tab, way, (v) => v === 'true', 'torn by hand');
  await tab.drag([640, 240], [600, 460], [610, 680]);
  await until(tab, papers, (p) => p.split(' ').filter((x) => x === '0/1').length === 2 && p.split(' ').length === 4, 'a tear has two sides');
  await on(tab, send, { do: 'cycle' });
  await tab.drag([340, 380], [420, 380], [420, 470], [340, 470], [340, 384]);
  await until(tab, papers, (p) => p.split(' ').includes('1/0') && p.split(' ').length === 5, 'a window in the disc');
  if (process.env.SHOT) {
    for (const x of [500, 520, 545, 560]) await tab.click(x, 700 - x / 4);
    await wait(60);
    writeFileSync(process.env.SHOT, Buffer.from(await tab.shot(), 'base64'));
  }
  await on(tab, send, { do: 'undo' });
  await until(tab, papers, (p) => p.split(' ').length === 4, 'one undo closes it');
  const stopped = await on(tab, () => window.faults);
  check(!stopped.length, `the pad stopped: ${stopped}`);
} finally {
  await close();
}
