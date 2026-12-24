// A book that is opened shows its work (PLAN FH3): in 3D from its view called Home where it keeps one, else its sheet with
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
/** Opens a book the way a person pastes one in the File menu. */
const paste = (text) => {
  document.querySelector('#file textarea').value = text;
  [...document.querySelectorAll('#file button')].find((b) => b.textContent === 'Load pasted').click();
};
const mode = () => document.querySelector('#modes [aria-pressed=true]')?.textContent;
const kept = () => document.querySelector('.view-key')?.textContent;
const fresh = async () => {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.open(url('ludwig'));
  await ready(tab);
  return tab;
};

try {
  const tab = await fresh();
  await on(tab, send, { do: 'new_figure', name: 'Yard' });
  await on(tab, call, 'rectangle', { corners: [[100000, 50000], [120000, 58000]] });
  await on(tab, call, 'extrude', { outline: await on(tab, last), depth: 3000, holes: [], name: 'Shed' });
  const plain = await on(tab, book);
  const stand = { middle: [110000, 54000, 1500], turn: 240, tilt: 10, height: 20000, perspective: true };
  await on(tab, call, 'view', { kept: 'Home', stand });
  const home = await on(tab, book);

  await on(tab, paste, plain);
  // The view is x, y and the rotation, then the zoom: the middle of the yard lands in the middle of the window.
  const middle = () => {
    const [a, b, c, d, e, f] = window.pad.pad.view();
    return [a * 110000 + c * 54000 + e, b * 110000 + d * 54000 + f].map(Math.round).join();
  };
  await until(tab, middle, (m) => m === '600,400', 'open: all of the sheet is in the middle');
  check((await on(tab, mode)) === '2D', 'open: a book with no Home opens in 2D');
  await on(tab, paste, home);
  await until(tab, mode, (m) => m === '3D', 'open: a book with a Home opens in 3D');
  await until(tab, kept, (k) => k === 'Home', 'open: and is seen from it');
  const stood = await on(tab, () => window.pad.solids.stands());
  check(Math.abs(stood.turn - 240) < 1e-6 && Math.abs(stood.height - 20000) < 1e-3, `open: where it was kept: ${JSON.stringify(stood)}`);
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(process.env.SHOT, Buffer.from(await tab.shot(), 'base64'));
} finally {
  await close();
}
