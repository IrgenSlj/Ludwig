// A floor plan in the page, in a real browser (X12): its short name and a height typed cut the solids, a wall shows its
// door, the drawn outlines stay, it follows the drawing in one step, its width is measured, a page has it, a reload too.

import { writeFileSync } from 'node:fs';
import { check } from './common.mjs';
import { drawing, listed, on, ready, served, until, wait } from './page.mjs';

const { url, browser, asked, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
/** The lines of a kind (`seen`, `hidden`, `cut`) on a sheet, each as the corners of its box, in order. */
const lines = (name, kind) => {
  const { sheets } = JSON.parse(window.pad.pad.book());
  const drawn = sheets.find((s) => s.head.name === name && !s.head.meta.deleted);
  return (drawn?.items ?? [])
    .filter((i) => !i.meta.deleted && i.meta.id.startsWith(`${kind}/`))
    .map(({ body: { start, spans } }) => {
      const at = [start, ...spans.map((s) => s.to)];
      const of = (pick, k) => Math.round(pick(...at.map((p) => p[k])));
      return [of(Math.min, 0), of(Math.min, 1), of(Math.max, 0), of(Math.max, 1)].join();
    }).sort().join(' ');
};
const notice = () => window.pad.pad.chrome().notice?.text ?? '';
const shot = async (tab, name) => {
  if (process.env.SHOT) writeFileSync(`${process.env.SHOT}-${name}.png`, Buffer.from(await tab.shot(), 'base64'));
};

try {
  const tab = await browser.tab();
  const type = async (text) => {
    for (const c of text) await tab.key(c);
  };
  await tab.size(1200, 900);
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Ground' });
  // A wall of 4 m with a door 0.9 m wide in it, and a bench behind it.
  for (const corners of [[[0, 0], [4000, 300]], [[1000, -100], [1900, 400]], [[2500, 300], [3500, 700]]]) {
    await on(tab, call, 'rectangle', { corners });
  }
  const drawn = () => JSON.stringify(JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Ground').items);
  const [wall, door, bench] = await on(tab, () => JSON.parse(window.pad.pad.book()).sheets
    .find((s) => s.head.name === 'Ground').items.map((i) => i.meta.id));
  await on(tab, call, 'extrude', { outline: wall, depth: 2500, name: 'Wall' });
  await on(tab, call, 'extrude', { outline: door, depth: 2000, name: 'Door' });
  await on(tab, call, 'extrude', { outline: bench, depth: 500, name: 'Bench' });
  const [part, hole] = await on(tab, () => JSON.parse(window.pad.pad.book()).parts.map((p) => p.meta?.id ?? p.id));
  await on(tab, call, 'subtract', { part, with: [hole] });
  await on(tab, send, { do: 'home' });
  const was = await on(tab, drawn);
  check(!asked.includes('solid.wasm'), 'floor plan: parts alone do not bring the 3D module');

  // In the command line, as a person types it: its short name, then the height.
  await on(tab, () => document.getElementById('line-key').click());
  await type('fp ');
  await until(tab, () => window.pad.pad.chrome().tool, (t) => t === 'floor_plan', 'floor plan: fp and a space start it');
  await shot(tab, 'typed');
  await type('1200 ');
  const CUT = '0,0,1000,300 1900,0,4000,300';
  for (let i = 0; i < 100 && (await on(tab, lines, 'Floor plan 1', 'cut')) !== CUT; i++) await wait(20);
  const cut = await on(tab, lines, 'Floor plan 1', 'cut');
  check(cut === CUT, `floor plan: the wall is cut on both sides of its door: ${cut}`);
  check((await on(tab, lines, 'Floor plan 1', 'seen')).includes('2500,700,3500,700'), 'floor plan: the bench is seen below');
  check((await on(tab, lines, 'Floor plan 1', 'hidden')) === '', 'floor plan: and nothing is drawn as hidden');
  check((await on(tab, drawn)) === was, 'floor plan: the drawn outlines stay');
  // The hand goes on with it, all of it in sight (2.13); then back to the drawing.
  const seen = () => {
    const { pad } = window.pad;
    const [a, b, c, d, e, f] = pad.view();
    const at = ([x, y]) => [a * x + c * y + e, b * x + d * y + f];
    const ends = [at([0, 0]), at([4000, 700])];
    const wide = Math.abs(ends[1][0] - ends[0][0]) / innerWidth;
    return { name: JSON.parse(pad.book()).sheets.find((s) => s.head.meta.id === pad.chrome().sheet)?.head.name, whole: ends.every(([x, y]) => x > 0 && y > 0 && x < innerWidth && y < innerHeight), wide };
  };
  const open = await on(tab, seen);
  check(open.name === 'Floor plan 1' && open.whole && open.wide > 0.4, `floor plan: it is open and all in sight: ${JSON.stringify(open)}`);
  await on(tab, () => window.pad.send({ do: 'select', sheet: JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Ground').head.meta.id }));
  check(asked.includes('solid.wasm') && await on(tab, () => document.getElementById('solid').hidden), 'floor plan: the solids are cut and 3D stays closed');

  // The door made wider: the plan follows in the same step, and one undo takes both back.
  await on(tab, call, 'move_edge', { edges: [{ item: door, span: 1 }], by: 300 });
  const after = await on(tab, lines, 'Floor plan 1', 'cut');
  check(after === '0,0,1000,300 2200,0,4000,300', `floor plan: it follows: ${after}`);
  await on(tab, send, { do: 'undo' });
  check((await on(tab, lines, 'Floor plan 1', 'cut')) === CUT, 'floor plan: one undo takes both back');

  // It is listed with the plans, and one tap opens it; a cut of it is refused and says what to do.
  await on(tab, () => document.querySelector('.view-key').click());
  await until(tab, listed, (v) => v.includes('Ground*') && v.includes('Floor plan 1'), 'floor plan: the plans list it');
  await on(tab, drawing, 'Floor plan 1');
  check(!(await on(tab, listed)), 'floor plan: which closes the menu');
  await on(tab, () => document.querySelector('.view-key').click());
  await until(tab, listed, (v) => v.includes('Floor plan 1*') && !v.includes('Ground*'), 'floor plan: one tap opens it');
  await on(tab, () => document.querySelector('.view-key').click());
  await on(tab, () => document.querySelector('#line input').focus());
  await type('fp 900 ');
  await until(tab, notice, (n) => n.includes('open the one the parts are drawn on'), 'floor plan: none is cut from a cut one');
  await tab.key('Escape');
  await on(tab, send, { do: 'home' });
  await shot(tab, 'plan');

  // The door's width is measured on it, and a page shows it to scale.
  const jamb = await on(tab, () => {
    const at = JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Floor plan 1');
    const id = (x) => at.items.find((i) => i.meta.id.startsWith('cut/')
      && [i.body.start, ...i.body.spans.map((s) => s.to)].some((p) => Math.round(p[0]) === x));
    const corner = (i, x) => {
      const n = [i.body.start, ...i.body.spans.map((s) => s.to)].findIndex((p) => Math.round(p[0]) === x && Math.round(p[1]) === 0);
      return { on: 'end', curve: { item: i.meta.id, span: Math.max(0, n - 1) }, t: n ? 1 : 0 };
    };
    return { sheet: at.head.meta.id, a: corner(id(1000), 1000), b: corner(id(1900), 1900) };
  });
  await on(tab, call, 'dimension', { a: jamb.a, b: jamb.b, line: [1400, -500], along: 0 });
  const said = () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Floor plan 1')
    .items.filter((i) => !i.meta.deleted && i.body.kind === 'dimension').map((i) => i.body.text).join();
  check((await on(tab, said)) === '900', `floor plan: the door is 900 wide on it: ${await on(tab, said)}`);
  await on(tab, send, { do: 'new_sheet', kind: 'paper', name: 'Sheet 1' });
  const middle = await on(tab, () => {
    const [x0, y0, x1, y1] = JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Sheet 1').head.rect;
    return [(x0 + x1) / 2, (y0 + y1) / 2];
  });
  await on(tab, call, 'place_view', { figure: jamb.sheet, scale: 20, middle });
  await on(tab, send, { do: 'home' });
  await shot(tab, 'page');

  await new Promise((r) => setTimeout(r, 900)); // the book is kept 400 ms after a change
  await tab.open(url());
  await ready(tab);
  check((await on(tab, lines, 'Floor plan 1', 'cut')) === CUT, 'floor plan: a reload has it');
} finally {
  await close();
}
