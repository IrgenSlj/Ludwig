// Chalk (7.1): a stroke lies on the paper's grain as the hand draws it, stays as it was when the hand lifts, mixes with the one before it,
// and an undo takes it back. Without its module it is a plain line.

import { check } from './common.mjs';
import { drawn, on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
/** Of the px in a box of the window: how many a stick covers wholly, partly and not, and the mean of each colour. */
const seen = ([x, y, w, h]) => {
  const { canvas } = window.pad.painter;
  const k = canvas.width / canvas.clientWidth;
  const px = canvas.getContext('2d').getImageData(x * k, y * k, w * k, h * k).data;
  let [full, part, bare] = [0, 0, 0];
  const sum = [0, 0, 0];
  for (let i = 0; i < px.length; i += 4) {
    const dark = 250 - px[i + 2]; // the paper is white, and chalk's own red has hardly any blue
    if (dark > 120) full++;
    else if (dark > 25) part++;
    else bare++;
    for (let c = 0; c < 3; c++) sum[c] += px[i + c];
  }
  const n = px.length / 4;
  return { full: full / n, part: part / n, bare: bare / n, mean: sum.map((v) => Math.round(v / n)) };
};
/** The paint of all runs, by the places of their canvases; kept in the page as `window.was`. */
const keep = () => {
  const of = ({ now: { canvases } }) => [...canvases].map(([key, { g }]) => [key, g.getImageData(0, 0, 512, 512).data]).filter(([, px]) => px.some((v) => v));
  window.was = window.pad.painter.runs.laid.map((l) => new Map(of(l)));
};
/** Whether the paint is what was kept. The same canvas read twice can differ by one step of 255, as the browser moves it to the graphics chip. */
const kept = () => {
  const { laid } = window.pad.painter.runs;
  return laid.length === window.was.length && laid.every(({ now: { canvases } }, i) => {
    const was = window.was[i];
    return [...was.keys()].every((key) => canvases.has(key)) && [...canvases].every(([key, { g }]) => {
      const before = was.get(key);
      return g.getImageData(0, 0, 512, 512).data.every((v, k) => Math.abs(v - (before?.[k] ?? 0)) < 2);
    });
  });
};
const runs = () => window.pad.painter.runs.laid.map((l) => ({ parts: l.parts.length, canvases: l.now.canvases.size }));
/** Whether every run is in its picture as it is wanted. */
const done = () => window.pad.painter.runs.laid.every((l) => !l.next && !l.now.old.size && l.now.parts.length === l.parts.length);
const shot = async (tab, name) => process.env.SHOT && (await import('node:fs')).writeFileSync(`${process.env.SHOT}-sticks-${name}.png`, Buffer.from(await tab.shot(), 'base64'));
/** Along the first stroke, within it. */
const ALONG = [320, 294, 360, 12];

try {
  const tab = await browser.tab();
  await tab.still();
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'mode', mode: 'sketch' });
  await on(tab, send, { do: 'pick', tool: 'chalk' });
  const paper = await on(tab, seen, ALONG);
  await tab.drag([300, 300], [500, 300], [700, 300]);
  await drawn(tab);
  await until(tab, runs, (r) => r.length === 1 && r[0].parts === 1, 'sticks: one run of one stroke');
  const one = await on(tab, seen, ALONG);
  await on(tab, keep);
  await shot(tab, 'one');
  check(paper.bare === 1 && one.bare > 0.05 && one.part > 0.5, `sticks: chalk lies on the peaks and leaves hollows: ${JSON.stringify(one)}`);
  check(one.mean[0] > one.mean[2] + 12, `sticks: in its own red: ${one.mean}`);

  await tab.drag([300, 300], [500, 300], [700, 300]);
  await drawn(tab);
  const two = await on(tab, seen, ALONG);
  check(two.bare < one.bare * 0.9 && two.full > one.full, `sticks: a second pass fills more: ${JSON.stringify([one, two])}`);
  check(!(await on(tab, kept)), 'sticks: a second pass is seen');
  check((await on(tab, runs))[0].parts === 2, 'sticks: the two are one run');
  await on(tab, send, { do: 'undo' });
  await drawn(tab);
  check(await on(tab, kept), 'sticks: an undo takes the second pass back, and nothing else');

  // A pen line between two strokes ends the run: chalk drawn later lies over the ink.
  await on(tab, send, { do: 'pick', tool: 'marker' });
  await tab.drag([500, 200], [500, 400]);
  await on(tab, send, { do: 'pick', tool: 'chalk' });
  await tab.drag([300, 360], [700, 360]);
  await drawn(tab);
  check((await on(tab, runs)).map((r) => r.parts).join() === '1,1', `sticks: two runs: ${JSON.stringify(await on(tab, runs))}`);

  // What one sees is the same after the page is worked out anew, and at another zoom it is still there.
  await on(tab, keep);
  const begun = await on(tab, () => {
    const { painter } = window.pad;
    painter.runs.slice = 0; // a stroke a frame, as on a slow machine
    painter.runs.keep(new Set());
    painter.again();
    painter.frame();
    return painter.runs.laid.map((l) => l.now.old.size > 0);
  });
  check(begun.every(Boolean), `sticks: a frame does not wait for a run: ${begun}`);
  await until(tab, done, Boolean, 'sticks: the rest comes in the next frames');
  check(await on(tab, kept), 'sticks: made anew it is the same');
  await shot(tab, 'runs');
  const plotted = await on(tab, () => {
    const { painter } = window.pad;
    const was = painter.runs.laid.map((l) => l.id).join();
    const canvas = document.createElement('canvas');
    painter.plot(canvas, false, document.createElement('video'));
    const k = canvas.width / painter.canvas.clientWidth;
    const red = (c) => {
      const px = c.getContext('2d').getImageData(320 * k, 294 * k, 360 * k, 12 * k).data;
      let sum = 0;
      for (let i = 0; i < px.length; i += 4) sum += px[i] - px[i + 2];
      return (4 * sum) / px.length;
    };
    return { plot: red(canvas), page: red(painter.canvas), kept: was === painter.runs.laid.map((l) => l.id).join() };
  });
  check(plotted.page > 10 && Math.abs(plotted.plot - plotted.page) < 4 && plotted.kept, `sticks: a plot has the same paint and leaves the runs alone: ${JSON.stringify(plotted)}`);

  // A stroke further back goes: the old picture stays until the new one is there, and that is as if it had never been.
  for (const y of [500, 510, 520]) await tab.drag([300, y], [700, y]);
  await on(tab, send, { do: 'pick', tool: 'select' });
  await until(tab, done, Boolean, 'sticks: three more');
  await tab.click(500, 496);
  await until(tab, () => window.pad.pad.chrome().status.selected, (n) => n === 1, 'sticks: the first of the three is picked');
  await on(tab, send, { do: 'delete' });
  const waits = await until(tab, () => window.pad.painter.runs.laid.map((l) => [l.parts.length, l.now.parts.length]), (r) => r[1]?.[0] === 3, 'sticks: it is gone');
  await until(tab, done, Boolean, 'sticks: worked out again');
  check(waits[1][1] === 4, `sticks: meanwhile the old picture stays: ${JSON.stringify(waits)}`);
  await on(tab, keep);
  await on(tab, () => {
    const { painter } = window.pad;
    painter.runs.slice = Infinity;
    painter.runs.keep(new Set());
    painter.again();
    painter.frame();
  });
  check((await on(tab, runs)).map((r) => r.parts).join() === '1,3' && (await on(tab, kept)), 'sticks: one further back goes without a trace');

  // Without the module.
  await on(tab, async () => {
    (await import('./dry.js')).leavePaint();
    const { painter } = window.pad;
    painter.again();
    painter.frame();
  });
  const plain = await on(tab, seen, ALONG);
  await shot(tab, 'plain');
  check(plain.full > 0.8, `sticks: without its module a stroke is a plain line: ${JSON.stringify(plain)}`);
} finally {
  await close();
}
