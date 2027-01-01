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
const shot = async (tab, name) => process.env.SHOT && (await import('node:fs')).writeFileSync(`${process.env.SHOT}-spray-${name}.png`, Buffer.from(await tab.shot(), 'base64'));

try {
  const tab = await browser.tab();
  await tab.size(1280, 800);
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'mode', mode: 'sketch' });
  await on(tab, send, { do: 'pick', tool: 'spray' });
  await tab.drag([240, 200], [420, 190], [600, 200]);
  await drawn(tab);
  const line = await on(tab, cells);
  await tab.click(800, 250, 400);
  await drawn(tab);
  const short = await on(tab, cells);
  await on(tab, send, { do: 'undo' });
  await until(tab, cells, (c) => c.sum === line.sum, 'spray: an undo takes it back');
  await tab.click(800, 250, 4000);
  await drawn(tab);
  const long = await on(tab, cells);
  check(line.sum > 0 && long.sum - line.sum > 2 * (short.sum - line.sum), `spray: a hand that rests goes on: ${[line, short, long].map((c) => c.sum)}`);
  check(long.low > short.low + 30, `spray: where too much came it runs down: to ${short.low}, and to ${long.low}`);
  await shot(tab, 'all');
  await on(tab, send, { do: 'pick', tool: 'eraser' });
  await tab.drag([770, 244], [830, 250], [770, 256], [830, 244]);
  await until(tab, cells, (c) => c.sum < long.sum * 0.9, 'spray: the eraser rubs it off');
} finally {
  await close();
}
