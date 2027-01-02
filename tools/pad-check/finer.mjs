// A view of 3D with a light grows finer while it stands (4.11): 64 passes are added up and then nothing runs; the same view twice is the same to
// the bit; what they add up to lies where the picture lay, with softer edges and the shade of the sky; a move drops it; and without a light there is none.

import { check } from './common.mjs';
import { hands, on, patient, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
const last = () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Post').items.at(-1).meta.id;
const count = () => window.pad.solids.settle.count;
/** The sum as it stands: a number made of all of it, and its middle row, 0 to 255. */
const sum = () => {
  const { gl, settle } = window.pad.solids;
  const { width, height, sums } = settle.held;
  gl.bindFramebuffer(gl.FRAMEBUFFER, sums[settle.count % 2].frame);
  const px = new Uint32Array(width * height * 4);
  gl.readPixels(0, 0, width, height, gl.RGBA_INTEGER, gl.UNSIGNED_INT, px);
  gl.bindFramebuffer(gl.FRAMEBUFFER, null);
  let hash = 7;
  for (const n of px) hash = (Math.imul(hash, 31) + n) | 0;
  const row = (height >> 1) * width * 4;
  const line = (of) => Array.from({ length: width }, (_, i) => px[row + i * 4 + of] / settle.count);
  return { hash, width, high: height, line: line(3), red: line(0), error: gl.getError() };
};
/** The canvas as it is painted now, its middle row as `sum` has it. */
const shown = () => {
  const { solids } = window.pad;
  const { gl } = solids;
  solids.paint();
  const [x, y, w, h] = solids.brush.lies(solids.eye.box);
  const px = new Uint8Array(w * 4);
  gl.readPixels(x, y + (h >> 1), w, 1, gl.RGBA, gl.UNSIGNED_BYTE, px);
  return Array.from({ length: w }, (_, i) => px[i * 4 + 3]);
};
const TALL = 8000;
/** How dark the ground is that sees nothing of the sky, of 255. */
const CLOSED = 0.25 * 255;
const view = (light) => ({ kept: 'Plan', stand: { middle: [0, 0, 0], turn: -90, tilt: 90, height: TALL }, dress: { style: 'white', light, sun: [180, 45] } });
const go = async (tab, light) => {
  await on(tab, call, 'view', view(light));
  await on(tab, () => (window.pad.solids.changed(), window.pad.windows.show(window.pad.solids.eye, { place: 4 })));
  await until(tab, () => window.pad.solids.names, (n) => n.includes('Plan'), 'finer: 3D knows the kept view');
  await on(tab, () => window.pad.windows.show(window.pad.solids.eye, { kept: 'Plan' }));
};
const rests = (tab) => until(tab, count, (n) => n === 64, 'finer: all passes are added up');

try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.still();
  await tab.open(url());
  await ready(tab);
  await on(tab, () => window.pad.send({ do: 'new_figure', name: 'Post' }));
  await on(tab, call, 'rectangle', { corners: [[-100, -100], [100, 100]] });
  await on(tab, call, 'extrude', { outline: await on(tab, last), depth: 2000, name: 'Post' });
  await hands(tab, '3d');
  await on(tab, () => window.pad.solids.changed());
  await until(tab, () => document.getElementById('solid-facts').textContent, (t) => t.includes('1 part · passed'), 'finer: the post stands');
  await go(tab, 'sun');
  await patient(tab);
  await until(tab, () => window.pad.solids.eye.dress?.light, (l) => l === 'sun', 'finer: the view has its light');
  await rests(tab);
  const one = await on(tab, sum);
  check(one.error === 0, `finer: the graphics say ${one.error}`);

  // Where the shadow ends: half dark there, over more px than the picture before had.
  const says = one.width / 2 + ((100 + 2000) * one.high) / TALL;
  const dark = Math.max(...one.line.slice(Math.round(says) - 40, Math.round(says) - 10));
  const end = one.line.findLastIndex((n) => n > dark / 2) + 1;
  check(dark > 40 && Math.abs(end - says) <= 1, `finer: the shadow ends at ${end}, and the formula says ${says.toFixed(1)}; it is ${dark} dark`);
  // Of 2 m the disc of the sun makes a soft end 37 mm wide: 3.7 px here.
  const soft = one.line.filter((n, i) => Math.abs(i - says) < 12 && n > dark * 0.05 && n < dark * 0.95).length;
  check(soft >= 3 && soft <= 8, `finer: its end is soft over ${soft} px`);

  // Far from the post the ground lies open, and is even.
  const open = one.line.slice(0, 200);
  check(Math.max(...open) < 0.01 * CLOSED, `finer: open ground is even to 1 %: ${Math.max(...open)}`);

  // What is on the canvas is the sum.
  const px = await on(tab, shown);
  const off = Math.max(...px.map((n, i) => Math.abs(n - one.line[i])));
  check(off <= 1, `finer: the canvas shows the sum, ${off} off`);

  // It rests: nothing is painted any more.
  const paints = await on(tab, async () => {
    const { solids } = window.pad;
    const { brush } = solids;
    let n = 0;
    brush.view = function (...a) { n++; return Object.getPrototypeOf(this).view.apply(this, a); };
    await new Promise((r) => setTimeout(r, 400));
    delete brush.view;
    return [n, solids.settle.due, solids.settle.waits];
  });
  check(paints.every((n) => n === 0), `finer: at rest nothing runs: ${paints}`);

  // Drawn anew, it is dropped, and comes to the same again.
  const dropped = await on(tab, () => (window.pad.solids.draw(), [window.pad.solids.settle.count, window.pad.solids.settle.held]));
  check(dropped[0] === 0 && dropped[1] === null, `finer: a change drops it: ${dropped}`);
  // While a hand moves, here or in another view, it waits.
  const beside = await on(tab, async () => {
    for (let i = 0; i < 25; i++) {
      dispatchEvent(new PointerEvent('pointermove'));
      await new Promise((r) => setTimeout(r, 20));
    }
    return window.pad.solids.settle.count;
  });
  check(beside <= 1, `finer: it waits while a hand moves: ${beside}`);
  await rests(tab);
  const two = await on(tab, sum);
  check(two.hash === one.hash, `finer: the same view twice is the same to the bit: ${one.hash}, ${two.hash}`);

  // On another part it lies as well, there by what the light sees: 200 mm up, so that much shorter.
  await on(tab, call, 'rectangle', { corners: [[300, -1500], [3000, 1500]] });
  await on(tab, call, 'extrude', { outline: await on(tab, last), depth: 200, name: 'Slab' });
  await on(tab, () => window.pad.solids.changed());
  await until(tab, () => document.getElementById('solid-facts').textContent, (t) => t.includes('2 parts'), 'finer: the slab lies there');
  await rests(tab);
  const { red } = await on(tab, sum);
  const stops = one.width / 2 + ((100 + 1800) * one.high) / TALL;
  const near = (from, to) => red.slice(Math.round(stops) + from, Math.round(stops) + to);
  const [low, full] = [Math.min(...near(-40, -10)), Math.max(...near(10, 40))];
  const over = red.findLastIndex((n, i) => i < stops + 20 && n < (low + full) / 2) + 1;
  const mild = near(-20, 20).filter((n) => n > low + (full - low) * 0.05 && n < full - (full - low) * 0.05).length;
  check(full - low > 40 && Math.abs(over - stops) <= 1, `finer: on the slab the shadow ends at ${over}, and the formula says ${stops.toFixed(1)}: ${low} to ${full}`);
  check(mild >= 2 && mild <= 8, `finer: there its end is soft over ${mild} px`);

  // At the foot of a long high wall the ground sees half of the sky, on the side of the sun.
  await on(tab, call, 'rectangle', { corners: [[4000, -30000], [4200, 30000]] });
  await on(tab, call, 'extrude', { outline: await on(tab, last), depth: 40000, name: 'Wall' });
  await on(tab, () => window.pad.solids.changed());
  await until(tab, () => document.getElementById('solid-facts').textContent, (t) => t.includes('3 parts'), 'finer: the wall stands');
  await rests(tab);
  const foot = (await on(tab, sum)).line[Math.floor(one.width / 2 + (4000 * one.high) / TALL) - 3];
  check(Math.abs(foot - CLOSED / 2) <= 0.02 * CLOSED, `finer: at the foot of a wall the ground is ${foot} dark, and half of the sky is ${CLOSED / 2}`);

  // A machine that takes long for each pass is left in peace, with the picture as it was: here one that needs 400 ms.
  const tired = await on(tab, async () => {
    const { solids } = window.pad, { settle } = solids;
    const sums = Object.getPrototypeOf(settle.held), { add } = sums;
    let n = 0;
    sums.add = function (...a) {
      n++;
      for (const from = performance.now(); performance.now() - from < 400; );
      return add.apply(this, a);
    };
    settle.patient = false;
    const counts = [];
    for (let i = 0; i < 2; i++) {
      solids.draw();
      await new Promise((r) => setTimeout(r, 2500));
      counts.push(n, settle.count, settle.held === null, settle.due + settle.waits);
    }
    Object.assign(settle, { patient: true, peace: 0 });
    sums.add = add;
    return counts;
  });
  check(tired[0] > 1 && tired[0] < 5 && tired.slice(1).join() === `0,true,0,${tired[0]},0,true,0`, `finer: a slow machine is left in peace: ${tired}`);

  // Without a light the picture is as it was.
  await go(tab, 'soft');
  await until(tab, () => window.pad.solids.eye.dress?.light ?? 'soft', (l) => l === 'soft', 'finer: soft light again');
  await new Promise((r) => setTimeout(r, 500));
  check((await on(tab, count)) === 0, 'finer: in soft light nothing is added up');
} finally {
  await close();
}
