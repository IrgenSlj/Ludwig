// Chalk (7.1): a stroke lies on the paper's grain as the hand draws it, stays as it was when the hand lifts, mixes with the one before it,
// and an undo takes it back. A saved page holds the very cells that the screen shows. Without its module it is a plain line.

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
/** The cells of a run on the screen against those of the picture in the sheet's SVG, each from where its paint begins: how many have
 * some, and by how much the two differ at most. And the PDF, as letters. */
const printed = async () => {
  const { Files } = await import('./wasm.js');
  const { pad, painter } = window.pad;
  const files = new Files(new URL('./files.wasm', location.href));
  const [svg, pdf] = await Promise.all(['svg', 'pdf'].map((kind) => files.write(kind, pad.chrome().sheet, pad.book()).then((w) => w.bytes.slice())));
  const images = [...new DOMParser().parseFromString(new TextDecoder().decode(svg), 'image/svg+xml').querySelectorAll('image')];
  const inked = (c) => {
    const g = c.getContext('2d');
    const { data } = g.getImageData(0, 0, c.width, c.height);
    let [l, r, t, b] = [c.width, -1, c.height, -1];
    for (let i = 3; i < data.length; i += 4) {
      if (!data[i]) continue;
      const [x, y] = [(i >> 2) % c.width, Math.floor((i >> 2) / c.width)];
      (l = Math.min(l, x)), (r = Math.max(r, x)), (t = Math.min(t, y)), (b = Math.max(b, y));
    }
    return { w: r - l + 1, h: b - t + 1, px: g.getImageData(l, t, r - l + 1, b - t + 1).data };
  };
  const shown = painter.runs.laid.map(({ now: { canvases } }) => {
    const all = [...canvases.values()];
    const [i0, j1] = [Math.min(...all.map((c) => c.i)), Math.max(...all.map((c) => c.j))];
    const c = new OffscreenCanvas((Math.max(...all.map((a) => a.i)) - i0 + 1) * 512, (j1 - Math.min(...all.map((a) => a.j)) + 1) * 512);
    const g = c.getContext('2d');
    for (const { i, j, g: { canvas } } of all) g.setTransform(1, 0, 0, -1, (i - i0) * 512, (j1 - j + 1) * 512), g.drawImage(canvas, 0, 0);
    return inked(c);
  });
  const runs = [];
  for (const [k, image] of images.entries()) {
    const picture = new Image();
    picture.src = image.getAttribute('href');
    await picture.decode();
    const c = new OffscreenCanvas(picture.width, picture.height);
    c.getContext('2d').drawImage(picture, 0, 0);
    const [a, b] = [inked(c), shown[k]];
    let [some, off] = [0, a.w === b?.w && a.h === b.h ? 0 : 999];
    if (!off) {
      // Each colour by how much it covers, as a canvas keeps it.
      for (let i = 0; i < a.px.length; i += 4) {
        some += a.px[i + 3] > 0;
        off = Math.max(off, Math.abs(a.px[i + 3] - b.px[i + 3]));
        for (let n = 0; n < 3; n++) off = Math.max(off, Math.abs(a.px[i + n] * a.px[i + 3] - b.px[i + n] * b.px[i + 3]) / 255);
      }
    }
    runs.push({ some, off });
  }
  return { shown: shown.length, runs, pdf: btoa(Array.from(pdf, (b) => String.fromCharCode(b)).join('')) };
};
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
  await drawn(tab); // without a graphics card nothing is on the canvas yet
  const paper = await on(tab, seen, ALONG);
  await tab.drag([300, 300], [500, 300], [700, 300]);
  await drawn(tab);
  await until(tab, runs, (r) => r.length === 1 && r[0].parts === 1, 'sticks: one run of one stroke');
  const one = await on(tab, seen, ALONG);
  await on(tab, keep);
  await shot(tab, 'one');
  check(paper.bare === 1 && one.bare > 0.05 && one.part > 0.5, `sticks: chalk lies on the peaks and leaves hollows: ${JSON.stringify([paper, one])}`);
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

  // A sheet of each stick, and its print.
  await on(tab, send, { do: 'new_sheet', kind: 'paper', name: 'Sticks' });
  await on(tab, send, { do: 'look', sheet: await on(tab, () => window.pad.pad.chrome().sheet), format: 'A4' });
  await on(tab, () => window.pad.painter.again());
  for (const [i, tool] of ['chalk', 'pastel', 'charcoal'].entries()) {
    await on(tab, send, { do: 'pick', tool });
    for (const y of [300, 308]) await tab.drag([480, y + 60 * i], [600, y + 60 * i + 12], [720, y + 60 * i]);
  }
  await drawn(tab);
  await until(tab, done, Boolean, 'sticks: a sheet of the three');
  await shot(tab, 'kinds');
  const print = await on(tab, printed);
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(`${process.env.SHOT}-sticks.pdf`, Buffer.from(print.pdf, 'base64'));
  check(print.shown === 1 && print.runs.length === 1 && print.runs[0].some > 10_000 && print.runs[0].off < 3, `sticks: a saved page has the cells of the screen: ${JSON.stringify(print.runs)}`);

  // The eraser rubs all three, and what lies under ink too: a trace stays, a print shows the same, and an undo brings all back.
  await on(tab, send, { do: 'pick', tool: 'marker' });
  await tab.drag([700, 280], [700, 460]);
  await on(tab, send, { do: 'pick', tool: 'pastel' });
  await tab.drag([480, 480], [720, 480]);
  await drawn(tab);
  await until(tab, done, Boolean, 'sticks: pastel after ink');
  await on(tab, keep);
  const sum = ({ mean }) => mean[0] + mean[1] + mean[2];
  // Where the chalk lies thickest, as how far its strokes sag depends on how quick the hand is, and in the middle of the pastel.
  const chalk = [];
  for (let y = 298; y <= 322; y += 4) chalk.push({ box: [590, y, 20, 8], seen: await on(tab, seen, [590, y, 20, 8]) });
  const thick = chalk.reduce((a, b) => (sum(b.seen) < sum(a.seen) ? b : a));
  const under = [thick.box, [590, 476, 20, 8]];
  const was = [thick.seen, await on(tab, seen, under[1])];
  await on(tab, send, { do: 'pick', tool: 'circle_eraser' });
  for (let i = 0; i < 2; i++) await tab.drag([600, 290], [600, 390], [600, 490]);
  await tab.click(900, 700); // away from the paint, as its block shows where the hand is
  await drawn(tab);
  await until(tab, done, Boolean, 'sticks: rubbed');
  await shot(tab, 'rubbed');
  const rubbed = [await on(tab, seen, under[0]), await on(tab, seen, under[1])];
  const bare = sum(await on(tab, seen, [590, 400, 20, 8])); // between pastel and charcoal
  const dark = (r) => bare - sum(r);
  if (process.env.SHOT) console.log(thick.box, was.map(dark), rubbed.map(dark));
  check(rubbed.every((r, i) => dark(r) > 2 && dark(r) * 2.5 < dark(was[i])), `sticks: the eraser rubs the paint away but for a trace, before and after the ink: ${JSON.stringify([bare, was, rubbed])}`);
  check((await on(tab, runs)).map((r) => r.parts).join() === '8,3', `sticks: each run has the rubber's two strokes: ${JSON.stringify(await on(tab, runs))}`);
  const again = await on(tab, printed);
  check(again.runs.length === 2 && again.runs.every((r) => r.off < 3), `sticks: a saved page is rubbed too: ${JSON.stringify(again.runs)}`);
  for (let i = 0; i < 2; i++) { // each in a frame of its own, as a hand does it
    await on(tab, send, { do: 'undo' });
    await drawn(tab);
    await until(tab, done, Boolean, 'sticks: back');
  }
  check(await on(tab, kept), 'sticks: undo brings the paint back');
  await on(tab, send, { do: 'pick', tool: 'select' });

  // Without the module.
  await on(tab, async () => {
    (await import('./dry.js')).leavePaint();
    const { painter } = window.pad;
    painter.again();
    painter.frame();
  });
  const plain = await on(tab, seen, [500, 303, 40, 8]);
  await shot(tab, 'plain');
  check(plain.full > 0.8, `sticks: without its module a stroke is a plain line: ${JSON.stringify(plain)}`);
} finally {
  await close();
}
