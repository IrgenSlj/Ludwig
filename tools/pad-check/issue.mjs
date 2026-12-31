// Pages issued together from the file window, in a real browser (5.2): it waits for the 3D module, hands on one file with a
// PDF of each page and the receipt, and shows what is not as the model has it before any of it goes out.

import { writeFileSync } from 'node:fs';
import { check } from './common.mjs';
import { handed, on, ready, served, until, wait } from './page.mjs';

// The 3D module comes late, as over a slow line, and in the second window not at all.
let gone = false;
const { url, browser, asked, close } = await served(async (name, _, answer) => {
  if (name !== 'solid.wasm') return false;
  if (gone) return answer.writeHead(503).end(), true;
  await wait(1200);
  return false;
});
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
const book = () => JSON.parse(window.pad.pad.book());
const sheet = (name) => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === name)?.head.meta.id;
const drawn = (name) => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === name)?.items.filter((i) => !i.meta.deleted).length ?? 0;
/** What the window lists as not as the model has it. */
const differs = () => [...document.querySelectorAll('#file .differs li')].map((li) => li.textContent).join('; ');
/** Whether the last button of the question lies open in the window, not under its edge. */
const reached = () => {
  const button = [...document.querySelectorAll('#file button')].find((b) => b.textContent === 'Issue it as it is');
  const { x, y, width, height } = button.getBoundingClientRect();
  return document.elementFromPoint(x + width / 2, y + height - 2) === button;
};
const press = (text) => [...document.querySelectorAll('#file button')].find((b) => b.textContent === text).click();
const receipt = (text) => JSON.parse(text.slice(text.indexOf('{"kind":"ludwig-issue"'), text.indexOf('PK', text.indexOf('{"kind":"ludwig-issue"'))));
const shot = async (tab, name) => {
  if (process.env.SHOT) writeFileSync(`${process.env.SHOT}-${name}.png`, Buffer.from(await tab.shot(), 'base64'));
};

try {
  const tab = await browser.tab();
  await tab.size(1200, 900);
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Shop' });
  for (const corners of [[[0, 0], [4000, 200]], [[1000, -50], [1900, 250]]]) await on(tab, call, 'rectangle', { corners });
  const [wall, door] = (await on(tab, book)).sheets.find((s) => s.head.name === 'Shop').items.map((i) => i.meta.id);
  await on(tab, call, 'extrude', { outline: wall, depth: 2700, holes: [], name: 'Wall' });
  await on(tab, call, 'extrude', { outline: door, depth: 2100, holes: [], name: 'Door' });
  const [part, hole] = (await on(tab, book)).parts.map((p) => p.meta.id);
  await on(tab, call, 'subtract', { part, with: [hole] });
  await on(tab, call, 'floor_plan', { level: 1000, name: 'Ground floor' });
  await until(tab, drawn, (n) => n > 0, 'issue: the plan is cut', 'Ground floor');
  const figure = await on(tab, sheet, 'Ground floor');
  await on(tab, send, { do: 'new_sheet', kind: 'paper', name: 'Plan' });
  await on(tab, send, { do: 'look', sheet: await on(tab, sheet, 'Plan'), format: 'A3' });
  await on(tab, call, 'place_view', { figure, scale: 50, middle: [200, 150] });
  await wait(900); // the book is kept 400 ms after a change

  // Opened again, the 3D module is still on its way when the set is asked for: it waits, and all is as the model has it.
  await tab.open(url());
  await ready(tab);
  const whole = await handed(tab, 'Issue');
  check(whole.startsWith('sketch issue.zip PK'), `issue: one file: ${whole.slice(0, 60)}`);
  const said = receipt(whole);
  check(said.whole && !said.not_as_the_model.length && said.files.map((f) => f.file).join() === '01-Plan.pdf', `issue: the receipt: ${JSON.stringify(said).slice(0, 300)}`);
  check(said.solids.find((s) => s.name === 'Wall')?.volume === 1782000000, `issue: the wall's volume: ${JSON.stringify(said.solids)}`);
  check(whole.includes('%PDF-') && !(await on(tab, differs)), 'issue: the page is in it, and nothing was asked');
  check(receipt(await handed(tab, 'Issue')).revision === said.revision, 'issue: the same drawing has the same revision');

  // Without the module nothing says how the solids are now: that is shown, and only a choice lets the set out.
  gone = true;
  await tab.open(url());
  await ready(tab);
  await on(tab, () => {
    window.out = [];
    HTMLAnchorElement.prototype.click = function () { window.out.push([this.download, this.href]); };
    const { file } = window.pad.chrome;
    file.toggle();
    file.out();
    [...file.el.querySelectorAll('button')].find((b) => b.querySelector('b')?.textContent === 'Issue').click();
  });
  await on(tab, press, 'Issue all papers');
  await until(tab, differs, (s) => s.includes('the solids are not ready'), 'issue: the window says that the solids are not ready');
  await until(tab, reached, Boolean, 'issue: the choice can be reached');
  await shot(tab, 'differs');
  check((await on(tab, () => window.out.length)) === 0, 'issue: nothing went out');
  await on(tab, press, 'Cancel');
  check(!(await on(tab, differs)) && (await on(tab, () => window.out.length)) === 0, 'issue: Cancel leaves it at that');
  await on(tab, press, 'Export');
  await until(tab, differs, Boolean, 'issue: Export asks for the set again');
  await on(tab, press, 'Issue it as it is');
  const partial = await until(tab, () => window.out.length, (n) => n === 1, 'issue: chosen, it goes out').then(() =>
    on(tab, async () => (await fetch(window.out[0][1])).text()));
  const told = receipt(partial);
  check(!told.whole && told.not_as_the_model.join().includes('the solids are not ready'), `issue: and its receipt says so: ${JSON.stringify(told.not_as_the_model)}`);

  // Asked again with the list still open, once the solids are there: the set goes out whole, and the list goes.
  await on(tab, press, 'Export');
  await until(tab, differs, Boolean, 'issue: the list is there again');
  gone = false;
  await on(tab, press, 'Export');
  await until(tab, () => window.out.length, (n) => n === 2, 'issue: with the solids it goes out');
  check(receipt(await on(tab, async () => (await fetch(window.out[1][1])).text())).whole, 'issue: and it is whole');
  check(!(await on(tab, differs)), 'issue: the list of before is gone');
  check(asked.includes('files.wasm'), 'issue: the files module came when it was used');
} finally {
  await close();
}
