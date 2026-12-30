// The keys on the two dark papers: the sign of each one at rest stands out from the paper, as it does on a light one.

import { writeFileSync } from 'node:fs';
import { check } from './common.mjs';
import { on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const KEYS = ':is(#rail, #foot) .key:not(.mark, .swatch, .outline, [aria-pressed=true], :disabled), #line-key, #ai-key, #choose-key, #scenes-key, #materials-key, #props-key:not(:disabled)';
/** Where each key at rest stands, by its name. */
const keys = (selector) => [...document.querySelectorAll(selector)].filter((k) => k.checkVisibility() && getComputedStyle(k).opacity === '1').map((k) => {
  const { x, y, width, height } = k.getBoundingClientRect();
  return [(k.getAttribute('aria-label') || k.title || k.id || k.textContent).slice(0, 24), Math.round(x), Math.round(y), Math.round(width), Math.round(height)];
});
/** The share of each place that stands out from the paper, 3 to 1 or more, in thousandths. */
const shares = async (png, places) => {
  const image = await createImageBitmap(await (await fetch(`data:image/png;base64,${png}`)).blob());
  const g = Object.assign(document.createElement('canvas'), { width: image.width, height: image.height }).getContext('2d', { willReadFrequently: true });
  g.drawImage(image, 0, 0);
  const light = ([r, g, b]) => [r, g, b].map((c) => ((c /= 255), c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4)).reduce((n, c, i) => n + c * [0.2126, 0.7152, 0.0722][i], 0);
  return places.map(([name, x, y, w, h]) => {
    const px = g.getImageData(x, y, w, h).data;
    const paper = light(px); // its corner, which no sign reaches
    let n = 0;
    for (let i = 0; i < px.length; i += 4) {
      const l = light(px.subarray(i, i + 3));
      n += (Math.max(l, paper) + 0.05) / (Math.min(l, paper) + 0.05) >= 3;
    }
    return [name, Math.round((1000 * n) / (w * h))];
  });
};

try {
  const tab = await browser.tab();
  await tab.still();
  await tab.size(1100, 860);
  await tab.open(url());
  await ready(tab);
  for (const paper of ['matte', 'blueprint', 'blackboard']) {
    await on(tab, (paper) => window.pad.send({ do: 'look', sheet: window.pad.pad.chrome().sheet, paper }), paper);
    await until(tab, () => document.body.dataset.ground, (g) => g === paper, `dark: on ${paper}`);
    await tab.mouse('mouseMoved', 700, 400);
    const places = await until(tab, keys, (p) => p.length >= 9, 'dark: the keys are there', KEYS);
    const png = await tab.shot();
    if (process.env.SHOT) writeFileSync(`${process.env.SHOT}-${paper}.png`, Buffer.from(png, 'base64'));
    const faint = (await on(tab, shares, png, places)).filter(([, share]) => share < 25);
    check(!faint.length, `dark: signs that can't be read on ${paper}: ${faint.map((f) => f.join(' ')).join(', ')}`);
  }
} finally {
  await close();
}
