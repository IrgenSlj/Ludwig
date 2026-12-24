// A DXF file by hand in the page, in a real browser (PLAN D2f): picked or dropped, it is shown as what it would make,
// its unit is asked for when it states none, and Import makes the figure in one undo and opens it.

import { check } from './common.mjs';
import { on, ready, served, wait } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const sheets = () => JSON.parse(window.pad.pad.book()).sheets.filter((s) => !s.head.meta.deleted).map((s) => [s.head.name, s.items.length]);
/** What the open pop-up says: its title, the unit pressed, its lines, and whether Import can be pressed. */
const shown = () => {
  const el = document.querySelector('#import.on');
  if (!el) return null;
  const go = [...el.querySelectorAll('button')].find((b) => b.textContent === 'Import');
  const pressed = el.querySelector('[aria-pressed=true]')?.textContent ?? null;
  return { title: el.querySelector('.title').textContent, pressed, lines: [...el.querySelectorAll('.note')].map((p) => p.textContent), can: !go.disabled };
};
const press = (text) => [...document.querySelectorAll('#import.on button')].find((b) => b.textContent === text).click();
/** Drops a file on the sheet; answers whether the page took it, or the browser would have left for it. */
const drop = (name, bytes) => {
  const data = new DataTransfer();
  data.items.add(new File([new Uint8Array(bytes)], name));
  const e = new DragEvent('drop', { dataTransfer: data, bubbles: true, cancelable: true });
  const over = new DragEvent('dragover', { dataTransfer: data, bubbles: true, cancelable: true });
  const at = document.querySelector('canvas');
  at.dispatchEvent(over);
  at.dispatchEvent(e);
  return over.defaultPrevented && e.defaultPrevented;
};
/** Asks until `ok` holds of the answer; then the last answer. */
const until = async (tab, ask, ok) => {
  let got = await on(tab, ask);
  for (let i = 0; i < 200 && !ok(got); i++) {
    await wait(20);
    got = await on(tab, ask);
  }
  return got;
};
const lines = (groups) => groups.split(' ').join('\n') + '\n';
const file = (header) => [...Buffer.from(lines(`0 SECTION 2 HEADER ${header}0 ENDSEC 0 SECTION 2 ENTITIES 0 LINE 8 walls 10 0 20 0 11 3 21 2 0 WIPEOUT 8 walls 0 TEXT 8 notes 10 1 20 1 40 0.2 1 caf#`).replace('#', '\u00e9') + lines('0 ENDSEC 0 EOF'), 'latin1')];

