// Paper tape (7.1): what is drawn over it stays off the paper under it, ink and chalk, on the screen and on a saved page; a tap takes it
// off and leaves that place clean, and an undo lays it back.

import { check } from './common.mjs';
import { drawn, on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
/** The px in a box of the window: the mean of the three colours, and how far the lightest and the darkest lie apart. */
const seen = ([x, y, w, h]) => {
  const { canvas } = window.pad.painter;
  const k = canvas.width / canvas.clientWidth;
  const px = canvas.getContext('2d').getImageData(x * k, y * k, w * k, h * k).data;
  let [sum, low, high] = [0, 765, 0];
  for (let i = 0; i < px.length; i += 4) {
    const v = px[i] + px[i + 1] + px[i + 2];
    (sum += v), (low = Math.min(low, v)), (high = Math.max(high, v));
  }
  return { mean: Math.round((sum * 4) / px.length), apart: high - low };
};
/** The sheet's SVG as a picture, and of its columns from left to right how much ink each has in the band that has the most rows of it. */
const printed = async () => {
  const { Files } = await import('./wasm.js');
  const { pad } = window.pad;
  const files = new Files(new URL('./files.wasm', location.href));
  const [svg, pdf] = await Promise.all(['svg', 'pdf'].map((kind) => files.write(kind, pad.chrome().sheet, pad.book()).then((w) => w.bytes.slice())));
  const picture = new Image();
  picture.src = URL.createObjectURL(new Blob([svg], { type: 'image/svg+xml' }));
  await picture.decode();
  const c = new OffscreenCanvas(picture.width * 2, picture.height * 2);
  const g = c.getContext('2d');
  (g.fillStyle = '#fff'), g.fillRect(0, 0, c.width, c.height), g.drawImage(picture, 0, 0, c.width, c.height);
  const { data } = g.getImageData(0, 0, c.width, c.height);
  const columns = Array.from({ length: c.width }, (_, x) => {
    let n = 0;
    for (let y = 0; y < c.height; y++) n += data[(y * c.width + x) * 4 + 1] < 200;
    return n;
  });
  return { columns, pdf: btoa(Array.from(pdf, (b) => String.fromCharCode(b)).join('')) };
};
const count = () => window.pad.painter.runs.laid.every((l) => !l.next && !l.now.old.size);
const save = async (name, bytes) => process.env.SHOT && (await import('node:fs')).writeFileSync(`${process.env.SHOT}-tape-${name}`, Buffer.from(await bytes, 'base64'));

/** Under the tape, which lies from x 570 to 630, on the marker's line and on the chalk's; then beside it. */
const UNDER = [[585, 292, 30, 16], [585, 392, 30, 16]];
/** Paper with nothing on it. */
const BARE = [585, 500, 30, 16];
/** Well away from where the strokes begin and end, at x 420 and 780: they are narrow there, and how far depends on how quick the hand is. */
const BESIDE = [[480, 298, 70, 4], [650, 298, 70, 4], [480, 398, 70, 4]];

try {
  const tab = await browser.tab();
  await tab.still();
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  const all = async (boxes) => Promise.all(boxes.map((b) => on(tab, seen, b)));
  const pick = (tool) => on(tab, send, { do: 'pick', tool });
  await on(tab, send, { do: 'mode', mode: 'sketch' });
  await on(tab, send, { do: 'new_sheet', kind: 'paper', name: 'Taped' });
  await on(tab, send, { do: 'look', sheet: await on(tab, () => window.pad.pad.chrome().sheet), format: 'A4' });
  await on(tab, () => window.pad.painter.again());
  await drawn(tab);

  await pick('tape');
  await tab.drag([600, 240], [600, 350], [600, 460]);
  await drawn(tab);
  const [bare, ...lies] = await all([BARE, ...UNDER]);
  check(lies.every((r) => bare.mean - r.mean > 60), `tape: it shows on the paper: ${JSON.stringify([bare, lies])}`);
  await pick('marker');
  for (const y of [296, 300, 304]) await tab.drag([420, y], [600, y], [780, y]);
  await pick('chalk');
  for (const y of [396, 400, 404]) await tab.drag([420, y], [600, y], [780, y]);
  await drawn(tab);
  await until(tab, count, Boolean, 'tape: the chalk is there');
  await save('lies.png', tab.shot());
  const over = await all([...UNDER, ...BESIDE]);
  check(over[2].mean < bare.mean - 100 && over[3].mean < bare.mean - 100 && over[4].mean < bare.mean - 40, `tape: beside it the marks are there: ${JSON.stringify(over)}`);
  check(over[2].apart < 12, `tape: no seam in the ink beside it: ${JSON.stringify(over[2])}`);

  await pick('tape');
  await tab.click(600, 350);
  await tab.click(1100, 700);
  await drawn(tab);
  await until(tab, () => window.pad.painter.runs.laid.length, Boolean, 'tape: the chalk stays');
  await save('off.png', tab.shot());
  const off = await all([...UNDER, ...BESIDE]);
  check([0, 1].every((i) => Math.abs(off[i].mean - bare.mean) < 6 && off[i].apart <= bare.apart + 6), `tape: it leaves the paper clean: ${JSON.stringify([bare, off])}`);
  check([2, 3, 4].every((i) => Math.abs(off[i].mean - over[i].mean) < 3), `tape: and the marks as they were: ${JSON.stringify([over, off])}`);

  const { columns, pdf } = await on(tab, printed);
  await save('print.pdf', pdf);
  const inked = columns.map((n) => n > 0);
  const [first, last] = [inked.indexOf(true), inked.lastIndexOf(true)];
  const gap = inked.slice(first, last).filter((v) => !v).length / (last - first);
  check(gap > 0.1 && gap < 0.2, `tape: a saved page is clean there too, a seventh of the marks' length: ${gap}`);

  await on(tab, send, { do: 'undo' });
  await drawn(tab);
  check((await all(UNDER)).every((r, i) => Math.abs(r.mean - over[i].mean) < 3), 'tape: an undo lays it back');
} finally {
  await close();
}
