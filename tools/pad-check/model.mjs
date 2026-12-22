// The modelling space and the pages apart, in a real browser (PLAN M1): a new Ludwig opens on the plan, its layers list
// the model and the sheets in two sections, and the pad keeps one list of paper and traces.

import { check } from './common.mjs';
import { on, ready, served, wait } from './page.mjs';

const { url, browser, close } = await served();
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const send = (cmd) => window.pad.send(cmd);
const press = (text) => [...document.querySelectorAll('#layers button')].find((b) => b.textContent === text).click();
const step = (name, title) => {
  const row = [...document.querySelectorAll('#layers .sheet')].find((r) => r.querySelector('.name').textContent === name);
  row.querySelector(`[title="${title}"]`).click();
};
/** Each list of the open panel with its heading, top row first. */
const lists = () => {
  if (!document.querySelector('#layers.on')) document.querySelector('#foot [title^=Layers]').click();
  return [...document.querySelectorAll('#layers .list')].map((l) => [l.ariaLabel, [...l.querySelectorAll('.name')].map((n) => n.textContent)]);
};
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
  await tab.open(url('ludwig'));
  await ready(tab);
  await expect(tab, [['Model', ['Plan']], ['Sheets', []]], 'a new Ludwig opens in the modelling space');
  // Mixed in the stack: Plan, a page, a figure, a page.
  await on(tab, press, 'New sheet');
  await expect(tab, [['Model', ['Plan']], ['Sheets', ['Sheet 1']]], 'a page goes to the sheets');
  await on(tab, press, 'New figure');
  await expect(tab, [['Model', ['Figure 2', 'Plan']], ['Sheets', ['Sheet 1']]], 'a figure to the model');
  await on(tab, press, 'New sheet');
  await expect(tab, [['Model', ['Figure 2', 'Plan']], ['Sheets', ['Sheet 2', 'Sheet 1']]], 'the last made on top');
  await on(tab, step, 'Plan', 'Up the stack');
  await expect(tab, [['Model', ['Plan', 'Figure 2']], ['Sheets', ['Sheet 2', 'Sheet 1']]], 'a step up passes the next of its section');
  await on(tab, step, 'Sheet 2', 'Down the stack');
  await expect(tab, [['Model', ['Plan', 'Figure 2']], ['Sheets', ['Sheet 1', 'Sheet 2']]], 'and so does a step down');
  // A trace lies with what it is laid over.
  await on(tab, send, { do: 'select', sheet: 'sheet-1' });
  await on(tab, press, 'New trace');
  await expect(tab, [['Model', ['Trace 1', 'Plan', 'Figure 2']], ['Sheets', ['Sheet 1', 'Sheet 2']]], 'a trace over the plan is in the model');

  const pad = await browser.tab();
  await pad.size(1200, 900);
  await pad.open(url('pad'));
  await ready(pad);
  await expect(pad, [[null, ['Sheet 1']]], 'the pad has sheets and traces in one list');
} finally {
  await close();
}
