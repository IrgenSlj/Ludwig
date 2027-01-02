// What Villa Vergon costs a phone (10.8, V575 to V581): the memory of the graphics, what is painted after a turn until the picture is fine, and
// that nothing runs after it. A limit here only falls.

import { check } from './common.mjs';
import { on, ready, served, until } from './page.mjs';

/** All textures and what is painted into, MB: 120 before. */
const HELD = 60;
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
  await until(tab, () => window.pad.solids.settle.count, (n) => n > 0, 'pocket: its picture grows finer'); // what it needs for that is there

  const held = await on(tab, () => [...self.asked.bytes.values()].reduce((sum, n) => sum + n, 0) / 2 ** 20);
  check(held > 1 && held <= HELD, `pocket: textures hold ${held.toFixed(0)} MB, at most ${HELD}`);

  // A turn by a finger, then the picture grows fine again. How many triangles that takes does not go by the px: one a point, which a computer without
  // a graphics card paints nine times as fast.
  await tab.raw('Emulation.setDeviceMetricsOverride', { width: 390, height: 844, deviceScaleFactor: 1, mobile: true });
  await until(tab, () => window.pad.solids.canvas.width, (w) => w <= 390, 'pocket: the window is another');
  await until(tab, () => window.pad.solids.settle.count, (n) => n > 0, 'pocket: and grows finer again');
  await on(tab, () => {
    const { settle } = window.pad.solids, { drop } = settle;
    self.dropped = 0;
    settle.drop = function () { self.dropped += this.count > 0; return drop.call(this); };
  });
  await tab.touch('touchStart', [120, 420]);
  for (let i = 1; i <= 12; i++) await tab.touch('touchMove', [120 + 8 * i, 420 + 2 * i]);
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
  if (process.env.SHOWN) console.log(`pocket: textures ${held.toFixed(1)} MB, after a turn ${after.toFixed(1)} million triangles`);
} finally {
  await close();
}
