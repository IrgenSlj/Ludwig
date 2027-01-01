// How strong a sketch shows, and what lies under it (2.19, V274): each by its own slider, both by one while they are linked, and an undo
// brings both back. What lies under a sketch keeps its strength until one says otherwise.

import { check } from './common.mjs';
import { drawn, list, on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
/** The darkest px about a place of the screen, 0 to 255: of the line under the sketch at the left, and of the sketch's own at the right. */
const inks = () => {
  const canvas = document.querySelector('canvas#pad') ?? window.pad.painter.canvas;
  const k = canvas.width / canvas.clientWidth;
  return [[330, 400], [800, 400]].map(([x, y]) => {
    const px = canvas.getContext('2d').getImageData((x - 30) * k, (y - 90) * k, 60 * k, 180 * k).data;
    let least = 255;
    for (let i = 0; i < px.length; i += 4) least = Math.min(least, Math.round((px[i] + px[i + 1] + px[i + 2]) / 3));
    return least;
  });
};
const sliders = () => [...document.querySelectorAll('#sheet-settings .slider')].slice(0, 2).map((el) => `${el.textContent.trim()} ${el.querySelector('input').value}`).join();
const slide = ([name, value]) => {
  const input = [...document.querySelectorAll('#sheet-settings .slider')].find((el) => el.textContent.trim() === name).querySelector('input');
  input.value = value;
  input.dispatchEvent(new Event('change'));
};

try {
  const tab = await browser.tab();
  await tab.still();
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'mode', mode: 'design' });
  await on(tab, () => {
    const { pad } = window.pad;
    const [a, b, c, d, e, f] = pad.view();
    const at = (x, y) => [(d * (x - e) - c * (y - f)) / (a * d - b * c), (a * (y - f) - b * (x - e)) / (a * d - b * c)];
    pad.commit(pad.call({ id: 'rectangle', args: { corners: [at(250, 380), at(400, 420)] } }));
  });
  await on(tab, send, { do: 'mode', mode: 'sketch' });
  await tab.drag([700, 380], [800, 400], [900, 380]);
  await list(tab, 'sketches');
  await until(tab, () => {
    const el = document.querySelector('#layers .sheet.on .edit');
    el?.click();
    return Boolean(el);
  }, Boolean, 'fade: the sketch in hand has its settings');
  const reads = async (want, what) => {
    await until(tab, sliders, (s) => s === want, what);
    await drawn(tab);
    return on(tab, inks);
  };
  const full = await reads('Sketch 1,Under it 1', 'fade: a new sketch and the drawing under it are at full strength');
  check(full.every((n) => n < 190), `fade: both lines show: ${full}`);
  await on(tab, slide, ['Under it', 0.3]);
  const under = await reads('Sketch 1,Under it 0.3', 'fade: what is under it is fainter');
  check(under[0] > full[0] + 30 && Math.abs(under[1] - full[1]) < 3, `fade: it alone grew fainter: ${full} to ${under}`);
  await on(tab, slide, ['Under it', 1]);
  await reads('Sketch 1,Under it 1', 'fade: and strong again');
  await on(tab, slide, ['Sketch', 0.3]);
  const faint = await reads('Sketch 0.3,Under it 1', 'fade: the sketch is fainter');
  check(faint[1] > full[1] + 40 && Math.abs(faint[0] - full[0]) < 8, `fade: the sketch alone grew fainter: ${full} to ${faint}`);

  await on(tab, () => [...document.querySelectorAll('#sheet-settings button')].find((b) => b.textContent === 'Move both together').click());
  await on(tab, slide, ['Under it', 0.6]);
  const both = await reads('Sketch 0.6,Under it 0.6', 'fade: linked, one slider moves both');
  check(both[0] > faint[0] && both[1] < faint[1], `fade: both changed: ${faint} to ${both}`);
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(`${process.env.SHOT}-fade.png`, Buffer.from(await tab.shot(), 'base64'));
  await on(tab, send, { do: 'undo' });
  const back = await reads('Sketch 0.3,Under it 1', 'fade: one undo brings both back');
  check(back.every((n, i) => Math.abs(n - faint[i]) < 3), `fade: as it looked before: ${faint}, now ${back}`);
} finally {
  await close();
}
