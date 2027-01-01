// The palette of watercolour (7.4, A12): it is there while Watercolour is in hand, two paints stirred in a slot are a third, and the brush then
// paints with that; a clean brush thins it; the sponge wipes; what was mixed is there again when the page is opened anew.

import { check } from './common.mjs';
import { drawn, on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const rgb = (colour) => [1, 3, 5].map((i) => parseInt(colour.slice(i, i + 2), 16));
const pen = () => window.pad.chrome.state.style.pen.colour;
const shown = () => {
  const el = document.getElementById('palette'), r = el.getBoundingClientRect();
  return { on: !el.hidden, in: r.left >= 0 && r.right <= innerWidth && r.bottom <= innerHeight };
};
const press = (name) => document.querySelector(`#palette [aria-label^="${name}"]`).click();
const place = (n) => {
  const r = document.querySelectorAll('#palette .slot')[n].getBoundingClientRect();
  return [r.left + r.width / 2, r.top + r.height / 2];
};
/** How much of a slot is covered, 0 to 1. */
const covered = (n) => {
  const el = document.querySelectorAll('#palette .slot')[n];
  return el.getContext('2d').getImageData(0, 0, 64, 64).data.reduce((sum, v, i) => sum + (i % 4 === 3 ? v : 0), 0) / 255 / 4096;
};
const shot = async (tab, name) => process.env.SHOT && (await import('node:fs')).writeFileSync(`${process.env.SHOT}-palette-${name}.png`, Buffer.from(await tab.shot(), 'base64'));
const stir = async (tab, n) => {
  const [x, y] = await on(tab, place, n);
  await tab.drag([x - 8, y], [x + 8, y + 4], [x, y - 8], [x - 8, y + 2], [x + 6, y]);
};

try {
  const tab = await browser.tab();
  await tab.size(1280, 800);
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'mode', mode: 'sketch' });
  check(!(await on(tab, shown)).on, 'palette: it is away until it is asked for');
  await on(tab, send, { do: 'pick', tool: 'watercolour' });
  await until(tab, shown, (s) => s.on && s.in, 'palette: it lies at the foot of the window');

  await on(tab, press, 'Lemon');
  await stir(tab, 0);
  await on(tab, press, 'Sky blue');
  await stir(tab, 0);
  const green = rgb(await until(tab, pen, (c) => c && c !== '#1c86b8', 'palette: the brush lifts with what it stirred'));
  check(green[1] > green[0] + 25 && green[1] > green[2] + 15, `palette: lemon and blue make green: ${green}`);
  await tab.drag([400, 300], [600, 320], [800, 300]);
  await drawn(tab);
  await tab.drag([400, 360], [600, 380], [800, 360]);
  await until(tab, covered, (v) => v > 0.25, 'palette: the slot holds the paint', 0);
  await shot(tab, 'green');

  await on(tab, press, 'Water');
  await stir(tab, 0);
  const thin = rgb(await until(tab, pen, (c) => c && c !== '#ffffff', 'palette: water takes paint up from the slot'));
  check(thin.every((v, i) => v > green[i]), `palette: and thins it: ${green} and then ${thin}`);

  await tab.open(url());
  await ready(tab);
  await until(tab, shown, (s) => s.on, 'palette: it is there again, as the pen is still in hand');
  await until(tab, covered, (v) => v > 0.15, 'palette: what was mixed is there again', 0);
  await on(tab, press, 'Sponge');
  const [x, y] = await on(tab, place, 0);
  await tab.click(x, y);
  await until(tab, covered, (v) => v === 0, 'palette: the sponge wipes a slot', 0);

  for (const [w, h] of [[1024, 700], [390, 800]]) {
    await tab.size(w, h);
    await until(tab, shown, (s) => s.on && s.in, `palette: it is whole on ${w} px`);
    await shot(tab, String(w));
  }
  await on(tab, send, { do: 'pick', tool: 'pencil' });
  await until(tab, shown, (s) => !s.on, 'palette: another pen puts it away');
} finally {
  await close();
}
