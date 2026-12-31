// The window of lists, in a real browser (M1, ON3): a new Ludwig opens on the plan, its drawings and its pages are listed
// apart, and its sketches have a list of their own, which Sketch shows first, as 3D does the layers.

import { standing } from '../../apps/pad/zerocross.js';
import { check } from './common.mjs';
import { hands, list, on, ready, served, until, wait } from './page.mjs';

// The red cross of 3D, from the matrix a view gives (V417): `right` and `rise` are the ways of the screen in the model, at `k` px a mm.
const seenBy = (right, rise, k, deep = 0) => {
  const front = [right[1] * rise[2] - right[2] * rise[1], right[2] * rise[0] - right[0] * rise[2], right[0] * rise[1] - right[1] * rise[0]];
  return [0, 1, 2].flatMap((i) => [(right[i] * 2 * k) / 800, (rise[i] * 2 * k) / 600, -front[i] / 1e4, 0]).concat(0, 0, deep, 1);
};
const spans = (corners) => [0, 1].map((i) => {
  const px = [...corners].filter((_, at) => at % 3 === i).map((n) => (n * [800, 600][i]) / 2);
  return [Math.min(...px), Math.max(...px)].map(Math.round).join();
}).join(' ');
const STROKE = 18; // two triangles of three corners, three numbers each
const above = standing(seenBy([1, 0, 0], [0, 1, 0], 0.1), [800, 600], 0);
check(above.length === (4 + 2 + 4 + 3) * STROKE, `cross: from straight above X and Y alone: ${above.length / STROKE}`);
check(spans(above) === '-15,24 -15,24', `cross: dashes to one side, letters past the other: ${spans(above)}`);
check(spans(standing(seenBy([1, 0, 0], [0, 1, 0], 7), [800, 600], 0)) === spans(above), 'cross: as large at every zoom');
const aslant = [[0.8, -0.6, 0], [0.3, 0.4, Math.sqrt(0.75)]];
check(standing(seenBy(...aslant, 0.1), [800, 600], 0).length === 20 * STROKE, 'cross: aslant all three, X, Y and Z');
check([-5, 5].every((deep) => standing(seenBy(...aslant, 0.1, deep), [800, 600], 0).every((n) => Math.abs(n) <= 1)), 'cross: before or behind all solids it is not cut off');
check(standing(seenBy(...aslant, 0.1, -5), [800, 600], 1) === null, 'cross: what a section cuts away has none');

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
  // Red on both lines and in both letters, none past the dashes, and three dashes each.
  const CROSS = [1, 1, 1, 1, 0, 0, 3, 3];
  const plain = () => {
    const canvas = document.createElement('canvas');
    window.pad.painter.plot(canvas);
    const all = canvas.getContext('2d').getImageData(0, 0, canvas.width, canvas.height).data;
    for (let i = 0; i < all.length; i += 4) if (all[i] > all[i + 2] + 60) return false;
    return all.length > 0;
  };
  const mark = () => {
    const { painter, pad } = window.pad;
    painter.again();
    painter.frame();
    const m = pad.view();
    // Whether there is red so many px right of 0,0,0 and under it: on the two lines and the letters.
    const red = (x, y) => {
      const k = painter.dpr;
      const near = painter.g.getImageData(Math.round((m[4] + x) * k) - 1, Math.round((m[5] + y) * k) - 1, 3, 3).data;
      return [...Array(9).keys()].some((i) => near[4 * i] > near[4 * i + 2] + 60) ? 1 : 0;
    };
    // Along the other side of an axis: how often it goes over from red to none.
    const gaps = (x, y) => {
      const [wide, high] = [x ? 20 : 1, y ? 20 : 1].map((n) => n * painter.dpr);
      const { data } = painter.g.getImageData(Math.floor((m[4] + x) * painter.dpr), Math.floor((m[5] + (y && 1)) * painter.dpr), wide, high);
      const on = [...Array(data.length / 4).keys()].map((i) => data[4 * i] > data[4 * i + 2] + 60);
      return on.filter((is, i) => is && !on[i + 1]).length;
    };
    return [[10, 0], [0, -10], [21, 0], [0, -21], [-21, 0], [0, 21]].map((at) => red(...at)).concat(gaps(-20, 0), gaps(0, 1));
  };
  got = await on(tab, mark);
  check(same(got, CROSS), `a red cross marks 0,0,0, with a letter at the end of each line: ${JSON.stringify(got)}`);
  await on(tab, send, { do: 'pan_view', dx: 120, dy: -40 });
  await wait(60);
  got = await on(tab, mark);
  check(same(got, CROSS), `and goes with the view: ${JSON.stringify(got)}`);
  check(await on(tab, plain), 'and no picture of the drawing has it');
  // Mixed in the stack: Plan, a page, a drawing, a page.
  await make(tab, 'Sheet');
  await expect(tab, [['Drawings', ['Plan']], ['Sheets', ['Sheet 1']]], 'a page goes to the pages');
  check((await on(tab, mark)).every((n) => !n), 'a page has no such mark');
  await make(tab, 'Empty drawing');
  await expect(tab, [['Drawings', ['Drawing 2', 'Plan']], ['Sheets', ['Sheet 1']]], 'a drawing to the drawings');
  await make(tab, 'Sheet');
  await expect(tab, [['Drawings', ['Drawing 2', 'Plan']], ['Sheets', ['Sheet 2', 'Sheet 1']]], 'the last made on top');
  const step = async (name, way) => {
    await on(tab, edit, name);
    await on(tab, press, way, '#sheet-settings');
  };
  await step('Plan', 'Up');
  await expect(tab, [['Drawings', ['Plan', 'Drawing 2']], ['Sheets', ['Sheet 2', 'Sheet 1']]], 'a step up passes the next of its kind');
  await step('Sheet 2', 'Down');
  await expect(tab, [['Drawings', ['Plan', 'Drawing 2']], ['Sheets', ['Sheet 1', 'Sheet 2']]], 'and so does a step down');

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
  await expect(tab, [['Drawings', ['Plan', 'Drawing 2']], ['Sheets', ['Sheet 1', 'Sheet 2']]], 'and it is none of the drawings');

  // Each mode has the list it was left with: Sketch begins with the sketches, 3D with the layers.
  const shows = async (mode, want, what) => {
    await hands(tab, mode);
    await until(tab, () => Boolean(window.pad.windows.worked), (drawn) => drawn === (mode !== '3d'), `the window follows to ${mode}`);
    await until(tab, sign, (s) => s === want, `${what}, in ${mode}`);
  };
  await shows('sketch', 'sketches', 'the sketches show first');
  await shows('3d', 'layers', 'the layers show first');
  await list(tab, 'drawings');
  await shows('design', 'drawings', 'the drawings are still there');
  await shows('3d', 'drawings', 'what a person took stays');
  // From 3D a row shows its drawing, and the keys stay (V411).
  await on(tab, () => document.querySelector('#layers [data-sheet=sheet-1] .name').click());
  await until(tab, () => [window.pad.pad.chrome().prefs.mode, window.pad.pad.chrome().sheet].join(), (s) => s === '3d,sheet-1', 'a press on a drawing goes to it from 3D');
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
