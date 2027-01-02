// Many places of few parts are painted by few calls (V291), the same with the browser's own way for many calls in one and without
// it, and also after a part has changed or gone.

import { check } from './common.mjs';
import { hands, on, ready, served, until } from './page.mjs';
import { shaded } from './shade.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
const last = () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Hall').items.at(-1).meta.id;
const facts = () => document.getElementById('solid-facts').textContent;

/** Paints the view as the page does, with a new brush, and with one that has no way for many calls in one: how many calls each took,
 * and how many bytes of the two others are not as the page's. */
const compare = async ({ style, xray }, picks) => {
  const { solids } = window.pad;
  const { Brush } = await import('./brush3d.js');
  solids.dress(solids.eye, { style, xray });
  await new Promise((r) => setTimeout(r, 100));
  solids.paint(); // the shade on the ground is made once, and is not what is counted
  const own = HTMLCanvasElement.prototype.getContext;
  const brush = (many) => {
    const { width, height } = solids.canvas;
    const made = new Brush(Object.assign(document.createElement('canvas'), { width, height }));
    made.canvas.getContext = (...args) => {
      const gl = own.apply(made.canvas, args);
      const has = gl.getExtension.bind(gl);
      gl.getExtension = (name) => (many || name !== 'WEBGL_multi_draw' ? has(name) : null);
      return gl;
    };
    made.start();
    made.pace.whole = true;
    made.ground.sky = solids.brush.ground.sky;
    solids.rows.forEach((row, i) => row.places?.length && made.batch.set(row.id, solids.bytes(solids.x.solid_mesh(i)).slice().buffer));
    return made;
  };
  const row = solids.rows.find((r) => r.places.length > 1);
  const state = picks ? { picked: { part: row.id, place: row.places[1], from: 6, to: 12 } } : {};
  const paint = (b, as = state) => {
    const { gl } = b;
    let calls = 0;
    const counted = [gl, b.batch.many ?? {}].map((o) => {
      const names = Object.keys(Object.getOwnPropertyDescriptors(Object.getPrototypeOf(o))).filter((k) => /^(multiD|d)raw(Arrays|Elements)/.test(k));
      for (const k of names) o[k] = (...args) => (calls++, Object.getPrototypeOf(o)[k].apply(o, args));
      return () => names.forEach((k) => delete o[k]);
    });
    b.clear();
    b.view(solids.eye, Object.create(solids, Object.getOwnPropertyDescriptors({ looked: [], ...as })), solids.canvas.width / solids.canvas.clientWidth);
    counted.forEach((back) => back());
    const px = new Uint8Array(gl.drawingBufferWidth * gl.drawingBufferHeight * 4);
    gl.readPixels(0, 0, gl.drawingBufferWidth, gl.drawingBufferHeight, gl.RGBA, gl.UNSIGNED_BYTE, px);
    return { calls, px, error: gl.getError() };
  };
  const [page, fresh, each] = [solids.brush, brush(true), brush(false)].map((b) => paint(b));
  const off = (a) => a.px.reduce((n, x, i) => n + (x !== page.px[i]), 0);
  // A click marks the whole solid, as a window does that picks it (V408).
  const whole = picks ? { whole: off(paint(solids.brush, { lit: [{ part: row.id, place: row.places[1] }] })), marked: off(paint(solids.brush, {})) } : {};
  return { ...whole, many: Boolean(solids.brush.batch.many), calls: page.calls, each: each.calls, inked: page.px.reduce((n, x) => n + (x ? 1 : 0), 0), fresh: off(fresh), other: off(each), errors: [page, fresh, each].map((p) => p.error).join() };
};

try {
  const tab = await browser.tab();
  await tab.size(1000, 700);
  await tab.still();
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Hall' });
  await on(tab, call, 'rectangle', { corners: [[0, -500], [8000, -300]] });
  await on(tab, call, 'extrude', { outline: await on(tab, last), depth: 2700, name: 'Wall' });
  await on(tab, call, 'rectangle', { corners: [[0, 5000], [8000, 5020]] });
  await on(tab, call, 'extrude', { outline: await on(tab, last), depth: 2700, name: 'Pane' });
  await on(tab, call, 'describe', { part: await on(tab, () => JSON.parse(window.pad.pad.book()).parts.at(-1).meta.id), role: 'window', material: 'LW-GLASS' });
  await on(tab, call, 'bar', { radius: 60, name: 'Post', lines: Array.from({ length: 40 }, (_, i) => [[(i % 10) * 800, Math.floor(i / 10) * 1200, 0], [(i % 10) * 800, Math.floor(i / 10) * 1200, 2700]]) });
  await hands(tab, '3d');
  await until(tab, facts, (t) => t.includes('3 parts · all passed'), 'batch: the hall stands');
  await until(tab, () => Boolean(window.pad.solids.brush?.ground.sky), Boolean, 'batch: the sky has its spots');
  // Eight of them, the same for every brush: each counted the whole sky anew, over a minute without a graphics card (2027-01-01).
  await on(tab, () => {
    const { brush, eye } = window.pad.solids;
    brush.ground.sky = brush.ground.sky.slice(0, 8);
    eye.shade = undefined;
  });
  await shaded(tab);
  for (const [style, picks, xray] of [['model'], ['x-ray'], ['x-ray', false, [0, 0, 50]], ['model', true]]) {
    const got = await on(tab, compare, { style, xray }, picks);
    const fine = got.errors === '0,0,0' && got.inked > 10000 && got.fresh === 0 && got.other === 0 && (!got.many || got.calls < 10) && got.calls <= got.each && (!picks || (got.whole === 0 && got.marked > 0));
    check(fine, `batch: ${style}${xray ? ' with no faces' : ''}${picks ? ' with a solid picked, marked all over,' : ''} in few calls, the same each way: ${JSON.stringify(got)}`);
  }
  // What changes goes behind the others in the buffers, again and again, until all are laid anew.
  for (let depth = 100; depth <= 3000; depth += 100) {
    await on(tab, call, 'bar', { radius: 60, name: 'More', lines: [[[depth * 3, 8000, 0], [depth * 3, 8000, depth]]] });
  }
  await on(tab, () => window.pad.solids.changed());
  await until(tab, facts, (t) => t.includes('33 parts · all passed'), 'batch: thirty more stand');
  const got = await on(tab, compare, { style: 'model' });
  check(got.errors === '0,0,0' && got.fresh === 0 && got.other === 0 && (!got.many || got.calls < 10), `batch: and after thirty more: ${JSON.stringify(got)}`);
} finally {
  await close();
}
