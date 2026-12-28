// A sketch's background (V284): what another window shows under it stays with it as a picture when one turns from it or ends the
// sharing. It is a row under the sketch, hidden and unlocked by itself, and never one of the drawings.

import { check } from './common.mjs';
import { list, on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
/** Stands in for the browser's own window of choice: a red screen, streamed, green once `window.turns`. */
const screens = () => {
  navigator.mediaDevices.getDisplayMedia = async () => {
    const canvas = Object.assign(document.createElement('canvas'), { width: 1200, height: 800 });
    const g = canvas.getContext('2d');
    const paint = () => ((g.fillStyle = window.turns ? 'rgb(30, 160, 60)' : 'rgb(200, 30, 30)'), g.fillRect(0, 0, 1200, 800));
    paint();
    setInterval(paint, 30);
    return canvas.captureStream();
  };
};
/** Each sheet's name, a star at the one in hand, and how many pictures lie on it. */
const stands = () => {
  const { sheet } = window.pad.pad.chrome();
  const { sheets } = JSON.parse(window.pad.pad.book());
  const pictures = (s) => s.items.filter((i) => i.body.kind === 'image' && !i.meta.deleted).length;
  return sheets.filter((s) => !s.head.meta.deleted).map((s) => `${s.head.name}${s.head.meta.id === sheet ? '*' : ''} ${pictures(s)}`).join();
};
const press = (selector, text) => [...document.querySelectorAll(selector)].find((b) => !text || b.textContent === text)?.click();
const rows = () => [...document.querySelectorAll('#layers .sheet')].map((r) =>
  `${r.dataset.behind ? '-' : ''}${r.querySelector('.name').textContent}${r.classList.contains('hidden') ? ' hidden' : ''}`).join();
/** The colour of the picture kept on the sheet at `at`, and where its corner lies on the screen, with its width. */
const kept = async (at) => {
  const { pad, painter } = window.pad;
  const items = JSON.parse(pad.book()).sheets[at].items.filter((i) => i.body.kind === 'image' && !i.meta.deleted);
  const [{ body, place: [a, b, x, y] }] = items;
  const g = Object.assign(document.createElement('canvas'), { width: 1, height: 1 }).getContext('2d');
  g.drawImage(painter.pictures.get(body.hash), 300, 300, 1, 1, 0, 0, 1, 1);
  const [red, green] = g.getImageData(0, 0, 1, 1).data;
  const m = pad.view();
  return [red > green ? 'red' : 'green', ...[m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5], Math.hypot(a, b) * Math.hypot(m[0], m[1]) * body.w].map(Math.round)].join();
};

try {
  const tab = await browser.tab();
  await tab.still();
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  await on(tab, screens);
  await on(tab, send, { do: 'mode', mode: 'sketch' });
  await tab.drag([500, 300], [600, 340], [700, 300]);
  await until(tab, stands, (s) => /Sketch 1\* 0$/.test(s), 'behind: a mark lays a sketch');
  await list(tab, 'sketches');
  await on(tab, press, '#layers .screen-share');
  await until(tab, () => window.pad.painter.screenLive, Boolean, 'behind: the other window shows under it');
  const middle = async (png) => {
    const image = await createImageBitmap(await (await fetch(`data:image/png;base64,${png}`)).blob());
    const g = Object.assign(document.createElement('canvas'), { width: 1, height: 1 }).getContext('2d');
    g.drawImage(image, image.width * 0.6, image.height * 0.7, 1, 1, 0, 0, 1, 1);
    const [red, green] = g.getImageData(0, 0, 1, 1).data;
    return red - green;
  };
  const red = await on(tab, middle, await tab.shot());
  check(red > 20, `behind: through the paper of the drawing as well: ${red}`);

  // Turned from, it keeps what it was drawn over; the next one is drawn on at once.
  await on(tab, press, '#layers .does button', 'New sketch');
  await until(tab, stands, (s) => /Sketch 1 1,Sketch 2\* 0$/.test(s), 'behind: a new sketch, and the one before keeps what it lay over');
  check((await on(tab, kept, 1)) === 'red,40,40,1120', `behind: as it was seen, but for the margin of the sketch: ${await on(tab, kept, 1)}`);
  await until(tab, rows, (r) => r === 'Sketch 2,Sketch 1,-Background', 'behind: it is a row under its sketch');

  // The end of the sharing: the sketch in hand has the last frame.
  await on(tab, () => (window.turns = true));
  await until(tab, () => {
    const g = document.createElement('canvas').getContext('2d');
    g.drawImage(document.querySelector('#screen-view'), 0, 0, 1, 1);
    const [red, green] = g.getImageData(0, 0, 1, 1).data;
    return green > red;
  }, Boolean, 'behind: the shared frame has turned green');
  await on(tab, press, '#screen-stop');
  await until(tab, stands, (s) => /Sketch 1 1,Sketch 2\* 1$/.test(s), 'behind: the last frame is on the sketch in hand, and no drawing');
  check((await on(tab, kept, 2)).startsWith('green'), 'behind: as it was at the end');
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(`${process.env.SHOT}-behind.png`, Buffer.from(await tab.shot(), 'base64'));

  // By itself and with its sketch.
  const pressBackground = async (sign) => {
    const id = await on(tab, () => window.pad.pad.chrome().sheets[2].id);
    const selector = `#layers [data-behind="${id}"] .ib[title=${sign}]`;
    const clicked = await until(tab, (selector) => {
      const button = document.querySelector(selector);
      if (!button || button.disabled) return false;
      button.click();
      return true;
    }, Boolean, `behind: could not press ${selector}`, selector);
    if (!clicked) throw new Error(`Missing or disabled ${selector}. Rows: ${await on(tab, rows)}`);
  };
  await pressBackground('Hide');
  await until(tab, rows, (r) => r === 'Sketch 2,-Background hidden,Sketch 1,-Background', 'behind: hidden alone, the sketch stays');
  await pressBackground('Show');
  await until(tab, rows, (r) => r === 'Sketch 2,-Background,Sketch 1,-Background', 'behind: shown again');
  await pressBackground('Unlock');
  await until(tab, () => window.pad.pad.chrome().sheets.map((s) => s.behind?.locked).join(), (l) => l === ',true,false', 'behind: unlocked alone');
  await on(tab, () => window.pad.send({ do: 'sheet_state', sheet: window.pad.pad.chrome().sheets[1].id, hidden: true }));
  await until(tab, rows, (r) => r === 'Sketch 2,-Background,Sketch 1 hidden,-Background hidden', 'behind: and with its sketch');
} finally {
  await close();
}
