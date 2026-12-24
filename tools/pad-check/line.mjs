// The command line in the page (V150): its key and window, real keys typed into it and beside it, and what it leaves alone.

import { writeFileSync } from 'node:fs';
import { check } from './common.mjs';
import { on, ready, served, until, wait } from './page.mjs';

const CTRL = 2;
const { url, browser, close } = await served();
try {
  const tab = await browser.tab();
  const shot = async (name) => process.env.SHOT && writeFileSync(`${process.env.SHOT}-${name}.png`, Buffer.from(await tab.shot(), 'base64'));
  const type = async (text) => {
    for (const c of text) await tab.key(c);
  };
  const box = (q) => on(tab, (q) => {
    const r = document.querySelector(q).getBoundingClientRect();
    return { left: r.left, top: r.top, right: r.right, bottom: r.bottom, wide: r.width };
  }, q);
  const tool = () => window.pad.pad.chrome().tool;
  const last = () => document.querySelector('#line .log p:last-child')?.textContent ?? '';
  const field = () => document.querySelector('#line input').value;
  const open = () => document.getElementById('line').classList.contains('on');

  await tab.size(1200, 800);
  await tab.open(url('ludwig'));
  await ready(tab);
  await until(tab, () => !document.getElementById('line-key').hidden, (s) => s, 'line: 2D has its key');
  const k = await box('#line-key');
  check(k.right === 1188 && k.bottom === 788, `line: the key is at the bottom right: ${JSON.stringify(k)}`);
  check(!(await on(tab, open)), 'line: it is closed at first');

  await tab.click((k.left + k.right) / 2, (k.top + k.bottom) / 2);
  await until(tab, open, (s) => s, 'line: its key opens it');
  check(await on(tab, () => document.activeElement === document.querySelector('#line input')), 'line: and one can type at once');

  // By its short name and the space bar; then the hand draws, and Enter on the sheet ends it and starts it again.
  await type('l ');
  await until(tab, tool, (s) => s === 'line', 'line: a short name and a space start the command');
  check((await on(tab, field)) === '', 'line: the field is empty again');
  await tab.click(500, 300);
  await wait(500); // each a tap of its own
  await tab.click(800, 300);
  await wait(500);
  check(await on(tab, open), 'line: a press on the sheet leaves it open');
  await shot('drawing');
  await tab.key('Enter');
  await until(tab, tool, (s) => s === 'select', 'line: Enter ends the command');
  check(await on(tab, () => window.pad.pad.chrome().can_undo), 'line: what the hand drew is kept');
  await tab.key('Enter');
  await until(tab, tool, (s) => s === 'line', 'line: and starts it again');
  await tab.key('Enter');
  await until(tab, tool, (s) => s === 'select', 'line: and ends it');

  // Letters typed on the sheet go to the line; Esc clears a word before it means anything else.
  await tab.click(600, 600);
  await wait(500);
  await type('ci');
  await until(tab, field, (s) => s === 'ci', 'line: letters typed on the sheet go to it');
  await tab.key('Escape');
  await until(tab, field, (s) => s === '', 'line: Esc clears the word');
  await type('circel');
  await tab.key('Enter');
  await until(tab, last, (s) => s.startsWith('No command “circel”') && s.includes('Circle'), 'line: a wrong word says what is near');
  check((await on(tab, tool)) === 'select', 'line: and starts nothing');
  await shot('wrong');
  await tab.key('z', CTRL);
  await until(tab, () => window.pad.pad.chrome().can_undo, (s) => !s, 'line: undo works from the empty field');

  // Backspace, held to clear a word, stops there: what is selected stays.
  await type('l ');
  await until(tab, tool, (s) => s === 'line', 'line: the command starts');
  for (const x of [500, 800]) {
    await tab.click(x, 300);
    await wait(500);
  }
  await tab.key('Enter');
  await until(tab, tool, (s) => s === 'select', 'line: the command ends');
  await tab.click(650, 300);
  await until(tab, () => window.pad.pad.chrome().status.selected, (n) => n === 1, 'line: one is selected');
  await type('xy');
  for (let i = 0; i < 4; i++) await tab.key('Backspace');
  check((await on(tab, () => window.pad.pad.chrome().status.selected)) === 1, 'line: Backspace in the field deletes no item');
  await tab.key('Delete');
  await until(tab, () => window.pad.pad.chrome().status.selected, (n) => n === 0, 'line: Delete with nothing typed does');

  // In 3D the zoom is the view's own, which the page runs.
  await on(tab, () => window.pad.send({ do: 'mode', mode: '3d' }));
  await until(tab, () => window.pad.solids.stands()?.height ?? 0, (n) => n > 0, 'line: 3D is open');
  const before = await on(tab, () => window.pad.solids.stands().height);
  await type('zoomin ');
  await until(tab, () => window.pad.solids.stands().height, (n) => n < before, 'line: 3D comes closer');
  await shot('solid');

  // It is there at the next visit; closed, one key acts at once again.
  await tab.open(url('ludwig'));
  await ready(tab);
  await until(tab, open, (s) => s, 'line: it is as it was left');
  const short = () => window.pad.pad.chrome().keys.filter((b) => b.chord.length === 1).length;
  await on(tab, () => window.pad.send({ do: 'mode', mode: 'design' }));
  check((await on(tab, short)) === 0, 'line: while it is open no single letter is a key');
  await tab.click((k.left + k.right) / 2, (k.top + k.bottom) / 2);
  await until(tab, open, (s) => !s, 'line: its key closes it');
  check((await on(tab, short)) > 0, 'line: and the keys are back');

  // A phone: over its key, beside the rail, inside the window. The pad's Sketch has it once it is asked for.
  await tab.size(390, 844);
  await tab.open(url('pad'));
  await ready(tab);
  check(await on(tab, () => document.getElementById('line-key').hidden), 'line: Sketch has none');
  await on(tab, () => window.pad.send({ do: 'line', everywhere: true, open: true }));
  await until(tab, open, (s) => s, 'line: Sketch has it when asked');
  await wait(1500);
  const [w, key, rail] = [await box('#line'), await box('#line-key'), await box('#foot')];
  check(w.bottom <= key.top && w.left >= rail.right && w.right <= 390 && w.wide > 280, `line: it fits a phone: ${JSON.stringify([w, key, rail])}`);
  await shot('phone');
} finally {
  await close();
}
