// A book that is opened shows its work (FH3): in 3D from its view called Home where it keeps one, else its sheet with
// all of it in the middle.

import { check } from './common.mjs';
import { on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
const last = () => JSON.parse(window.pad.pad.book()).sheets.findLast((s) => s.head.name === 'Yard').items.at(-1).meta.id;
const book = () => window.pad.pad.book();
const press = (panel, text) => [...document.querySelectorAll(`${panel} button`)].find((b) => b.textContent === text).click();
/** Pastes a book in the file window, as a person does. */
const pasted = (text) => {
  const { file } = window.pad.chrome;
  file.open || file.toggle();
  const clipboardData = new DataTransfer();
  clipboardData.setData('text', text);
  file.el.dispatchEvent(new ClipboardEvent('paste', { clipboardData, cancelable: true }));
};
/** Picks a file there: the picker is the browser's own, so the page is given what was chosen in it. */
const picked = (name, text) => {
  const { click } = HTMLInputElement.prototype;
  HTMLInputElement.prototype.click = function () {
    HTMLInputElement.prototype.click = click;
    const data = new DataTransfer();
    data.items.add(new File([text], name));
    this.files = data.files;
    this.onchange();
  };
  const { file } = window.pad.chrome;
  file.open || file.toggle();
  [...document.querySelectorAll('#file button')].find((b) => b.textContent === 'Open').click();
};
const asks = () => document.querySelector('#instead.on .title')?.textContent ?? null;
/** The question a book meets that would take the place of another, answered. */
const asked = async (tab, name, answer) => {
  await until(tab, asks, (a) => a === name, `open: ${name} asks before it takes the drawing's place`);
  await on(tab, press, '#instead.on', answer);
};
const paste = async (tab, text) => {
  await on(tab, pasted, text);
  await asked(tab, 'The pasted book', 'Open');
};
const mode = () => document.querySelector('#modes [aria-pressed=true]')?.textContent;
const kept = () => document.querySelector('.view-key')?.textContent;
const fresh = async () => {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  return tab;
};

try {
  const tab = await fresh();
  // A drawing with nothing on it is no loss.
  const site = (await on(tab, book)).replace('"name":"Top"', '"name":"Site"');
  await on(tab, picked, 'site.mies', site);
  await until(tab, book, (b) => b.includes('"Site"'), 'open: over an empty drawing a book opens at once');
  await on(tab, send, { do: 'new_figure', name: 'Yard' });
  await on(tab, call, 'rectangle', { corners: [[100000, 50000], [120000, 58000]] });
  await on(tab, call, 'extrude', { outline: await on(tab, last), depth: 3000, holes: [], name: 'Shed' });
  // Top shows the shed as soon as the module of the solids has come.
  const plain = await until(tab, book, (b) => b.includes('"seen/'), 'open: the shed stands on Top');
  const stand = { middle: [110000, 54000, 1500], turn: 240, tilt: 10, height: 20000, perspective: true };
  await on(tab, call, 'view', { kept: 'Home', stand });
  const home = await on(tab, book);

  // What is drawn is not lost by another book: undo would not bring it back (2026-12-24).
  const other = plain.replaceAll('Yard', 'Garden');
  for (const [name, bring] of [['garden.mies', () => on(tab, picked, 'garden.mies', other)], ['The pasted book', () => on(tab, pasted, other)]]) {
    await bring();
    await asked(tab, name, 'Cancel');
    check((await on(tab, asks)) === null && (await on(tab, book)) === home, `open: ${name}, and Cancel leaves the drawing as it was`);
  }
  await on(tab, picked, 'garden.mies', other);
  await asked(tab, 'garden.mies', 'Open');
  await until(tab, book, (b) => b.includes('Garden') && !b.includes('Yard'), 'open: a yes opens it');
  await paste(tab, plain);
  // The view is x, y and the rotation, then the zoom: the middle of the yard lands in the middle of the window.
  const middle = () => {
    const [a, b, c, d, e, f] = window.pad.pad.view();
    return [a * 110000 + c * 54000 + e, b * 110000 + d * 54000 + f].map(Math.round).join();
  };
  await until(tab, middle, (m) => m === '600,400', 'open: all of the sheet is in the middle');
  check((await on(tab, mode)) === '2D', 'open: a book with no Home opens in 2D');
  await paste(tab, home);
  await until(tab, mode, (m) => m === '3D', 'open: a book with a Home opens in 3D');
  await until(tab, kept, (k) => k === 'Home', 'open: and is seen from it');
  const stood = await on(tab, () => window.pad.solids.stands());
  check(Math.abs(stood.turn - 240) < 1e-6 && Math.abs(stood.height - 20000) < 1e-3, `open: where it was kept: ${JSON.stringify(stood)}`);
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(process.env.SHOT, Buffer.from(await tab.shot(), 'base64'));
} finally {
  await close();
}
