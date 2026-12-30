// A roof by hand in the page (6.2): the outline and a gable by clicks on the drawing, Enter, and the kernel's body stands over it in 3D.

import { check } from './common.mjs';
import { on, ready, served, until, wait } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
const place = (x, y) => {
  const m = window.pad.pad.view();
  const r = document.getElementById('pad').getBoundingClientRect();
  return [r.left + m[0] * x + m[2] * y + m[4], r.top + m[1] * x + m[3] * y + m[5]];
};
const hint = () => document.querySelector('#hint span').textContent;
const facts = () => document.getElementById('solid-facts').textContent;
const how = () => JSON.stringify(JSON.parse(window.pad.pad.book()).parts.map((p) => p.def?.roof ?? p.roof ?? p));

try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.still();
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Roof' });
  // An L: 10 m by 8 m, its arms 4 m and 3 m wide.
  await on(tab, call, 'polyline', { refs: [[0, 0], [10000, 0], [10000, 3000], [4000, 3000], [4000, 8000], [0, 8000]], closed: true });
  await on(tab, send, { do: 'home' });
  await on(tab, send, { do: 'pick', tool: 'roof' });
  await until(tab, hint, (t) => t.includes('Pick the outline'), 'roof: it asks for the outline');
  const click = async (x, y) => {
    await tab.click(...(await on(tab, place, x, y)));
    await wait(350);
  };
  await click(5000, 0);
  await until(tab, hint, (t) => t.includes('Click a side'), 'roof: it asks for the sides');
  await click(10000, 1500);
  if (process.env.SHOTS) (await import('node:fs')).writeFileSync(`${process.env.SHOTS}/roof-2d.png`, Buffer.from(await tab.shot(), 'base64'));
  await tab.key('Enter');
  const made = await until(tab, how, (t) => t !== '[]', 'roof: Enter makes it');
  check(made.includes('"span":1,"slope":90') && made.includes('"slope":35'), `roof: one gable, the rest at 35 degrees: ${made}`);
  await on(tab, send, { do: 'mode', mode: '3d' });
  await until(tab, facts, (t) => t.includes('1 part · passed'), 'roof: the kernel makes a sound body');
  if (process.env.SHOTS) (await import('node:fs')).writeFileSync(`${process.env.SHOTS}/roof-3d.png`, Buffer.from(await tab.shot(), 'base64'));
} finally {
  await close();
}