try {
  const tab = await browser.tab();
  await tab.size(1200, 900);
  await tab.open(url('ludwig'));
  await ready(tab);
  const [page] = await on(tab, sheets);

  // It states metres.
  check(await on(tab, drop, 'Ground floor.DXF', file('9 $INSUNITS 70 6 ')), 'the page takes a dropped file');
  let got = await until(tab, shown, Boolean);
  check(got?.title === 'Ground floor.DXF' && got.pressed === 'As the file says' && got.can, `it is shown first: ${JSON.stringify(got)}`);
  check(/3000 by 2000 mm/.test(got?.lines[0]) && got?.lines.some((l) => l === 'not read: WIPEOUT (1)'), `with its size and what is not read: ${got?.lines}`);
  check(same(await on(tab, sheets), [page]), 'and nothing is made yet');
  // It states no line weight: each colour is asked for once, and a unit chosen later keeps the answer.
  const asked = () => [...document.querySelectorAll('#import.on .asks select')].map((s) => [s.ariaLabel ?? s.getAttribute('aria-label'), s.value]);
  check(same(await on(tab, asked), [['Line weight of Black', '25']]), `a weight is asked for: ${JSON.stringify(await on(tab, asked))}`);
  await on(tab, () => {
    const pick = document.querySelector('#import.on .asks select');
    pick.value = '50';
    pick.dispatchEvent(new Event('change'));
  });
  check(same(await until(tab, asked, (a) => a[0]?.[1] === '50'), [['Line weight of Black', '50']]), 'and taken');
  got = await until(tab, shown, (s) => s?.can);
  await on(tab, press, 'Import');
  const made = await until(tab, sheets, (s) => s.length === 2);
  const layers = await on(tab, () => window.pad.pad.chrome().layers.list.map((l) => [l.name, l.weight]));
  check(same(layers, [['walls', 50], ['notes', 50]]), `the file's layers come with it: ${JSON.stringify(layers)}`);
  check(same(made[1], ['Ground floor', 2]), `Import makes the figure: ${JSON.stringify(made)}`);
  const text = await on(tab, () => JSON.parse(window.pad.pad.book()).sheets[1].items.find((i) => i.body.kind === 'note').body.text);
  check(text === 'caf\u00e9', `an old file's letters are read: ${text}`);
  const open = () => { const c = window.pad.pad.chrome(); return c.sheets.find((s) => s.id === c.sheet).name; };
  check((await on(tab, open)) === 'Ground floor' && (await on(tab, shown)) === null, 'and opens it');
  // The wall goes from 0 to 3 m; the page before it was somewhere else.
  const ends = await on(tab, () => {
    const m = window.pad.pad.view();
    const { width, height } = document.getElementById('pad').getBoundingClientRect();
    return [[0, 0], [3000, 2000]].map(([x, y]) => [(m[0] * x + m[2] * y + m[4]) / width, (m[1] * x + m[3] * y + m[5]) / height]);
  });
  check(ends.flat().every((s) => s > 0 && s < 1) && ends[1][0] - ends[0][0] > 0.4, `all of it in the window: ${JSON.stringify(ends)}`);
  if (process.env.SHOT) { await wait(300); (await import('node:fs')).writeFileSync(process.env.SHOT, Buffer.from(await tab.shot(), 'base64')); }
  await on(tab, send, { do: 'undo' });
  check(same(await on(tab, sheets), [page]), 'one undo takes it away');

  // It states no unit, so nothing is made until one is given.
  await on(tab, drop, 'site.dxf', file(''));
  got = await until(tab, shown, Boolean);
  check(!got?.can && /does not state its unit/.test(got?.lines[0]), `a file without a unit asks for one: ${JSON.stringify(got)}`);
  await on(tab, press, 'cm');
  got = await until(tab, shown, (s) => s?.can);
  check(got.pressed === 'cm' && /30 by 20 mm/.test(got.lines[0]), `and shows its size in it: ${JSON.stringify(got)}`);
  // Back to the file's own word, which it does not have: what was read in centimetres is not kept.
  await on(tab, press, 'As the file says');
  got = await until(tab, shown, (s) => s?.pressed === 'As the file says');
  check(!got?.can && /does not state its unit/.test(got?.lines[0]), `and asks again without it: ${JSON.stringify(got)}`);
  await on(tab, press, 'cm');
  await until(tab, shown, (s) => s?.can);
  // A name being typed is kept by the press of the mouse that ends it, and that press counts.
  const at = (what) => on(tab, (what) => {
    const all = [...document.querySelectorAll('#import.on input, #import.on button')];
    const { x, y, width, height } = all.find((el) => (el.name ?? '') === what || el.textContent === what).getBoundingClientRect();
    return [x + width / 2, y + height / 2];
  }, what);
  await tab.click(...(await at('name')));
  await tab.type(' plan');
  await tab.click(...(await at('Import')), 100);
  const named = await until(tab, sheets, (s) => s.length === 2);
  check(named[1]?.[0] !== 'site' && named[1]?.[0].includes(' plan'), `the name typed last is the figure's: ${JSON.stringify(named)}`);
  await on(tab, send, { do: 'undo' });
  await on(tab, drop, 'site.dxf', file(''));
  await until(tab, shown, Boolean);
  await on(tab, press, 'Cancel');
  check((await on(tab, shown)) === null && same(await on(tab, sheets), [page]), 'Cancel leaves the book as it was');

  // Any other file dropped changes nothing, and the page stays.
  check(await on(tab, drop, 'other.txt', [65]), 'another file does not take the page away');
  // A saved book asks first, as it takes this one's place (O11), whether its name ends as today or as before.
  const other = [...Buffer.from(await on(tab, () => window.pad.pad.book().replace(/"name":"[^"]*"/, '"name":"Other"')))];
  const asks = () => document.querySelector('#instead.on .title')?.textContent ?? null;
  const answer = (text) => [...document.querySelectorAll('#instead.on button')].find((b) => b.textContent === text).click();
  for (const name of ['house.json', 'house.mies']) {
    check(await on(tab, drop, name, other), `${name} is taken`);
    check((await until(tab, asks, Boolean)) === name && same(await on(tab, sheets), [page]), `${name} asks before it opens`);
    if (process.env.SHOT_ASK) (await import('node:fs')).writeFileSync(process.env.SHOT_ASK, Buffer.from(await tab.shot(), 'base64'));
    await on(tab, answer, 'Cancel');
    check((await on(tab, asks)) === null && same(await on(tab, sheets), [page]), 'Cancel leaves the drawing as it was');
  }
  // What it saves ends in `.mies`, and opens again.
  const saved = () => new Promise((ok) => {
    const { click } = HTMLAnchorElement.prototype;
    HTMLAnchorElement.prototype.click = function () {
      HTMLAnchorElement.prototype.click = click;
      fetch(this.href).then((r) => r.text()).then((text) => ok([this.download, text.startsWith('PK') && text.includes(window.pad.pad.book())]));
    };
    [...document.querySelectorAll('#instead.on button')].find((b) => b.textContent === 'Save this one').click();
  });
  await on(tab, drop, 'house.mies', other);
  await until(tab, asks, Boolean);
  check(same(await on(tab, saved), ['sketch.mies', true]) && (await on(tab, asks)) !== null, 'the open drawing can be saved first');
  await on(tab, answer, 'Open');
  const opened = await until(tab, sheets, ([s]) => s?.[0] === 'Other');
  check(opened[0]?.[0] === 'Other' && (await until(tab, asks, (a) => a === null)) === null, `and then the book opens: ${JSON.stringify(opened)}`);
  // One that holds what this Ludwig can't read stays out, and the drawing stays.
  await on(tab, drop, 'newer.mies', [...Buffer.from(Buffer.from(other).toString().replace('{"format"', '{"glass":1,"format"'))]);
  await until(tab, asks, Boolean);
  await on(tab, answer, 'Open');
  const told = () => document.body.innerText.match(/cannot read glass[^\n]*/)?.[0] ?? null;
  check((await until(tab, told, Boolean)) !== null && (await on(tab, sheets))[0][0] === 'Other', 'a book it can\'t read whole is refused by name');
  await on(tab, answer, 'Cancel');

  // The browser keeps what was imported.
  await on(tab, drop, 'kept.dxf', file('9 $INSUNITS 70 6 '));
  await until(tab, shown, Boolean);
  await on(tab, press, 'Import');
  await until(tab, sheets, (s) => s.length === 2);
  await tab.open(url('ludwig'));
  await ready(tab);
  const kept = await until(tab, sheets, (s) => s.length === 2);
  check(kept[1]?.[0] === 'kept', `it is there after the page is loaded again: ${JSON.stringify(kept)}`);

  // The pad opens without the module that can read one, and loads it for the file.
  await tab.open(url('pad'));
  await ready(tab);
  const exact = () => Boolean(window.pad.pad.x.pad_call);
  const before = await on(tab, exact);
  await on(tab, drop, 'late.dxf', file('9 $INSUNITS 70 6 '));
  const late = await until(tab, shown, Boolean);
  check(!before && late?.can && (await on(tab, exact)), `the pad reads one too: ${before} ${JSON.stringify(late)}`);
} finally {
  await close();
}
