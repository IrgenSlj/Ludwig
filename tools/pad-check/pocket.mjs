// What Villa Vergon costs a phone (10.8, 10.11, V575 to V586): the memory of the graphics, what is painted after a turn until the picture is fine, and
// that nothing runs after it. A limit here only falls.

import { writeFileSync } from 'node:fs';
import { check } from './common.mjs';
import { hands, inTime, on, painted, patient, ready, served, until } from './page.mjs';

/** All textures and what is painted into, in the sun and before the view moves, which takes 16 more for the sky: MB, 120 before. */
const HELD = 60;
/** The same in soft light, without what the sun sees. */
const SOFT = 30;
/** Triangles from the end of a turn until the picture rests, millions: 101 before. */
const AFTER = 30;

/** Counts what the page asks of the graphics, from its first line on. */
const counts = () => {
  const all = (self.asked = { bytes: new Map(), drawn: 0, calls: 0 });
  const GL = WebGL2RenderingContext;
  const on = (name, then) => {
    const f = GL.prototype[name];
    GL.prototype[name] = function (...a) { then(this, a); return f.apply(this, a); };
  };
  const px = new Map([['R8', 1], ['RGBA8', 4], ['RGBA16UI', 8], ['DEPTH_COMPONENT16', 2], ['DEPTH_COMPONENT24', 4], ['RGB32F', 12], ['RGBA32F', 16]].map(([name, n]) => [GL[name], n]));
  const room = (of, format, w, h) => all.bytes.set(of, w * h * (px.get(format) ?? NaN)); // a format that is not in the list is a number that fails
  on('texStorage2D', (gl, [, , format, w, h]) => room(gl.getParameter(gl.TEXTURE_BINDING_2D), format, w, h));
  on('texImage2D', (gl, a) => a.length > 8 && room(gl.getParameter(gl.TEXTURE_BINDING_2D), a[2], a[3], a[4]));
  on('renderbufferStorage', (gl, [, format, w, h]) => room(gl.getParameter(gl.RENDERBUFFER_BINDING), format, w, h));
  for (const name of ['deleteTexture', 'deleteRenderbuffer']) on(name, (gl, [of]) => all.bytes.delete(of));
  const count = (mode, n) => { all.calls++; if (mode === GL.TRIANGLES) all.drawn += n / 3; };
  on('drawElements', (gl, [mode, n]) => count(mode, n));
  on('drawElementsInstanced', (gl, [mode, n, , , places]) => count(mode, n * places));
  const { getExtension } = GL.prototype;
  GL.prototype.getExtension = function (name) {
    const many = getExtension.call(this, name);
    if (name !== 'WEBGL_multi_draw' || !many || many.counted) return many;
    const f = many.multiDrawElementsInstancedWEBGL;
    many.counted = true;
    many.multiDrawElementsInstancedWEBGL = function (mode, counts, from, kind, offsets, first, places, at, calls) {
      let n = 0;
      for (let i = 0; i < calls; i++) n += counts[from + i] * places[at + i];
      count(mode, n);
      return f.apply(this, arguments);
    };
    return many;
  };
};
const fine = async (tab, what) => {
  const says = () => window.pad.solids?.settle?.says ?? '';
  // As long as it goes on: without a graphics card one painting takes seconds.
  for (let was = ''; !was.startsWith('Fine'); ) {
    const now = await until(tab, says, (s) => s !== '' && s !== was, what);
    if (now === was || now === '') return;
    was = now;
  }
};

