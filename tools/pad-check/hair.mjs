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
/** A pen's line from place to place, 10 ms each, pressed less to its ends. A mouse has no press: its line is as wide as the hand is slow, and the computer. */
const pen = (line) => {
  const began = performance.now();
  const send = (type, [clientX, clientY], i, buttons) => {
    const pressure = buttons && 0.1 + 0.4 * Math.sin((Math.PI * i) / (line.length - 1));
    const e = new PointerEvent(type, { clientX, clientY, buttons, pressure, pointerId: 7, pointerType: 'pen', bubbles: true });
    Object.defineProperty(e, 'timeStamp', { value: began + 10 * i });
    window.pad.painter.canvas.dispatchEvent(e);
  };
  line.forEach((to, i) => send(i ? 'pointermove' : 'pointerdown', to, i, 1));
  send('pointerup', line.at(-1), line.length, 0);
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
    await on(tab, pen, Array.from({ length: 31 }, (_, i) => [200 + 10 * i, y]));
    await drawn(tab);
    const at = [y, [202, 350, 498]];
    // Until its paint is there a line stands in, as wide all along.
    seen[tool] = await until(tab, wide, (n) => n[1] > 5 && (tool === 'bristle' || n[0] < n[1]), `${tool}: it leaves ink, hair from a point on`, at);
  }
  await shot(tab, 'lines');
  check(seen.bristle[1] > 20, `bristle: as wide as its brush: ${seen.bristle}`);
  // Back and forth, until the bristles have none left.
  const zigzag = Array.from({ length: 14 }, (_, i) => [i % 2 ? 1060 : 200, 420 + i * 22]);
  await on(tab, pen, zigzag);
  await drawn(tab);
  const dry = await on(tab, wide, [zigzag[13][1], [300, 600, 900]]);
  await shot(tab, 'dry');
  check(Math.max(...dry) < 12, `bristle: it runs dry: ${dry}`);
  for (let n = 0; n < 3; n++) await on(tab, send, { do: 'undo' });
  await until(tab, wide, (n) => n.every((v) => v === 0), 'hair: an undo takes it away', [200, [202, 350, 498]]);
} finally {
  await close();
}
