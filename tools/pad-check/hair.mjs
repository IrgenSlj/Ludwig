// The ink brushes (7.3, A10): soft hair comes to a point and is widest in the middle, bristles are as wide all along; a long stroke runs dry; an undo takes it away.

import { check } from './common.mjs';
import { drawn, on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
/** How many dark px stand over each other at so many places along a line near `y`. */
const wide = ([y, xs]) => {
  const c = document.querySelector('canvas'), k = c.width / c.clientWidth;
  return xs.map((x) => {
    const { data } = c.getContext('2d').getImageData(Math.round(k * x), Math.round(k * (y - 40)), 1, Math.round(k * 80));
    let n = 0;
    for (let i = 0; i < data.length; i += 4) n += data[i] < 120;
    return n / k;
  });
};
const shot = async (tab, name) => process.env.SHOT && (await import('node:fs')).writeFileSync(`${process.env.SHOT}-hair-${name}.png`, Buffer.from(await tab.shot(), 'base64'));

try {
  const tab = await browser.tab();
  await tab.size(1280, 800);
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'mode', mode: 'sketch' });
  const seen = {};
  for (const [tool, y] of [['hair', 200], ['bristle', 320]]) {
    await on(tab, send, { do: 'pick', tool });
    await tab.drag([200, y], [300, y], [400, y], [500, y]);
    await drawn(tab);
    const at = [200, [202, 350, 498]];
    at[0] = y;
    seen[tool] = await until(tab, wide, (n) => n[1] > 5, `${tool}: it leaves ink`, at);
  }
  await shot(tab, 'lines');
  const [from, middle] = seen.hair;
  check(from < middle, `hair: it comes down in a point: ${seen.hair}`);
  check(seen.bristle[1] > 20, `bristle: as wide as its brush: ${seen.bristle}`);
  // Back and forth, until the bristles have none left.
  const zigzag = Array.from({ length: 14 }, (_, i) => [i % 2 ? 1060 : 200, 420 + i * 22]);
  await tab.drag(...zigzag);
  await drawn(tab);
  const dry = await on(tab, wide, [zigzag[13][1], [300, 600, 900]]);
  await shot(tab, 'dry');
  check(Math.max(...dry) < 12, `bristle: it runs dry: ${dry}`);
  for (let n = 0; n < 3; n++) await on(tab, send, { do: 'undo' });
  await until(tab, wide, (n) => n.every((v) => v === 0), 'hair: an undo takes it away', [200, [202, 350, 498]]);
} finally {
  await close();
}
