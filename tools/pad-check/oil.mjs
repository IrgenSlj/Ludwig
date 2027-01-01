// Oil and acrylic (7.5, A13): blue oil drawn through yellow oil is green there, acrylic covers, and an undo leaves the yellow as it was.

import { check } from './common.mjs';
import { drawn, on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
/** All the paint, as a number. */
const paint = () => {
  let n = 0;
  for (const { now } of window.pad.painter.runs.laid) {
    for (const { g } of now.canvases.values()) g.getImageData(0, 0, 512, 512).data.forEach((v, i) => (n += v * (1 + (i % 251))));
  }
  return n;
};
/** Which share of the px about a place is green. */
const about = ([x, y, far]) => {
  const { canvas } = window.pad.painter, k = canvas.width / canvas.clientWidth;
  const px = canvas.getContext('2d').getImageData((x - far) * k, (y - far) * k, 2 * far * k, 2 * far * k).data;
  let [green, all] = [0, 0];
  for (let i = 0; i < px.length; i += 4) {
    const [r, g, b] = px.subarray(i, i + 3);
    all++, (green += g > r + 20 && g > b + 10);
  }
  return green / all;
};
/** The paint once it stands still: a stroke is kept a moment after the hand has lifted, its points rounded. */
const settled = async (tab) => {
  for (let was = NaN; ; ) {
    const now = await on(tab, paint);
    if (now === was) return now;
    was = now;
    await new Promise((r) => setTimeout(r, 200));
  }
};
const shot = async (tab, name) => process.env.SHOT && (await import('node:fs')).writeFileSync(`${process.env.SHOT}-oil-${name}.png`, Buffer.from(await tab.shot(), 'base64'));

try {
  const tab = await browser.tab();
  await tab.size(1280, 800);
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'mode', mode: 'sketch' });
  const seen = {};
  for (const [tool, y] of [['oil', 240], ['acrylic', 560]]) {
    await on(tab, send, { do: 'pick', tool });
    await on(tab, send, { do: 'style', colour: '#f6d628' });
    await tab.drag([300, y], [450, y + 4], [620, y]);
    await on(tab, send, { do: 'style', colour: '#2878c8' });
    await drawn(tab);
    const bare = await settled(tab);
    await tab.drag([460, y - 90], [462, y], [460, y + 90]);
    await drawn(tab);
    seen[tool] = await on(tab, about, [460, y + 2, 8]);
    await shot(tab, tool);
    await on(tab, send, { do: 'undo' });
    await until(tab, paint, (n) => n === bare, `oil: an undo leaves the ${tool} under it as it was, ${bare}`);
    await on(tab, send, { do: 'redo' });
    await drawn(tab);
  }
  check(seen.oil > 0.5 && seen.acrylic < 0.1, `oil: blue through yellow is green, and acrylic covers: ${seen.oil.toFixed(2)}, ${seen.acrylic.toFixed(2)}`);
} finally {
  await close();
}
