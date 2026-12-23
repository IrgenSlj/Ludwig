// The Ellipse and Smooth curve tools in a real browser (PLAN F3): both are picked by hand on the canvas, an ellipse from its
// centre or from an axis, and a smooth curve ends with Enter or closes on its first point.

import { writeFileSync } from 'node:fs';
import { on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const place = (x, y) => {
  const m = window.pad.pad.view();
  const r = document.getElementById('pad').getBoundingClientRect();
  return [r.left + m[0] * x + m[2] * y + m[4], r.top + m[1] * x + m[3] * y + m[5]];
};
/** How many ellipses and how many smooth curves are drawn: the one has a ratio, the other its inner points a and b. */
const drawn = () => {
  const kept = JSON.parse(window.pad.pad.book()).sheets.flatMap((s) => s.items).filter((i) => i.body.kind === 'path').map((i) => JSON.stringify(i.body));
  return [/"ratio":/, /"a":.*"b":/].map((r) => kept.filter((b) => r.test(b)).length).join(' ');
};

try {
  const tab = await browser.tab();
  await tab.size(1200, 900);
  await tab.open(url('ludwig'));
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Curves' });
  const pick = async (...at) => {
    for (const [x, y] of at) {
      await tab.click(...(await on(tab, place, x, y)));
      await new Promise((r) => setTimeout(r, 450));
    }
  };
  await on(tab, send, { do: 'home' });
  const [x0, y0, w] = await on(tab, () => {
    const m = window.pad.pad.view();
    return [(300 - m[4]) / m[0], (300 - m[5]) / m[3], 100 / m[0]];
  });
  const up = await on(tab, () => Math.sign(window.pad.pad.view()[3]));
  const p = (a, b) => [x0 + a * w, y0 + up * b * w];

  await on(tab, send, { do: 'pick', tool: 'ellipse' });
  await pick(p(1, 1), p(2, 1), p(1.2, 1.5));
  await until(tab, drawn, (n) => n === '1 0', 'curves: three picks make an ellipse from its centre');
  await on(tab, send, { do: 'cycle' });
  await pick(p(3, 1), p(5, 1), p(4, 1.6));
  await until(tab, drawn, (n) => n === '2 0', 'curves: Tab makes the next one from an axis');
  await on(tab, send, { do: 'pick', tool: 'smooth_curve' });
  await pick(p(0, 3), p(1, 2.4), p(2, 3.3), p(3, 2.6));
  await on(tab, send, { do: 'finish' });
  await until(tab, drawn, (n) => n === '2 1', 'curves: Enter ends a smooth curve');
  await pick(p(4, 3), p(5, 2.5), p(5.6, 3.5), p(4.4, 3.9), p(4, 3));
  await until(tab, drawn, (n) => n === '2 2', 'curves: its first point closes it');
  if (process.env.SHOT) writeFileSync(`${process.env.SHOT}-curves.png`, Buffer.from(await tab.shot(), 'base64'));
} finally {
  await close();
}
