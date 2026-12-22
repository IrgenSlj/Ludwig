// Blocks and groups in the page (R3, R4): the keys, a pick of the base and of the place, the list of blocks, a change that
// shows in each copy, and items tied and freed.

import { check } from './common.mjs';
import { on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const book = () => {
  const { sheets } = JSON.parse(window.pad.pad.book());
  const live = (s) => (s?.items ?? []).filter((i) => !i.meta.deleted);
  const named = (n) => sheets.find((s) => s.head.name === n);
  return { plan: live(named('Plan')).map((i) => i.body.kind), block: live(named('Block 1')).length };
};
const hint = () => document.querySelector('#hint span').textContent;
/** A point of the sheet drawn on, on the screen. */
const at = (x, y) => {
  const r = document.querySelector('#pad').getBoundingClientRect(), v = window.pad.pad.view();
  return [r.left + v[4] + (v[0] * x + v[2] * y), r.top + v[5] + (v[1] * x + v[3] * y)];
};

try {
  const tab = await browser.tab();
  await tab.size(1200, 900);
  await tab.open(url('ludwig'));
  await ready(tab);
  await on(tab, () => {
    const { pad, send } = window.pad;
    const call = (id, args) => pad.commit(pad.call({ id, args }));
    call('line', { refs: [[0, 0], [0, 900]] });
    call('arc', { start: [900, 0], center: [0, 0], end: [0, 900], ccw: true });
    call('line', { refs: [[-3000, -1000], [4000, -1000]] });
    send({ do: 'run', id: 'zoom_fit' });
    send({ do: 'pick', tool: 'select' });
  });
  // A window from the left takes what lies wholly in it.
  const [from, to] = [await on(tab, at, -300, 1100), await on(tab, at, 1100, -300)];
  await tab.drag(from, to);
  await until(tab, () => window.pad.pad.chrome().status.selected, (n) => n === 2, 'the leaf and its swing are selected');
  await on(tab, () => window.pad.send({ do: 'pick', tool: 'make_block' }));
  await until(tab, hint, (t) => t.includes('Pick the base'), 'the hint asks for the base');
  await tab.click(...(await on(tab, at, 0, 0)));
  await until(tab, book, (b) => b.block === 2 && b.plan.join() === 'path,view', 'the two are a block, and a copy lies there');

  await on(tab, () => window.pad.send({ do: 'pick', tool: 'place_block' }));
  await until(tab, hint, (t) => t.includes('the number turns it'), 'a block is in hand');
  check((await on(tab, () => document.querySelector('#tool-mode').textContent)) === 'Block 1', 'by its name');
  await on(tab, () => {
    const field = document.querySelector('#corner-length');
    field.value = '-90';
    field.dispatchEvent(new Event('input'));
  });
  await tab.click(...(await on(tab, at, 2500, -1000)));
  await until(tab, book, (b) => b.plan.join() === 'path,view,view', 'a second copy');

  await on(tab, () => document.querySelector('#foot [title^=Layers]').click());
  const rows = (of) => [...document.querySelectorAll(`#layers [aria-label=${of}] .name`)].map((n) => n.textContent);
  check((await on(tab, rows, 'Blocks')).join() === 'Block 1', 'the block has a list of its own');
  check((await on(tab, rows, 'Model')).join() === 'Plan', 'and is not among the figures');
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(process.env.SHOT, Buffer.from(await tab.shot(), 'base64'));

  // The block is opened by its name and drawn in; every copy has it.
  await on(tab, () => document.querySelector('#layers [aria-label=Blocks] .name').click());
  await until(tab, () => document.querySelector('.sheet.on .name')?.textContent, (n) => n === 'Block 1', 'the block is open');
  await on(tab, () => {
    const { pad } = window.pad;
    pad.commit(pad.call({ id: 'line', args: { refs: [[0, 0], [900, 0]] } }));
  });
  await until(tab, book, (b) => b.block === 3 && b.plan.join() === 'path,view,view', 'a line in the block is in no copy’s own');
  await on(tab, () => document.querySelector('#layers [aria-label=Model] .name').click());
  await on(tab, () => window.pad.send({ do: 'pick', tool: 'take_apart' }));
  await tab.click(...(await on(tab, at, 0, 450)));
  await until(tab, book, (b) => b.plan.join() === 'path,view,path,path,path', 'taken apart it is three lines, the new one too');

  // The three are tied by the keys, picked as one by a tap on one, and freed.
  const tied = () => {
    const items = JSON.parse(window.pad.pad.book()).sheets.flatMap((s) => s.items ?? []);
    return [window.pad.pad.chrome().status.selected, items.filter((i) => i.group && !i.meta.deleted).length].join();
  };
  const press = (shiftKey) => window.dispatchEvent(new KeyboardEvent('keydown', { key: 'g', ctrlKey: true, shiftKey }));
  await on(tab, () => window.pad.send({ do: 'pick', tool: 'select' }));
  await tab.drag(from, to);
  await until(tab, tied, (t) => t === '3,0', 'the three are selected');
  await on(tab, press, false);
  await until(tab, tied, (t) => t === '3,3', 'Ctrl G ties them');
  await tab.click(...(await on(tab, at, 3500, -1000)));
  await until(tab, tied, (t) => t === '1,3', 'the line outside is picked alone');
  await tab.click(...(await on(tab, at, 0, 450)));
  await until(tab, tied, (t) => t === '3,3', 'a tap on one picks the group');
  await on(tab, press, true);
  await until(tab, tied, (t) => t === '3,0', 'Ctrl Shift G frees them');
} finally {
  await close();
}
