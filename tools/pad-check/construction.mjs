// Construction lines in a real browser (PLAN F1): two picks draw one from edge to edge at any zoom, Tab makes it start at its
// point, the plot leaves it out, and all of the sheet still fits the window.

import { writeFileSync } from 'node:fs';
import { check } from './common.mjs';
import { on, ready, served, until } from './page.mjs';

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
const frames = () => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
const lines = () => JSON.parse(window.pad.pad.book()).sheets.flatMap((s) => s.items)
  .filter((i) => i.body.kind === 'construction').map((i) => (i.body.both ? 'both' : 'one')).join(' ');
/** The rows of the canvas, of ten through its height, where some pixel by the upright through sheet x differs from its surroundings. */
const upright = (x) => {
  const c = document.getElementById('pad'), k = c.width / c.getBoundingClientRect().width;
  const m = window.pad.pad.view(), at = Math.round((m[0] * x + m[4]) * k);
  const d = c.getContext('2d').getImageData(at - 8, 0, 17, c.height).data, grey = (i) => d[i] + d[i + 1] + d[i + 2];
  let seen = 0;
  for (let band = 0; band < 10; band++) {
    const from = Math.floor((c.height * band) / 10), to = Math.floor((c.height * (band + 1)) / 10);
    let hit = 0;
    for (let y = from; y < to; y++) {
      const row = y * 17 * 4, mid = Math.min(...[7, 8, 9].map((i) => grey(row + i * 4)));
      if (grey(row) - mid > 60) hit++;
    }
    if (hit > (to - from) / 3) seen++;
  }
  return seen;
};
const shot = async (tab, name) => {
  if (process.env.SHOT) writeFileSync(`${process.env.SHOT}-${name}.png`, Buffer.from(await tab.shot(), 'base64'));
};

try {
  const tab = await browser.tab();
  await tab.size(1200, 900);
  await tab.open(url('ludwig'));
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Ground' });
  await on(tab, call, 'rectangle', { corners: [[0, 0], [4000, 3000]] });
  await on(tab, send, { do: 'home' });
  const home = await on(tab, () => [...window.pad.pad.view()]);

  await on(tab, send, { do: 'pick', tool: 'construction_line' });
  for (const [x, y] of [[1000, 1000], [1000, 2000]]) await tab.click(...(await on(tab, place, x, y)));
  await until(tab, lines, (l) => l === 'both', 'construction: two picks make a line both ways');
  await on(tab, send, { do: 'cycle' });
  for (const [x, y] of [[2500, 1500], [3200, 1500]]) await tab.click(...(await on(tab, place, x, y)));
  await until(tab, lines, (l) => l === 'both one', 'construction: Tab makes the next start at its point');
  await on(tab, send, { do: 'pick', tool: 'select' });
  await tab.click(600, 860);
  await on(tab, frames);
  check((await on(tab, upright, 1000)) >= 9, 'construction: it runs from edge to edge');
  await shot(tab, 'construction');

  await on(tab, send, { do: 'home' });
  const again = await on(tab, () => [...window.pad.pad.view()]);
  check(home.every((v, i) => Math.abs(v - again[i]) < 1e-6), 'construction: all of the sheet is what is drawn, not the line');
  // A thousand times closer it is still a line of one pixel where it belongs.
  const [px, py] = await on(tab, place, 1000, 1700);
  await on(tab, send, { do: 'pan_view', dx: 600 - px, dy: 450 - py });
  await on(tab, send, { do: 'zoom', k: 1000 });
  await on(tab, frames);
  const seen = await on(tab, upright, 1000);
  check(seen >= 9, `construction: close by too: ${seen} of 10`);
  await shot(tab, 'construction-close');
} finally {
  await close();
}
