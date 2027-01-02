// A site by hand in the page (4.16): an outline, places with heights and Enter make ground; Tab makes water of another outline; both stand in 3D.

import { check } from './common.mjs';
import { hands, on, ready, served, until, wait } from './page.mjs';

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
const book = () => JSON.stringify(JSON.parse(window.pad.pad.book()).parts);

try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.still();
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Site' });
  // A plot of 10 m by 8 m, and a pond beside it.
  await on(tab, call, 'polyline', { refs: [[0, 0], [10000, 0], [10000, 8000], [0, 8000]], closed: true });
  await on(tab, call, 'polyline', { refs: [[12000, 0], [15000, 0], [15000, 3000], [12000, 3000]], closed: true });
  await on(tab, send, { do: 'home' });
  const click = async (x, y) => {
    await tab.click(...(await on(tab, place, x, y)));
    await wait(350);
  };
  await on(tab, send, { do: 'pick', tool: 'site' });
  await until(tab, hint, (t) => t.includes('outline of the ground'), 'site: it asks for the outline');
  await click(5000, 0);
  await until(tab, hint, (t) => t.includes('Click a place'), 'site: it asks for the places');
  await click(0, 0);
  await click(10000, 8000);
  await on(tab, send, { do: 'typed', text: '1500' });
  if (process.env.SHOTS) (await import('node:fs')).writeFileSync(`${process.env.SHOTS}/site-2d.png`, Buffer.from(await tab.shot(), 'base64'));
  await tab.key('Enter');
  const made = await until(tab, book, (t) => t.includes('"ground"'), 'site: Enter makes ground');
  check(made.includes('1500'), `site: the typed height is kept: ${made}`);
  await on(tab, send, { do: 'pick', tool: 'site' });
  await tab.key('Tab');
  await until(tab, hint, (t) => t.includes('outline of the water'), 'site: Tab turns to water');
  await click(13500, 0);
  await tab.key('Enter');
  await until(tab, book, (t) => t.includes('"water"'), 'site: Enter makes water');
  await hands(tab, '3d');
  await until(tab, facts, (t) => t.includes('2 parts · all passed'), 'site: the kernel makes two sound bodies');
  if (process.env.SHOTS) (await import('node:fs')).writeFileSync(`${process.env.SHOTS}/site-3d.png`, Buffer.from(await tab.shot(), 'base64'));
} finally {
  await close();
}
