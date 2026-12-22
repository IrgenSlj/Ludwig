// 3D in the page, in a real browser (PLAN L5): its module comes only when 3D is opened; a figure's outline becomes a
// solid by a typed depth and a pick; the solid follows its figure, and undo; a face is named; a reload opens 3D again.

import { readFileSync } from 'node:fs';
import { check } from './common.mjs';
import { on, ready, served, wait } from './page.mjs';

export const sBytes = readFileSync(new URL('../../apps/pad/solid.wasm', import.meta.url));

const { url, browser, asked, close } = await served();
const facts = () => document.getElementById('solid-facts').innerText;
const send = (cmd) => window.pad.send(cmd);
/** Waits until the readout says it, and answers with what it says. */
const says = async (tab, what) => {
  let text;
  for (let i = 0; i < 100; i++) {
    text = await on(tab, facts);
    if (what.test(text)) return text;
    await wait(50);
  }
  return text;
};
/** Waits until the switch of 2D and 3D is drawn. */
const opened = (tab) =>
  on(tab, async () => {
    while (!document.querySelector('#modes button')) await new Promise((r) => setTimeout(r, 20));
  });
const middle = (selector) => {
  const b = document.querySelector(selector).getBoundingClientRect();
  return [b.x + b.width / 2, b.y + b.height / 2];
};
/** A point of the figure, in model mm, on the screen. */
const place = (x, y) => {
  const m = window.pad.pad.view();
  const r = document.getElementById('pad').getBoundingClientRect();
  return [r.left + m[0] * x + m[2] * y + m[4], r.top + m[1] * x + m[3] * y + m[5]];
};
const rectangle = (corners) => window.pad.pad.commit(window.pad.pad.call({ id: 'rectangle', args: { corners } }));
/** The part of the 3D view that solids and the mark cover, the part painted as picked, and the part half covered: shade, and edges. */
const painted = () => {
  const { solids } = window.pad;
  solids.draw();
  const { gl } = solids;
  const [w, h] = [gl.drawingBufferWidth, gl.drawingBufferHeight];
  const px = new Uint8Array(w * h * 4);
  gl.readPixels(0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, px);
  let [any, blue, soft] = [0, 0, 0];
  for (let i = 0; i < px.length; i += 4) {
    if (px[i + 3] === 255) any++;
    else if (px[i + 3]) soft++;
    if (px[i + 3] && px[i + 2] > px[i] + 40) blue++;
  }
  return [any / (w * h), blue / (w * h), soft / (w * h)];
};

export let solidReport;
try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.open(url('ludwig'));
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Frame' });
  await on(tab, rectangle, [[0, 0], [1200, 1450]]);
  await on(tab, rectangle, [[110, 200], [1090, 1380]]);
  await on(tab, send, { do: 'home' });
  check(!asked.includes('solid.wasm'), '3D: its module waits until 3D is opened');

  await opened(tab);
  await tab.click(...(await on(tab, middle, '#modes button:last-of-type')));
  check(/No solids yet/.test(await says(tab, /No solids/)), '3D: with no part the view says what to do');
  check((await on(tab, () => document.getElementById('pad').clientWidth)) === 600, '3D: the sheet keeps half the window');
  await tab.click(...(await on(tab, middle, '#corner-length')));
  await tab.type('90');
  await tab.click(...(await on(tab, place, 1200, 700)));
  const made = await says(tab, /0\.052524/);
  check(/1200 × 1450 × 90 mm · 0\.052524 m³, measured on the exact surfaces/.test(made), `3D: the frame is made: ${made}`);
  check(/The solid passed its checks/.test(made), '3D: the check is said apart from the measure');
  const [any, , shade] = await on(tab, painted);
  check(any > 0.05 && any < 0.95, `3D: the solid is painted (${any.toFixed(3)} of the view)`);
  await on(tab, () => window.pad.solids.move(0, 0, -200));
  const [, , under] = await on(tab, painted);
  // Edges are smoothed, so a few px are half covered without any shade.
  check(shade > 3 * under, `3D: it casts a soft shade on the ground, not seen from below (${shade.toFixed(4)} of the view, then ${under.toFixed(4)})`);
  await on(tab, () => window.pad.solids.move(0, 0, 200));

  // Widening the opening by 10 mm to each side takes 20 × 1180 × 90 mm out of the frame, and one undo puts it back.
  await on(tab, send, { do: 'pick', tool: 'move_edge' });
  await on(tab, send, { do: 'cycle' });
  await tab.click(...(await on(tab, place, 1090, 700)));
  await on(tab, send, { do: 'text', text: '10' });
  await tab.click(...(await on(tab, place, 1150, 700)));
  const wide = await says(tab, /0\.0504 /);
  check(/0\.0504 m³/.test(wide), `3D: the solid follows its opening: ${wide}`);
  const [less] = await on(tab, painted);
  check(less < 0.99 * any, `3D: the picture follows too (${less.toFixed(4)} of the view, ${any.toFixed(4)} before)`);
  await on(tab, send, { do: 'undo' });
  check(/0\.052524/.test(await says(tab, /0\.052524/)), '3D: undo brings the solid back too');

  // The far side lies uppermost in the first view: a tap on the solid names a face and paints it.
  const hit = await on(tab, () => {
    const { solids } = window.pad;
    const { clientWidth: w, clientHeight: h } = solids.canvas;
    const r = solids.canvas.getBoundingClientRect();
    for (let x = 20; x < w; x += 10) if (solids.json(solids.x.solid_pick(x, h / 2))) return [r.left + x + 6, r.top + h / 2];
    return null;
  });
  check(hit, '3D: the solid lies across the middle of its view');
  if (hit) await tab.click(...hit);
  const named = await says(tab, /place 1:/);
  check(/Part 1, place 1: (the far side|the figure’s side|edge \d of its path)/.test(named), `3D: a tap names a face: ${named}`);
  const [, blue] = await on(tab, painted);
  check(blue > 0.001, `3D: the picked face is painted (${blue.toFixed(4)} of the view)`);

  // What was made is kept, and the mode with it.
  await wait(600);
  await tab.open(url('ludwig'));
  await ready(tab);
  const back = await says(tab, /0\.052524/);
  check(/0\.052524/.test(back), `3D: a reload opens 3D with its solid: ${back}`);
  await on(tab, send, { do: 'mode', mode: 'design' });
  const whole = () => document.getElementById('solid').hidden && document.getElementById('pad').clientWidth === 1200;
  let alone = false;
  for (let i = 0; i < 100 && !(alone = await on(tab, whole)); i++) await wait(20);
  check(alone, '3D: 2D has the whole window again');
  solidReport = { painted: +any.toFixed(3) };

  // A browser that cannot paint 3D says so, and the drawing goes on beside it.
  const plain = await browser.tab();
  await plain.open(url('ludwig'));
  await ready(plain);
  await on(plain, () => {
    window.faults = [];
    addEventListener('error', (e) => window.faults.push(e.message));
    const real = HTMLCanvasElement.prototype.getContext;
    HTMLCanvasElement.prototype.getContext = function (kind, ...rest) {
      return kind === 'webgl2' ? null : real.call(this, kind, ...rest);
    };
  });
  await on(plain, send, { do: 'mode', mode: '3d' });
  const said = await says(plain, /did not open/);
  check(/3D did not open/.test(said), `3D: without WebGL2 the page says so: ${said}`);
  await on(plain, send, { do: 'new_figure', name: 'Still drawing' });
  await wait(200);
  const faults = await on(plain, () => window.faults);
  check(!faults.length, `3D: without WebGL2 nothing else breaks: ${faults[0]}`);
} finally {
  await close();
}