const { url, browser, close } = await served();
try {
  const tab = await browser.tab();
  await tab.handheld(393, 852);
  await tab.raw('Emulation.setDeviceMetricsOverride', { width: 393, height: 852, deviceScaleFactor: 3, mobile: true });
  await tab.raw('Page.enable');
  await tab.raw('Page.addScriptToEvaluateOnNewDocument', { source: `(${counts})()` });
  await tab.open(`${url()}&book=villa-vergon`);
  await ready(tab);
  await until(tab, () => document.getElementById('solid-facts').textContent, (s) => s.includes('all passed'), 'pocket: the villa stands');
  await on(tab, () => window.pad.solids.arriving);

  // The villa's view is kept in the sun. Here it opens in soft light (10.11, V586), which needs no map of what a sun sees and paints nothing at rest.
  const megabytes = () => [...self.asked.bytes.values()].reduce((sum, n) => sum + n, 0) / 2 ** 20;
  const light = () => window.pad.solids.eye.dress?.light;
  const turn = async () => {
    await tab.touch('touchStart', [120, 420]);
    for (let i = 1; i <= 12; i++) await tab.touch('touchMove', [120 + 8 * i, 420 + 2 * i]);
  };
  const soft = await on(tab, megabytes);
  check((await on(tab, light)) === 'sun' && soft > 1 && soft <= SOFT, `pocket: in soft light, and its file still says the sun: textures hold ${soft.toFixed(1)} MB, at most ${SOFT}`);
  // What is painted into at three px a point, a processor without a graphics card is at for a minute: there only the rest is checked.
  await patient(tab);
  const card = await painted(tab);
  if (!card) await tab.raw('Emulation.setDeviceMetricsOverride', { width: 393, height: 852, deviceScaleFactor: 1, mobile: true });
  await on(tab, () => {
    const { solids } = window.pad;
    solids.sunny = true; // as the press on Sun below
    solids.wears(solids.eye, solids.eye.dress);
  });
  await inTime(tab, () => window.pad.solids.settle.count, (n) => n > 0, 'pocket: in the sun its picture grows finer'); // what it needs for that is there

  const held = await on(tab, megabytes);
  check(held > 1 && held <= HELD, `pocket: textures hold ${held.toFixed(0)} MB, at most ${HELD}`);

  // A turn by a finger, then the picture grows fine again. How many triangles that takes does not go by the px: one a point, which a computer without
  // a graphics card paints nine times as fast.
  await tab.raw('Emulation.setDeviceMetricsOverride', { width: 390, height: 844, deviceScaleFactor: 1, mobile: true });
  await until(tab, () => window.pad.solids.canvas.width, (w) => w <= 390, 'pocket: the window is another');
  await inTime(tab, () => window.pad.solids.settle.count, (n) => n > 0, 'pocket: and grows finer again');
  await on(tab, () => {
    const { settle } = window.pad.solids, { drop } = settle;
    self.dropped = 0;
    settle.drop = function () { self.dropped += this.count > 0; return drop.call(this); };
  });
  await turn();
  check((await on(tab, () => self.dropped)) > 0, 'pocket: a turn drops the finer picture');
  await on(tab, () => void (self.asked.drawn = 0));
  await tab.touch('touchEnd');
  await fine(tab, 'pocket: after the turn it is fine again');
  const after = (await on(tab, () => self.asked.drawn)) / 1e6;
  check(after > 1 && after <= AFTER, `pocket: ${after.toFixed(1)} million triangles are painted after a turn, at most ${AFTER}`);

  const rests = await on(tab, async () => {
    await new Promise((r) => setTimeout(r, 300));
    const { calls } = self.asked;
    await new Promise((r) => setTimeout(r, 600));
    return self.asked.calls - calls;
  });
  check(rests === 0, `pocket: at rest nothing is painted: ${rests} calls`);

  // In soft light nothing at all is painted after a turn: the shade on the ground is the model's, and is counted by then.
  await on(tab, () => {
    const { solids } = window.pad;
    solids.sunny = false;
    solids.wears(solids.eye, solids.eye.dress);
  });
  const calls = () => self.asked.calls;
  const quiet = async () => {
    for (let was = -1, now = await on(tab, calls); now !== was; [was, now] = [now, await on(tab, calls)]) await new Promise((r) => setTimeout(r, 600));
  };
  await quiet();
  await turn();
  await tab.touch('touchEnd');
  await on(tab, () => new Promise((r) => setTimeout(r, 400))); // the turn itself is over
  const turned = await on(tab, calls);
  await on(tab, () => new Promise((r) => setTimeout(r, 1000)));
  const still = (await on(tab, calls)) - turned;
  check(still === 0, `pocket: in soft light nothing is painted after a turn: ${still} calls`);

  // A press on Sun brings it, and the view says what it said; a press on Soft takes it away again. On a box: its menu is painted quickly everywhere.
  const box = await browser.tab();
  await box.handheld(393, 852);
  await box.still();
  await box.open(url());
  await ready(box);
  await on(box, () => {
    const { pad, chrome } = window.pad;
    chrome.on.fx(pad.commit(pad.call({ id: 'box', args: { corners: [[0, 0], [4000, 3000]], height: 2500 } })));
  });
  await hands(box, '3d');
  await until(box, () => Boolean(window.pad.solids.gl && window.pad.solids.rows.length), Boolean, 'pocket: the box stands');
  await on(box, () => {
    const { solids } = window.pad;
    solids.dress(solids.eye, { style: 'white', light: 'sun', sun: [-150, 42] });
    document.querySelector('.view-key').click();
  });
  const told = () => [[...document.querySelectorAll('#views [aria-label=Light] button')].slice(0, 3).map((b) => b.textContent + (b.ariaPressed === 'true' ? '*' : '')).join(), window.pad.solids.settle.count > 0, JSON.stringify(window.pad.solids.eye.dress)];
  const press = (name) => on(box, (name) => [...document.querySelectorAll('#views [aria-label=Light] button')].find((b) => b.textContent === name).click(), name);
  const before = await on(box, told);
  check(before[0] === 'Soft*,Drawing,Sun' && !before[1] && before[2].includes('"sun"'), `pocket: the menu says what is seen: ${before}`);
  if (process.env.SHOT) writeFileSync(process.env.SHOT, Buffer.from(await box.shot(), 'base64'));
  await press('Sun');
  const sunny = await until(box, told, (now) => now[1], 'pocket: a press on Sun shows it');
  check(sunny[0] === 'Soft,Drawing,Sun*' && sunny[2] === before[2], `pocket: and the view is what it was: ${sunny}`);
  await press('Soft');
  const again = await on(box, told);
  check(again[0] === before[0] && again[2] === before[2], `pocket: as it is after Soft: ${again}`);
  if (process.env.SHOWN) console.log(`pocket: in soft light ${soft.toFixed(1)} MB; in the sun textures ${held.toFixed(1)} MB, after a turn ${after.toFixed(1)} million triangles`);
} finally {
  await close();
}
