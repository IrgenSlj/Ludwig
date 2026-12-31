// The window of lists, in a real browser (M1, ON3): a new Ludwig opens on the plan, its drawings and its pages are listed
// apart, and its sketches have a list of their own, which Sketch shows first, as 3D does the layers.

import { check } from './common.mjs';
import { list, on, ready, served, until, wait } from './page.mjs';

const { url, browser, close } = await served();
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const send = (cmd) => window.pad.send(cmd);
const press = (text, within = '#layers') => [...document.querySelectorAll(`${within} button`)].find((b) => b.textContent === text).click();
const edit = (name) => [...document.querySelectorAll('#layers .sheet')].find((r) => r.querySelector('.name').textContent === name).querySelector('.edit').click();
/** Makes a drawing of the kind that says this. */
const make = async (tab, kind) => {
  await list(tab, 'drawings');
  await on(tab, press, 'New drawing');
  await on(tab, press, kind, '#new-drawing');
};
/** The lists that show in the window with their headings, top row first. */
const lists = () => [...document.querySelectorAll('#layers.on .list')].filter((l) => l.offsetParent).map((l) => [l.ariaLabel, [...l.querySelectorAll('.name')].map((n) => n.textContent)]);
const sign = () => document.querySelector('#layers.on .signs [aria-pressed=true]')?.dataset.list ?? null;
/** Asks until the lists are `want`, for the page answers at its next frame; then checks the last answer. */
const expect = async (tab, want, what) => {
  let got = await on(tab, lists);
  for (let i = 0; i < 100 && !same(got, want); i++) {
    await wait(20);
    got = await on(tab, lists);
  }
  check(same(got, want), `${what}: ${JSON.stringify(got)}`);
};

try {
  const tab = await browser.tab();
  await tab.size(1200, 900);
  await tab.open(url());
  await ready(tab);
  let got;
  await on(tab, () => document.getElementById('layers-key').click());
  await expect(tab, [['Drawings', ['Plan']]], 'a new Ludwig opens on its plan, and 2D lists the drawings');
  check((await on(tab, sign)) === 'drawings', 'their sign is outlined');
  const mark = () => {
    const { x, y, width } = document.getElementById('origin').getBoundingClientRect();
    const m = window.pad.pad.view();
    return [width, Math.round(x + width / 2 - m[4]), Math.round(y + width / 2 - m[5])];
  };
  got = await on(tab, mark);
  check(same(got, [32, 0, 0]), `a small cross marks 0,0,0: ${JSON.stringify(got)}`);
  await on(tab, send, { do: 'pan_view', dx: 120, dy: -40 });
  await wait(60);
  got = await on(tab, mark);
  check(same(got, [32, 0, 0]), `and goes with the view: ${JSON.stringify(got)}`);
  // Mixed in the stack: Plan, a page, a drawing, a page.
  await make(tab, 'Paper');
  await expect(tab, [['Drawings', ['Plan']], ['On paper', ['Paper 1']]], 'a page goes to the pages');
  check((await on(tab, mark))[0] === 0, 'a page has no such mark');
  await make(tab, 'Empty drawing');
  await expect(tab, [['Drawings', ['Drawing 2', 'Plan']], ['On paper', ['Paper 1']]], 'a drawing to the drawings');
  await make(tab, 'Paper');
  await expect(tab, [['Drawings', ['Drawing 2', 'Plan']], ['On paper', ['Paper 2', 'Paper 1']]], 'the last made on top');
  const step = async (name, way) => {
    await on(tab, edit, name);
    await on(tab, press, way, '#sheet-settings');
  };
  await step('Plan', 'Up');
  await expect(tab, [['Drawings', ['Plan', 'Drawing 2']], ['On paper', ['Paper 2', 'Paper 1']]], 'a step up passes the next of its kind');
  await step('Paper 2', 'Down');
  await expect(tab, [['Drawings', ['Plan', 'Drawing 2']], ['On paper', ['Paper 1', 'Paper 2']]], 'and so does a step down');

  // A name of two words is read whole, and eight drawings are in sight at once.
  const more = ['North elevation', 'South elevation', 'West elevation', 'East elevation'];
  for (const name of more) await on(tab, send, { do: 'new_figure', name });
  await until(tab, () => document.querySelectorAll('#layers .sheet').length, (n) => n === 8, 'eight in the list');
  const cut = () => {
    const box = document.querySelector('#layers .f-rows').getBoundingClientRect();
    const names = [...document.querySelectorAll('#layers .sheet .name span')];
    const out = names.filter((n) => n.scrollWidth > n.clientWidth || n.getBoundingClientRect().bottom > box.bottom || n.closest('.list').scrollHeight > n.closest('.list').clientHeight);
    return out.map((n) => n.textContent).join();
  };
  await until(tab, cut, (c) => c === '', 'every name in the list is whole and in sight');
  for (const name of more) await on(tab, (n) => window.pad.send({ do: 'delete_sheet', sheet: window.pad.pad.chrome().sheets.find((s) => s.name === n).id }), name);

  // A sketch is laid over a drawing and has a list of its own, with all its settings in its row.
  await on(tab, send, { do: 'select', sheet: 'sheet-1' });
  await list(tab, 'sketches');
  await expect(tab, [['Sketches', []]], 'no sketch yet');
  await on(tab, press, 'New sketch');
  await expect(tab, [['Sketches', ['Sketch 1']]], 'a sketch over the plan');
  const row = () => [...document.querySelectorAll('#layers .sheet > :is(input, .ib, .edit)')].map((el) => el.className.replace('ib', '').trim() || el.title).join();
  check((await on(tab, row)) === 'fade,Hide,Lock,Up the stack,Down the stack,edit', `its row sets it: ${await on(tab, row)}`);
  await list(tab, 'drawings');
  await expect(tab, [['Drawings', ['Plan', 'Drawing 2']], ['On paper', ['Paper 1', 'Paper 2']]], 'and it is none of the drawings');

  // Each mode has the list it was left with: Sketch begins with the sketches, 3D with the layers.
  const shows = async (mode, want, what) => {
    await on(tab, send, { do: 'mode', mode });
    await until(tab, () => Boolean(window.pad.windows.worked), (drawn) => drawn === (mode !== '3d'), `the window follows to ${mode}`);
    await until(tab, sign, (s) => s === want, `${what}, in ${mode}`);
  };
  await shows('sketch', 'sketches', 'the sketches show first');
  await shows('3d', 'layers', 'the layers show first');
  await list(tab, 'drawings');
  await shows('design', 'drawings', 'the drawings are still there');
  await shows('3d', 'drawings', 'what a person took stays');
  // From 3D a row shows its drawing, in 2D.
  await on(tab, () => document.querySelector('#layers [data-sheet=sheet-1] .name').click());
  await until(tab, () => [window.pad.pad.chrome().prefs.mode, window.pad.pad.chrome().sheet].join(), (s) => s === 'design,sheet-1', 'a press on a drawing goes to it from 3D');
  if (process.env.SHOT) {
    const { writeFileSync } = await import('node:fs');
    for (const id of ['sketches', 'drawings', 'layers']) {
      await list(tab, id);
      await wait(500);
      writeFileSync(`${process.env.SHOT}-${id}.png`, Buffer.from(await tab.shot(), 'base64'));
    }
  }
} finally {
  await close();
}
