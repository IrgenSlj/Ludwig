// The light of a look (4.2): a post's shadow on the ground is as long as the formula says, by call and by the slider; a part throws its
// shadow on another; and in soft light all is as it was.

import { check } from './common.mjs';
import { hands, inTime, on, patient, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
const last = () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Post').items.at(-1).meta.id;
const middle = (selector, text) => {
  const b = [...document.querySelectorAll(selector)].find((b) => !text || b.textContent === text)?.getBoundingClientRect();
  return b && [b.x + b.width / 2, b.y + b.height / 2];
};
const press = async (tab, selector, text) => tab.click(...(await until(tab, middle, Boolean, `sunlight: ${selector} ${text ?? ''} is there`, selector, text)));
const list = async (tab) => (await on(tab, () => document.getElementById('views').classList.contains('on'))) || press(tab, '.view-key');
/** Of the line of px through the middle of the view: where the last one in shadow lies, px of the canvas from the middle; and how light the px `at` there is. */
const line = (at = 0) => {
  const { solids } = window.pad;
  const { gl } = solids;
  solids.draw();
  const [x, y, w, h] = solids.eye.box;
  const dpr = gl.drawingBufferWidth / solids.canvas.clientWidth;
  const [from, row, wide] = [Math.round(x * dpr), gl.drawingBufferHeight - Math.round((y + h / 2) * dpr), Math.round(w * dpr)];
  const px = new Uint8Array(wide * 4);
  gl.readPixels(from, row, wide, 1, gl.RGBA, gl.UNSIGNED_BYTE, px);
  let end = null;
  for (let i = 0; i < wide; i++) if (px[i * 4 + 3] > 40 && px[i * 4 + 3] < 120) end = i + 1 - wide / 2;
  return { end, light: px[Math.round(wide / 2 + at) * 4], high: h * dpr, error: gl.getError() };
};
const TALL = 8000; // mm of the model from the top of the view to its foot
const view = (light, sun) => ({ kept: 'Plan', stand: { middle: [0, 0, 0], turn: -90, tilt: 90, height: TALL }, dress: { style: 'white', light, sun } });
const long = (height) => 100 + 2000 / Math.tan((height * Math.PI) / 180);

try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.still();
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Post' });
  await on(tab, call, 'rectangle', { corners: [[-100, -100], [100, 100]] });
  await on(tab, call, 'extrude', { outline: await on(tab, last), depth: 2000, name: 'Post' });
  await on(tab, call, 'view', view('sun', [180, 45]));
  await hands(tab, '3d');
  await on(tab, () => window.pad.solids.changed());
  await until(tab, () => document.getElementById('solid-facts').textContent, (t) => t.includes('1 part · passed'), 'sunlight: the post stands');
  await press(tab, '.view-key');
  await press(tab, '#views [aria-label="The next scene"]');
  await until(tab, () => window.pad.solids.eye.dress?.light, (l) => l === 'sun', 'sunlight: the kept view has its light');

  // By call.
  for (const height of [30, 45, 60]) {
    await on(tab, call, 'view', view('sun', [180, height]));
    // A view that stands there already keeps how it is: it goes there anew.
    await on(tab, () => (window.pad.solids.changed(), window.pad.windows.show(window.pad.solids.eye, { place: 4 })));
    await on(tab, () => window.pad.windows.show(window.pad.solids.eye, { kept: 'Plan' }));
    await until(tab, () => window.pad.solids.eye.dress?.sun?.[1], (h) => h === height, `sunlight: the sun stands ${height}° high`);
    const { end, high, error } = await until(tab, line, (l) => l.end !== null, 'sunlight: there is a shadow');
    const says = (long(height) * high) / TALL;
    check(error === 0 && Math.abs(end - says) <= 1.5, `sunlight: at ${height}° the shadow ends ${end} px off, and the formula says ${says.toFixed(1)}`);
  }

  // By hand: the slider moves it while it is drawn.
  await patient(tab); // without a graphics card the page would leave the finer picture, to be at hand
  await list(tab);
  const slide = (label, to, kind) => {
    const input = document.querySelector(`#views [aria-label="${label}"]`);
    input.value = String(to);
    input.dispatchEvent(new Event(kind, { bubbles: true }));
  };
  check(!(await on(tab, () => Boolean(document.querySelector('#views [type=range]')))), 'sunlight: no slider stands there before it is asked for');
  await press(tab, '#views [aria-label=Light] .fold');
  await until(tab, () => Boolean(document.querySelector('#views [aria-label="The sun: height"]')), Boolean, 'sunlight: the sun has its sliders');
  await on(tab, slide, 'The sun: height', 50, 'input');
  const { end, high } = await on(tab, line);
  check(Math.abs(end - (long(50) * high) / TALL) <= 1.5, `sunlight: the shadow follows the slider: ${end}`);
  await on(tab, slide, 'The sun: height', 50, 'change');

  // It says how long the picture took that grows finer.
  await inTime(tab, () => document.querySelector('#views .finer').textContent, (t) => /^Fine after \d+\.\d s$/.test(t), 'sunlight: it says how long it took');

  // A slab under half of the shadow is darker there.
  await on(tab, call, 'rectangle', { corners: [[300, -1500], [3000, 1500]] });
  await on(tab, call, 'extrude', { outline: await on(tab, last), depth: 200, name: 'Slab' });
  await on(tab, () => window.pad.solids.changed());
  await until(tab, () => document.getElementById('solid-facts').textContent, (t) => t.includes('2 parts'), 'sunlight: the slab lies there');
  const at = (x) => Math.round((x * high) / TALL);
  const [dark, lit] = [(await on(tab, line, at(1000))).light, (await on(tab, line, at(2700))).light];
  if (process.env.SHOTS) (await import('node:fs')).writeFileSync(`${process.env.SHOTS}/light-plan.png`, Buffer.from(await tab.shot(), 'base64'));
  check(lit > 225 && dark < 0.75 * lit, `sunlight: the post throws its shadow on the slab: ${dark} beside ${lit}`);
  await press(tab, '#views [aria-label=Light] button', 'Soft');
  const soft = [(await on(tab, line, at(1000))).light, (await on(tab, line, at(2700))).light];
  check(soft[0] === soft[1], `sunlight: soft light throws none: ${soft}`);
  check((await on(tab, () => document.querySelector('#views .finer').textContent)) === '', 'sunlight: in soft light it says nothing');
  // This window also lists the drawings: from 3D none of them is in hand, so none is chosen.
  const chosen = await on(tab, () => {
    [...document.querySelectorAll('#views [aria-label=Drawing] button')].find((b) => b.textContent.startsWith('Sections')).click();
    return [...document.querySelectorAll('#views .names [aria-pressed]')].map((b) => b.textContent + (b.ariaPressed === 'true' ? '*' : '')).join();
  });
  check(chosen === 'Section, front,Section, right', `sunlight: no section is chosen that was not opened: ${chosen}`);
  if (process.env.SHOTS) {
    const { writeFileSync } = await import('node:fs');
    for (const light of ['Drawing', 'Sun']) {
      await press(tab, '#views [aria-label=Light] button', light);
      await on(tab, () => window.pad.windows.show(window.pad.solids.eye, { place: 4 }));
      await new Promise((r) => setTimeout(r, 500));
      writeFileSync(`${process.env.SHOTS}/light-${light}.png`, Buffer.from(await tab.shot(), 'base64'));
      await list(tab);
    }
  }
} finally {
  await close();
}
