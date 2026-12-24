// A label by hand in the page, in a real browser (PLAN D1): Ludwig's text key opens a field where it is tapped, and
// what is typed closes as strokes of the lettering; tapped again it opens with its text; one undo takes it back. Then
// the sheet with it leaves by the file panel's keys as SVG, PDF and DXF.

import { check } from './common.mjs';
import { on, ready, served, wait } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const labels = () =>
  JSON.parse(window.pad.pad.book()).sheets[0].items.filter((i) => i.body.kind === 'note' && !i.meta.deleted).map((i) => i.body);
const field = () => {
  const f = document.querySelector('textarea.on');
  return f && { text: f.value, focused: document.activeElement === f };
};
/** Waits until the field is open, or shut. */
const until = async (tab, open) => {
  for (let i = 0; i < 100 && Boolean(await on(tab, field)) !== open; i++) await wait(20);
  return on(tab, field);
};

try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.open(url('ludwig'));
  await ready(tab);
  await on(tab, send, { do: 'pick', tool: 'text' });
  await tab.click(500, 300);
  check((await until(tab, true))?.focused, 'a tap with the text key opens a field to type in');
  await tab.type('Living room');
  await tab.click(800, 600);
  await until(tab, false);
  // A letter put together from two keys may arrive once the field is shut; there is nothing left to write in.
  await on(tab, () => document.getElementById('note').dispatchEvent(new InputEvent('input')));
  let [label, ...more] = await on(tab, labels);
  check(label?.text === 'Living room' && label.lettered === true && more.length === 0, 'a tap beside it keeps one label');
  const wide = label.extent[0];

  await tab.click(520, 312);
  check((await until(tab, true))?.text === 'Living room', 'a tap on the label opens it with its text');
  await tab.type(' 2');
  await tab.click(800, 600);
  await until(tab, false);
  [label, ...more] = await on(tab, labels);
  check(label?.text === 'Living room 2' && label.lettered && more.length === 0, 'it says something else');
  check(label.extent[0] > wide, 'and its box grew with it');
  await on(tab, send, { do: 'undo' });
  check((await on(tab, labels))[0].text === 'Living room', 'one undo brings the first text back');

  // The model has no paper to print on, and says what to do; so a sheet is made.
  await on(tab, () => [...document.querySelectorAll('#file button')].find((b) => b.textContent === 'Export PDF').click());
  let told = '';
  for (let i = 0; i < 100 && !told.startsWith('No PDF'); i++) {
    await wait(20);
    told = await on(tab, () => document.querySelector('#toast, .toast')?.textContent ?? '');
  }
  check(/in the model.*on a sheet/.test(told), `a drawing in the model is not a page: ${told}`);
  await on(tab, send, { do: 'new_sheet', kind: 'paper', name: 'Sheet 1' });

  // What the keys hand the browser to save, in place of a download.
  await on(tab, send, { do: 'look', sheet: (await on(tab, () => window.pad.pad.chrome().sheet)), format: 'A4' });
  for (const [kind, starts] of [['svg', '<?xml'], ['pdf', '%PDF'], ['dxf', '0\nSECTION']]) {
    const text = await on(tab, async (kind) => {
      const file = new Promise((ok) => (HTMLAnchorElement.prototype.click = function () { ok([this.download, this.href]); }));
      [...document.querySelectorAll('#file button')].find((b) => b.textContent === `Export ${kind.toUpperCase()}`).click();
      const [name, href] = await file;
      return `${name} ${(await (await fetch(href)).text()).replace(/\r/g, '').replace(/^ +/gm, '')}`;
    }, kind);
    check(text.startsWith(`sheet.${kind} ${starts}`), `Export ${kind.toUpperCase()} saves the sheet: ${text.slice(0, 40)}`);
  }
} finally {
  await close();
}
