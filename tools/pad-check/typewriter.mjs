// The typewriter in a real browser (PLAN A4): keys strike letters on the paper as they go down, the field's cursor stands in
// the cell that is struck next, a letter with no type shows in the field, and a click beside it finishes.

import { writeFileSync } from 'node:fs';
import { check } from './common.mjs';
import { on, ready, served, until, wait } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const notes = () => JSON.parse(window.pad.pad.book()).sheets.flatMap((s) => s.items ?? []).filter((i) => !i.meta.deleted && i.body.kind === 'note').map((i) => `${i.body.typed ? 'typed' : 'hand'}:${i.body.text}`).join('|');
const spot = (label) => {
  const r = [...document.querySelectorAll('button')].find((e) => e.checkVisibility() && e.textContent === label)?.getBoundingClientRect();
  return r && [r.x + r.width / 2, r.y + r.height / 2];
};
const field = () => {
  const e = document.getElementById('note'), s = getComputedStyle(e), g = document.createElement('canvas').getContext('2d');
  g.font = `${s.fontSize} ${s.fontFamily}`;
  return { on: document.activeElement === e, clear: s.color === 'rgba(0, 0, 0, 0)', cell: g.measureText('0').width + (parseFloat(s.letterSpacing) || 0), px: parseFloat(s.fontSize) };
};

try {
  const tab = await browser.tab();
  await tab.size(1200, 900);
  await tab.open(url('pad'));
  await ready(tab);
  await on(tab, () => {
    window.faults = [];
    addEventListener('error', (e) => window.faults.push(e.message));
    window.pad.send({ do: 'display', display: { ...window.pad.pad.chrome().display, rest: { idle_s: 0, group_s: 0, plain_s: 0 } } });
  });
  await wait(60);
  await tab.click(...await on(tab, spot, 'Art'));
  await until(tab, () => window.pad.pad.chrome().groups.some((g) => g.id === 'type'), Boolean, 'the typewriter is in Art');
  await on(tab, send, { do: 'pick', tool: 'typewriter' });
  await until(tab, () => document.querySelector('#hint span').textContent, (t) => t.startsWith('Click where the line starts'), 'what to do');
  await tab.click(200, 300);
  const open = await until(tab, field, (f) => f.on, 'the field is open');
  check(!await on(tab, () => document.getElementById('hint').checkVisibility()), 'the hint is off the words');
  check(open?.clear, 'the letters are the pad\'s, not the field\'s');
  // Ten to the inch on paper, as wide on the screen as the sheet's own millimetres.
  const inch = await on(tab, () => 25.4 * window.pad.pad.chrome().px_per_unit);
  check(Math.abs(open.cell - inch / 10) < 0.05, `the cursor steps a cell: ${open.cell} of ${inch / 10} px`);
  await tab.type('Dear all,');
  await until(tab, () => window.pad.pad.chrome().status.editing?.text, (t) => t === 'Dear all,', 'typed');
  if (process.env.SHOT) {
    await on(tab, send, { do: 'text', text: 'Dear all,\n\nThe oak is in: 12 boards, 345 mm wide.\nWe mill it on Monday & oil it twice.\n\nΤο ξύλο ήρθε. Yours, the workshop', width: 1 });
    await wait(300);
    writeFileSync(process.env.SHOT, Buffer.from(await tab.shot(), 'base64'));
    await on(tab, send, { do: 'text', text: 'Dear all,', width: 1 });
  }
  await tab.type('漢');
  await until(tab, field, (f) => !f.clear, 'a letter with no type shows in the field');
  await on(tab, () => {
    const e = document.getElementById('note');
    e.value = 'Dear all,';
    e.dispatchEvent(new Event('input'));
  });
  await until(tab, field, (f) => f.clear, 'and with it gone the pad strikes them again');
  await tab.click(800, 700);
  await until(tab, notes, (n) => n === 'typed:Dear all,', 'a click beside it finishes');
  const stopped = await on(tab, () => window.faults);
  check(!stopped.length, `the pad stopped: ${stopped}`);
} finally {
  await close();
}
