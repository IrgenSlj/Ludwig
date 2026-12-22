// A title block by hand in the page, in a real browser (PLAN D1b): the sheet's settings turn the strip on and ask for
// its words, one field each; Tab goes from one to the next, and a second sheet shows what the first lends it.

import { check } from './common.mjs';
import { on, ready, served, wait } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
/** What was typed for each sheet of paper, bottom first. */
/** The strip of each page: the first sheet is the plan Ludwig opens on. */
const typed = () => JSON.parse(window.pad.pad.book()).sheets.slice(1).map((s) => s.head.title ?? null);
/** A key of the title block's own row: the legend above it has keys of the same names. */
const strip = (text) => [...document.querySelectorAll('.popup.on [aria-label="Title block"] button')].find((b) => b.textContent === text)?.click();
const middle = (name) => {
  const { x, y, width, height } = document.querySelector(`.popup input[name="${name}"]`).getBoundingClientRect();
  return [x + width / 2, y + height / 2];
};
const typing = () => [document.activeElement.name, document.activeElement.value];
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
/** Asks until the answer is `want`, for the page answers at its next frame; then the last answer, for the report. */
const until = async (tab, ask, want) => {
  let got = await on(tab, ask);
  for (let i = 0; i < 100 && !same(got, want); i++) {
    await wait(20);
    got = await on(tab, ask);
  }
  return got;
};
const expect = async (tab, ask, want, what) => {
  const got = await until(tab, ask, want);
  check(same(got, want), `${what}: ${JSON.stringify(got)}`);
};
/** The sheet drawn on as the panel names it, and what the open settings show: each field and its hint. */
const listed = () => document.querySelector('.sheet.on .name')?.textContent.trim();
const fields = () => [...document.querySelectorAll('.popup.on .field input')].slice(0, 3).map((f) => [f.value, f.placeholder]);
const EMPTY = [['', ''], ['', ''], ['', '']];

try {
  const tab = await browser.tab();
  await tab.size(1200, 900);
  await tab.open(url('ludwig'));
  await ready(tab);
  const sheet = () => on(tab, () => window.pad.pad.chrome().sheet);
  const settings = () => on(tab, () => document.querySelector('.sheet.on .edit').click());
  await on(tab, send, { do: 'new_sheet', kind: 'paper', name: 'Sheet 1' });
  await on(tab, send, { do: 'look', sheet: await sheet(), format: 'A4' });
  await on(tab, () => document.querySelector('#foot [title^="Layers"]').click());
  await until(tab, listed, 'Sheet 1');
  await settings();
  await until(tab, () => !!document.querySelector('.popup.on [aria-label="Title block"]'), true);
  await on(tab, strip, 'Bottom right');
  await expect(tab, typed, [{}], 'the settings turn the strip on');
  await until(tab, fields, EMPTY);

  await tab.click(...(await on(tab, middle, 'studio')));
  await tab.type('North');
  await tab.tabKey();
  await expect(tab, typing, ['project', ''], 'Tab goes to the next field');
  await until(tab, typed, [{ studio: 'North' }]);
  await wait(100); // the page's answer to the first
  await expect(tab, typing, ['project', ''], 'which stays the one typed in');
  await tab.type('House');
  await tab.tabKey();
  await expect(tab, typing, ['number', ''], 'and to the next');
  await tab.type('A-101');
  // Closed while a field is being typed in, that field is done.
  await settings();
  const first = { studio: 'North', project: 'House', number: 'A-101' };
  await expect(tab, typed, [first], 'each field is kept as it is left');

  // Two fields left before the page's next frame, and one left as it was by Escape.
  await settings();
  await until(tab, fields, [['North', 'North'], ['House', 'House'], ['A-101', 'A-101']]);
  await on(tab, () => {
    const of = (name) => document.querySelector(`.popup.on input[name="${name}"]`);
    for (const [name, text] of [['revision', 'B'], ['date', 'May'], ['number', 'no']]) {
      of(name).focus();
      of(name).value = text;
    }
    of('number').dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
  });
  const all = { ...first, revision: 'B', date: 'May' };
  await expect(tab, typed, [all], 'fields left one right after the other are both kept');

  await on(tab, send, { do: 'new_sheet', kind: 'paper', name: 'Sheet 2' });
  await on(tab, send, { do: 'look', sheet: await sheet(), format: 'A4' });
  await until(tab, listed, 'Sheet 2');
  await settings();
  await on(tab, strip, 'Bottom right');
  const lent = [['', 'North'], ['', 'House'], ['', '']];
  await expect(tab, fields, lent, 'a second sheet shows what the first lends');
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(process.env.SHOT, Buffer.from(await tab.shot(), 'base64'));
  await on(tab, strip, 'None');
  await expect(tab, typed, [all, null], 'and the strip is taken off again');
} finally {
  await close();
}
