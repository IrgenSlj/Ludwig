// Washes (7.4): a brush of ink or coffee leaves water that runs together and dries with a dark rim, by the clock, while the hand goes on. An undo
// takes a wash back, a saved page holds the same paint, and the page is not kept from its work.

import { check } from './common.mjs';
import { drawn, on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
/** How dark the paper is, 0 to 255, along a line of the window: the mean of 9 px across it, at each px. */
const across = ([x, y, h]) => {
  const { canvas } = window.pad.painter;
  const k = canvas.width / canvas.clientWidth;
  const [w, n] = [Math.round(9 * k), Math.round(h * k)];
  const px = canvas.getContext('2d').getImageData(x * k, y * k, w, n).data;
  return Array.from({ length: n }, (_, j) => {
    let sum = 0;
    for (let i = 0; i < w; i++) sum += 255 - px[(j * w + i) * 4 + 1];
    return sum / w;
  });
};
const water = () => window.pad.painter.runs.laid.map((l) => ({ parts: l.parts.length, wet: l.now.wet, shown: l.now.shown.size, old: l.now.old.size }));
const dry = (all) => all.length > 0 && all.every((l) => !l.wet && !l.old && l.shown === l.parts);
/** The cells of all runs, of which a wash's paint is made. */
const cells = () => {
  let sum = 0;
  for (const { now } of window.pad.painter.runs.laid) {
    for (const { g } of now.canvases.values()) g.getImageData(0, 0, 512, 512).data.forEach((v, i) => i % 4 === 3 && (sum += v));
  }
  return sum;
};
/** The longest time between two of 90 frames; `again`: the page draws each anew, as it does while water dries. */
const pace = (again) => new Promise((done) => {
  let [last, most, n] = [performance.now(), 0, 0];
  const next = () => {
    const now = performance.now();
    most = Math.max(most, now - last), last = now, n++;
    if (again) window.pad.painter.again(), window.pad.painter.frame();
    if (n < 90) requestAnimationFrame(next);
    else done(Math.round(most));
  };
  requestAnimationFrame(next);
});
const shot = async (tab, name) => process.env.SHOT && (await import('node:fs')).writeFileSync(`${process.env.SHOT}-washes-${name}.png`, Buffer.from(await tab.shot(), 'base64'));

try {
  const tab = await browser.tab();
  await tab.still();
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'mode', mode: 'sketch' });
  await on(tab, send, { do: 'pick', tool: 'ink_wash' });
  await drawn(tab); // without a graphics card nothing is on the canvas yet
  const paper = (await on(tab, across, [500, 380, 1]))[0];
  await tab.drag([300, 300], [500, 300], [700, 300]);
  await drawn(tab);
  const first = await until(tab, water, (w) => w.length === 1 && w[0].shown === 1, 'washes: the stroke shows as water');
  check(first[0].wet, 'washes: it is wet when the hand lifts');
  await shot(tab, 'wet');
  const most = await on(tab, pace, false);
  await until(tab, water, dry, 'washes: it dries by itself');
  const still = await on(tab, pace, true);
  // Without a graphics card a frame alone takes up to 300 ms: there the water may not make it three times as long.
  check(most < Math.max(120, 3 * still), `washes: the page goes on while it dries: ${most} ms between two frames, ${still} without water`);
  await shot(tab, 'dry');
  const line = (await on(tab, across, [500, 250, 100])).map((v) => v - paper);
  const inked = line.map((v, i) => (v > 12 ? i : -1)).filter((i) => i >= 0);
  const [low, high] = [inked[0], inked.at(-1)], wide = high - low;
  const mean = (from, to) => line.slice(from, to).reduce((a, b) => a + b, 0) / (to - from);
  const middle = mean(low + Math.round(wide * 0.35), low + Math.round(wide * 0.65));
  const rims = [Math.max(...line.slice(low, low + wide / 4)), Math.max(...line.slice(high - wide / 4, high + 1))];
  check(rims.every((v) => v > middle * 1.15), `washes: both rims are darker than the middle: ${rims.map(Math.round)} about ${Math.round(middle)}`);

  // Another wash beside it, and back; from here all is dry at once.
  await on(tab, () => void (window.pad.painter.runs.dries = false));
  const one = await on(tab, cells);
  await on(tab, send, { do: 'pick', tool: 'coffee' });
  await tab.drag([300, 330], [500, 330], [700, 330]);
  await until(tab, water, (w) => w.length === 1 && w[0].parts === 2 && dry(w), 'washes: the two are one run of water');
  await shot(tab, 'two');
  const two = await on(tab, cells);
  check(two > one * 1.4, `washes: the second adds its paint: ${[one, two]}`);
  await on(tab, send, { do: 'undo' });
  await until(tab, water, (w) => w.length === 1 && w[0].parts === 1 && dry(w), 'washes: an undo takes it back');
  await drawn(tab);
  const back = await on(tab, cells);
  check(Math.abs(back - one) < one * 0.002, `washes: and leaves the first as it was: ${[one, back]}`);

  // Worked out anew it is the same.
  await on(tab, () => {
    const { painter } = window.pad;
    painter.runs.keep(new Set());
    painter.again();
    painter.frame();
  });
  await until(tab, water, dry, 'washes: it is played again from the book');
  const anew = await on(tab, cells);
  check(Math.abs(anew - one) < one * 0.002, `washes: and is the same: ${[one, anew]}`);
} finally {
  await close();
}
