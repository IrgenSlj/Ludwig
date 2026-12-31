// How a material shines (4.11): in a light a glossy round thing has a bright streak and a metal mirrors in its own colour; what is matt, and every view
// in soft light, stays the same to the bit; and the window of the materials has a control for both.

import { writeFileSync } from 'node:fs';
import { check } from './common.mjs';
import { on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
const last = () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Post').items.at(-1).meta.id;
/** The picture as it is at first, before it grows finer: a number made of all of it, and the row through its middle. */
const seen = () => {
  const { solids } = window.pad;
  const { gl } = solids;
  solids.follow(); // a call of the check tells the page nothing
  solids.draw();
  const [x, y, w, h] = solids.brush.lies(solids.eye.box);
  const px = new Uint8Array(w * h * 4);
  gl.readPixels(x, y, w, h, gl.RGBA, gl.UNSIGNED_BYTE, px);
  let hash = 7;
  for (const n of px) hash = (Math.imul(hash, 31) + n) | 0;
  const row = (h >> 1) * w * 4;
  const tones = Array.from({ length: w }, (_, i) => [...px.slice(row + i * 4, row + i * 4 + 4)]);
  return { hash, tones: tones.filter((t) => t[3] === 255 && t[0] + t[1] + t[2] > 120).map((t) => t.slice(0, 3)), error: gl.getError() };
};
const look = (light) => ({ kept: 'V', stand: { middle: [0, 0, 1000], turn: -90, tilt: 0, height: 3000 }, dress: { style: 'paper', light, sun: [-150, 8] } });
const go = async (tab, light) => {
  await on(tab, call, 'view', look(light));
  await on(tab, () => (window.pad.solids.changed(), window.pad.windows.show(window.pad.solids.eye, { place: 4 })));
  await until(tab, () => window.pad.solids.names, (n) => n.includes('V'), 'shine: 3D knows the kept view');
  await on(tab, () => window.pad.windows.show(window.pad.solids.eye, { kept: 'V' }));
  await until(tab, () => window.pad.solids.eye.dress?.light ?? 'soft', (l) => l === light, `shine: the light is ${light}`);
  await until(tab, () => window.pad.solids.trips.on.size, (n) => n === 0, 'shine: the view stands');
};
const bright = ({ tones }) => Math.max(...tones.map(([r, g, b]) => r + g + b));
/** How far the row goes from the darkest to the brightest, and how much redder than blue it is on the whole. */
const spread = ({ tones }) => bright({ tones }) - Math.min(...tones.map(([r, g, b]) => r + g + b));
const red = ({ tones }) => tones.reduce((n, [r, , b]) => n + r / Math.max(b, 1), 0) / tones.length;

try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.still();
  await tab.open(url());
  await ready(tab);
  await on(tab, () => window.pad.send({ do: 'new_figure', name: 'Post' }));
  await on(tab, call, 'circle', { center: [0, 0], radius: 500 });
  await on(tab, call, 'extrude', { outline: await on(tab, last), depth: 2000, name: 'Post' });
  await on(tab, call, 'material', { material: 'Test', made_as: 'LW-METAL', colour: '#b87450', gloss: 0, metal: false });
  const part = await on(tab, () => JSON.parse(window.pad.pad.book()).parts[0].meta.id);
  await on(tab, call, 'describe', { part, material: 'Test' });
  await on(tab, () => window.pad.send({ do: 'mode', mode: '3d' }));
  await on(tab, () => window.pad.solids.changed());
  await until(tab, () => document.getElementById('solid-facts').textContent, (t) => t.includes('1 part · passed'), 'shine: the post stands');
  const of = async (gloss, metal, light = 'sun') => {
    await on(tab, call, 'material', { material: 'Test', gloss, metal });
    const got = await on(tab, seen);
    check(got.error === 0, `shine: the graphics say ${got.error}`);
    if (process.env.SHOTS && light === 'sun') {
      await until(tab, () => window.pad.solids.settle.count, (n) => n === 64, 'shine: it is fine');
      writeFileSync(`${process.env.SHOTS}/shine-${gloss}-${metal}.png`, Buffer.from(await tab.shot(), 'base64'));
    }
    return got;
  };
  await go(tab, 'sun');
  const matt = await on(tab, seen);
  const glossy = await of(0.8, false);
  const metal = await of(0.8, true);
  const again = await of(0, false);
  check(again.hash === matt.hash && matt.hash !== glossy.hash, 'shine: what is matt again looks as it did, to the bit');
  check(bright(glossy) > bright(matt) + 60, `shine: a glossy post has a streak: ${bright(glossy)}, matt ${bright(matt)}`);
  check(spread(metal) > spread(matt) + 60 && red(metal) > red(glossy), `shine: a metal mirrors in its own colour: ${spread(metal)}, matt ${spread(matt)}; ${red(metal)}, glossy ${red(glossy)}`);

  // Soft light shows none of it.
  await go(tab, 'soft');
  const soft = await on(tab, seen);
  check((await of(0.8, true, 'soft')).hash === soft.hash, 'shine: in soft light all is as it was');

  // By hand, in the window of the materials.
  await on(tab, () => document.getElementById('materials-key').click());
  await until(tab, () => Boolean(document.querySelector('#materials [aria-label="Change Test"]')), Boolean, 'shine: the window has it');
  await on(tab, () => document.querySelector('#materials [aria-label="Change Test"]').click());
  const held = () => JSON.parse(window.pad.pad.book()).materials.find((m) => m.name === 'Test');
  await on(tab, () => {
    const slide = [...document.querySelectorAll('#materials .slider')].find((l) => l.textContent === 'Matt to glossy').querySelector('input');
    slide.value = '30';
    slide.dispatchEvent(new Event('change'));
  });
  await until(tab, held, (m) => m.gloss === 0.3 && m.metal === true, 'shine: the slider sets the gloss');
  await on(tab, () => document.querySelector('#materials [aria-label="Metal"]').click());
  await until(tab, held, (m) => m.gloss === 0.3 && !m.metal, 'shine: the box sets the metal');
} finally {
  await close();
}
