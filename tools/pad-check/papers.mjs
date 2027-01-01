// The papers of a sketch (7.6): each lies there in its own tone, the rough ones with hills that the light shows, and the drawing under it
// is seen until one hides it.

import { check } from './common.mjs';
import { drawn, list, on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
/** The mean tone of a bare place of the paper, 0 to 255, and how far its px leave it on the mean. */
const bare = () => {
  const { canvas } = window.pad.painter;
  const k = canvas.width / canvas.clientWidth;
  const px = canvas.getContext('2d').getImageData(820 * k, 150 * k, 200 * k, 200 * k).data;
  const of = (c) => Array.from({ length: px.length / 4 }, (_, i) => px[i * 4 + c]);
  const mean = [0, 1, 2].map((c) => of(c).reduce((a, b) => a + b) / (px.length / 4));
  return [...mean.map(Math.round), of(1).reduce((a, v) => a + Math.abs(v - mean[1]), 0) / (px.length / 4)];
};
/** The px of the line that lies under the sketch: the one that leaves the paper's tone the most. */
const line = () => {
  const { canvas } = window.pad.painter;
  const k = canvas.width / canvas.clientWidth;
  const px = canvas.getContext('2d').getImageData(240 * k, 300 * k, 20 * k, 20 * k).data;
  let far = px[0];
  for (let i = 0; i < px.length; i += 4) if (Math.abs(px[i] - px[0]) > Math.abs(far - px[0])) far = px[i];
  return far;
};
const pick = (name) => [...document.querySelectorAll('#sheet-settings .stock')].find((b) => b.title === name).click();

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
    pad.commit(pad.call({ id: 'rectangle', args: { corners: [at(250, 260), at(400, 360)] } }));
  });
  await on(tab, send, { do: 'mode', mode: 'sketch' });
  await tab.drag([700, 240], [800, 270], [900, 240]);
  await list(tab, 'sketches');
  await until(tab, () => {
    const el = document.querySelector('#layers .sheet.on .edit');
    el?.click();
    return Boolean(el);
  }, Boolean, 'papers: the sketch in hand has its settings');
  const names = await on(tab, () => [...document.querySelectorAll('#sheet-settings .stock')].map((b) => b.title).join());
  check(names.startsWith('Tracing,Yellow trace,') && names.includes('Watercolour,Brown card,Grey card,Blueprint'), `papers: a sketch is offered all: ${names}`);

  const looks = {};
  for (const name of ['Smooth sketch', 'Watercolour', 'Brown card', 'Grey card', 'Blueprint']) {
    await on(tab, pick, name);
    await until(tab, () => document.querySelector('#sheet-settings .stock[aria-pressed=true]')?.title, (s) => s === name, `papers: ${name} is taken`);
    await drawn(tab);
    looks[name] = await on(tab, bare);
    if (process.env.SHOT) {
      (await import('node:fs')).writeFileSync(`${process.env.SHOT}-paper-${name.split(' ')[0].toLowerCase()}.png`, Buffer.from(await tab.shot(), 'base64'));
    }
  }
  const said = JSON.stringify(looks);
  const { 'Smooth sketch': smooth, Watercolour: water, 'Brown card': brown, 'Grey card': grey, Blueprint: blue } = looks;
  check(smooth[0] > 240 && water[0] > 235, `papers: two white ones: ${said}`);
  check(brown[0] > brown[2] + 50 && Math.abs(grey[0] - grey[2]) < 8 && grey[0] < 190 && blue[2] > blue[0] + 70, `papers: brown, grey and blue: ${said}`);
  check((await on(tab, line)) > 110, 'papers: the drawing under blueprint paper shows light');
  check(await on(tab, () => document.body.classList.contains('dark-ends')), 'papers: keys beside dark paper have a rim');
  check(water[3] > smooth[3] * 2, `papers: the hills of watercolour paper show: ${said}`);

  await on(tab, pick, 'Watercolour');
  await drawn(tab);
  const shows = await on(tab, line);
  await on(tab, () => {
    const { sheet } = window.pad.pad.chrome();
    window.pad.send({ do: 'sheet_state', sheet, below: 0 });
  });
  await drawn(tab);
  const hidden = await on(tab, line);
  check(shows < 200 && hidden > 220, `papers: the drawing under it shows until it is hidden: ${shows}, ${hidden}`);
} finally {
  await close();
}
