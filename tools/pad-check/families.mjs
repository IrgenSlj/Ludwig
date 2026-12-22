// Named values of a block in the page (R5): two picks measure a door, its settings hold a table of values and types, and the strip
// beside the tool gives a picked copy a type or a width of its own.

import { check } from './common.mjs';
import { on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const at = (x, y) => {
  const r = document.querySelector('#pad').getBoundingClientRect(), v = window.pad.pad.view();
  return [r.left + v[4] + (v[0] * x + v[2] * y), r.top + v[5] + (v[1] * x + v[3] * y)];
};
const hint = () => document.querySelector('#hint span').textContent;
const family = () => window.pad.pad.chrome().sheets.find((s) => s.name === 'Door')?.family;
const fit = () => {
  const copy = JSON.parse(window.pad.pad.book()).sheets.flatMap((s) => s.items ?? []).find((i) => i.body.kind === 'view');
  return JSON.stringify([copy.body.type ?? null, copy.body.values ?? {}]);
};
/** Types into the field of that name and leaves it, as Enter does. */
const type = async (tab, label, text) => {
  await until(tab, `() => Boolean(document.querySelector('input[aria-label="${label}"]'))`, Boolean, `there is a field ${label}`);
  await on(tab, (label, text) => {
    const field = document.querySelector(`input[aria-label="${label}"]`);
    field.focus();
    field.value = text;
    field.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter' }));
  }, label, text);
};
const keys = () => [...document.querySelectorAll('#sheet-settings button')].map((b) => b.textContent);
/** Presses the key of the settings that says so, once the page has drawn it. */
const press = async (tab, text) => {
  await until(tab, keys, (all) => all.includes(text), `there is a key ${text}`);
  await on(tab, (text) => [...document.querySelectorAll('#sheet-settings button')].find((b) => b.textContent === text).click(), text);
};

try {
  const tab = await browser.tab();
  await tab.size(1200, 900);
  await tab.open(url('ludwig'));
  await ready(tab);
  await on(tab, () => {
    const { pad, send } = window.pad;
    const call = (id, args) => pad.commit(pad.call({ id, args }));
    const plan = pad.chrome().sheet;
    call('rectangle', { corners: [[-100, -100], [0, 0]] });
    call('rectangle', { corners: [[900, -100], [1000, 0]] });
    call('rectangle', { corners: [[0, 0], [40, 900]] });
    call('arc', { start: [900, 0], center: [0, 0], end: [0, 900], ccw: true });
    const items = JSON.parse(pad.book()).sheets.find((s) => s.head.name === 'Plan').items.map((i) => i.meta.id);
    call('make_block', { items, base: [0, 0], name: 'Door' });
    send({ do: 'select', sheet: pad.chrome().sheets.find((s) => s.name === 'Door').id });
    send({ do: 'run', id: 'zoom_fit' });
    window.plan = plan;
  });
  const open = async () => {
    await on(tab, () => document.querySelector('#foot [title^=Layers]').click());
    await until(tab, () => document.querySelector('#layers .sheet.on .name')?.textContent, (n) => n === 'Door', 'the block is the sheet drawn on');
    await on(tab, () => document.querySelector('#layers .sheet.on .edit').click());
  };
  await open();
  await press(tab, 'Name a value');
  await until(tab, hint, (t) => t.includes('Pick the edge that stays'), 'the tool is in hand and says what to pick');
  await tab.click(...(await on(tab, at, 0, -50)));
  await until(tab, hint, (t) => t.includes('Pick the edge that goes'), 'then the other edge');
  await tab.click(...(await on(tab, at, 900, -50)));
  await until(tab, family, (f) => f?.values[0].name === 'width' && f.values[0].drawn === 900, 'the width is named');

  await open();
  await press(tab, 'New type');
  await until(tab, family, (f) => f.types[0]?.name === 'Type 1', 'a type as drawn');
  await type(tab, 'width of Type 1', '800');
  await until(tab, family, (f) => f.types[0].values.width === 800, 'its width is typed');
  await type(tab, 'Name of the type Type 1', '800');
  await until(tab, family, (f) => f.types[0].name === '800', 'and its name');
  await type(tab, 'Least width', '600');
  await until(tab, family, (f) => f.values[0].least === 600, 'a range');
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(`${process.env.SHOT}-block.png`, Buffer.from(await tab.shot(), 'base64'));

  // The windows close, as they lie over the door.
  await on(tab, () => document.querySelector('#foot [title^=Layers]').click());
  await on(tab, () => {
    window.pad.send({ do: 'select', sheet: window.plan });
    window.pad.send({ do: 'run', id: 'zoom_fit' });
    window.pad.send({ do: 'pick', tool: 'select' });
  });
  check(await on(tab, () => document.querySelector('#copy-fields').hidden), 'no copy is picked');
  await tab.click(...(await on(tab, at, 950, -100)));
  await until(tab, () => document.querySelector('#copy-fields').hidden, (h) => !h, 'a picked copy shows its fields');
  await on(tab, () => {
    const pick = document.querySelector('#copy-fields select');
    pick.value = '800';
    pick.dispatchEvent(new Event('change'));
  });
  await until(tab, fit, (f) => f === '["800",{}]', 'the copy is of the type');
  await type(tab, 'width', '1050');
  await until(tab, fit, (f) => f === '["800",{"width":1050}]', 'with a width of its own');
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(`${process.env.SHOT}-copy.png`, Buffer.from(await tab.shot(), 'base64'));
  await type(tab, 'width', '500');
  await until(tab, () => document.querySelector('#toast').textContent, (t) => t.length > 0, 'out of its range is refused in words');
  check((await on(tab, fit)) === '["800",{"width":1050}]', 'and changes nothing');
  await until(tab, () => document.querySelector('#copy-fields input').value, (v) => v === '1050', 'the field shows what it was');
} finally {
  await close();
}
