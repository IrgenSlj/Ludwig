// The spray can (7.2, A9): it sprays for as long as it is pressed, also where the hand rests, runs down where too much came, and the eraser takes it.

import { check } from './common.mjs';
import { drawn, on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
/** The paint of all runs, and how far down the window it comes, in px. */
const cells = () => {
  const { painter } = window.pad;
  let [sum, low] = [0, 0];
  for (const { now } of painter.runs.laid) {
    for (const { g } of now.canvases.values()) g.getImageData(0, 0, 512, 512).data.forEach((v, i) => i % 4 === 3 && (sum += v));
  }
  const { canvas } = painter, k = canvas.width / canvas.clientWidth;
  const px = canvas.getContext('2d').getImageData(740 * k, 0, 120 * k, canvas.height).data, wide = Math.round(120 * k);
  px.forEach((v, i) => i % 4 === 1 && px[i - 1] - v > 60 && (low = Math.floor(i / 4 / wide / k)));
  return { sum, low };
};
/** A pen's press for so many ms, held over to the right by 65 degrees. */
const askew = async (x, y, ms) => {
  const el = window.pad.painter.canvas;
  const at = { clientX: x, clientY: y, pointerId: 7, pointerType: 'pen', pressure: 0.5, bubbles: true, altitudeAngle: (25 * Math.PI) / 180, azimuthAngle: 0 };
  el.dispatchEvent(new PointerEvent('pointerdown', { ...at, buttons: 1 }));
  await new Promise((r) => setTimeout(r, ms));
  el.dispatchEvent(new PointerEvent('pointerup', at));
};
/** How much paint is left and right of a place on the window, within so many px. */
const sides = ([x, y, far]) => {
  const { canvas } = window.pad.painter, k = canvas.width / canvas.clientWidth, g = canvas.getContext('2d');
  const sum = (from) => g.getImageData(from * k, (y - far) * k, far * k, 2 * far * k).data.reduce((n, v, i, px) => (i % 4 === 1 ? n + Math.max(0, px[i - 1] - v) : n), 0);
  return [sum(x - far), sum(x)];
};
const shot = async (tab, name) => process.env.SHOT && (await import('node:fs')).writeFileSync(`${process.env.SHOT}-spray-${name}.png`, Buffer.from(await tab.shot(), 'base64'));

try {
  const tab = await browser.tab();
  await tab.size(1280, 800);
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'mode', mode: 'sketch' });
  await on(tab, send, { do: 'pick', tool: 'spray' });
  await tab.drag([240, 200], [420, 190], [600, 200]);
  // The paint module comes after the first stroke, late on a slow computer.
  await until(tab, cells, (c) => c.sum > 0, 'spray: the first line is there');
  await drawn(tab);
  const line = await on(tab, cells);
  await tab.click(800, 250, 400);
  await drawn(tab);
  const short = await on(tab, cells);
  await on(tab, send, { do: 'undo' });
  await drawn(tab);
  await until(tab, cells, (c) => c.sum === line.sum, 'spray: an undo takes it back');
  await tab.click(800, 250, 4000);
  await drawn(tab);
  const long = await on(tab, cells);
  check(line.sum > 0 && long.sum - line.sum > 2 * (short.sum - line.sum), `spray: a hand that rests goes on: ${[line, short, long].map((c) => c.sum)}`);
  check(long.low > short.low + 30, `spray: where too much came it runs down: to ${short.low}, and to ${long.low}`);
  // A pen held over to the right sprays to the left.
  const spot = [420, 500, 60];
  const bare = await on(tab, sides, spot);
  await on(tab, askew, 420, 500, 600);
  await drawn(tab);
  const [left, right] = (await on(tab, sides, spot)).map((v, i) => v - bare[i]);
  check(left > 1.2 * right && right > 0, `spray: held over to the right it sprays farther to the left: ${[left, right]}`);
  await shot(tab, 'all');
  // A stencil drawn round a square, sprayed across and taken off: paint up to its edge, none beyond.
  await on(tab, send, { do: 'pick', tool: 'stencil' });
  await tab.drag([960, 480], [1060, 480], [1060, 580], [960, 580], [960, 484]);
  await drawn(tab);
  await on(tab, send, { do: 'pick', tool: 'spray' });
  await tab.drag([920, 530], [1100, 530], [920, 534], [1100, 530]);
  await drawn(tab);
  await shot(tab, 'card');
  await on(tab, send, { do: 'pick', tool: 'stencil' });
  await tab.click(1010, 530);
  await until(tab, sides, (s) => s[1] > 2000 && s[0] < s[1] / 100, 'spray: a stencil leaves a clean edge', [956, 530, 30]);
  await shot(tab, 'stencil');
  // The line, where it was rubbed: the slower the computer, the longer a hand rests, and the more paint lies on all the sheet.
  const rubbed = [420, 190, 20];
  const [before] = await on(tab, sides, rubbed);
  await on(tab, send, { do: 'pick', tool: 'eraser' });
  await tab.drag([390, 184], [450, 190], [390, 196], [450, 184]);
  await tab.click(1100, 700); // away from the paint, as its block shows where the hand is
  await until(tab, sides, ([now]) => now < before * 0.8, `spray: the eraser rubs it off, from ${before}`, rubbed);
} finally {
  await close();
}
