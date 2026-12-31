// A shadow on a wall (2.30 b): its edge is a straight line, not a stair, though what the light sees has px many times as wide as the screen's;
// and a wall that a low sun grazes is clean.

import { check } from './common.mjs';
import { drawn, hands, on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
const last = () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Wall').items.at(-1).meta.id;
/** The red of the view's px as it is painted while it moves, row by row from the bottom. */
const paint = () => {
  const { solids } = window.pad;
  const { gl } = solids;
  solids.settle.drop();
  solids.paint();
  const [x, y, w, h] = solids.brush.lies(solids.eye.box);
  const px = new Uint8Array(w * h * 4);
  gl.readPixels(x, y, w, h, gl.RGBA, gl.UNSIGNED_BYTE, px);
  return { w, h, at: (i, j) => px[(j * w + i) * 4] };
};
/** How far, px, the edge between light above and dark below lies off a straight line, over the columns `from` to `to` of the width. */
const edge = `(from, to) => {
  const { w, h, at } = (${paint})();
  const places = [];
  for (let i = Math.round(from * w); i < to * w; i++) {
    const column = Array.from({ length: h }, (_, j) => at(i, j));
    const [low, high] = [Math.min(...column), Math.max(...column)];
    const half = (low + high) / 2;
    const j = column.findLastIndex((n, k) => k < h - 1 && n < half && column[k + 1] >= half);
    if (high - low > 30 && j >= 0) places.push([i, j + (half - column[j]) / (column[j + 1] - column[j])]);
  }
  const n = places.length;
  const [mx, my] = [0, 1].map((k) => places.reduce((sum, p) => sum + p[k], 0) / n);
  const slope = places.reduce((sum, [x, y]) => sum + (x - mx) * (y - my), 0) / places.reduce((sum, [x]) => sum + (x - mx) ** 2, 0);
  return { n, slope, off: Math.max(...places.map(([x, y]) => Math.abs(y - my - slope * (x - mx)))) };
}`;
/** The shades of a part of the view, given in shares of it: the least, the most, and the share of px that are more than a little darker than the most. */
const shades = `(left, right, low, high) => {
  const { w, h, at } = (${paint})();
  const all = [];
  for (let i = Math.round(left * w); i < right * w; i++) for (let j = Math.round(low * h); j < high * h; j++) all.push(at(i, j));
  const [least, most] = all.reduce(([a, b], n) => [Math.min(a, n), Math.max(b, n)], [255, 0]);
  return { least, most, marked: all.filter((n) => n < most - 6).length / all.length };
}`;

try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.still();
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Wall' });
  const solid = async (a, b, depth) => {
    await on(tab, call, 'rectangle', { corners: [a, b] });
    await on(tab, call, 'extrude', { outline: await on(tab, last), depth, name: 'Solid' });
  };
  await solid([-20000, 1500], [20000, 1700], 2700);
  await solid([-1000, -1000], [1000, 1000], 2000);
  await hands(tab, '3d');
  /** A view of the wall from straight before it, so many mm high about a middle, in a sun. */
  const before = async (name, middle, height, sun) => {
    await on(tab, call, 'view', { kept: name, stand: { middle, turn: -90, tilt: 0, height }, dress: { style: 'white', light: 'sun', sun } });
    await on(tab, () => window.pad.solids.changed());
    await until(tab, (name) => !window.pad.solids.stale && window.pad.solids.names.includes(name), Boolean, `edges: the view ${name} is kept`, name);
    await on(tab, (name) => window.pad.windows.show(window.pad.solids.eye, { kept: name }), name);
    await drawn(tab);
    if (process.env.SHOTS) (await import('node:fs')).writeFileSync(`${process.env.SHOTS}/edges-${name}.png`, await tab.shot(), 'base64');
  };
  // The box's upper edge falls on the wall level, but slants through what the light sees.
  await before('level', [1240, 1500, 1500], 400, [225, 40]);
  const line = await on(tab, edge, 0.35, 0.65);
  check(line.n > 100, `edges: an edge is in sight: ${JSON.stringify(line)}`);
  check(line.off < 1, `edges: it is straight to a px: ${JSON.stringify(line)}`);
  // A sun low over the ground, and one that goes nearly along the wall, where nothing stands before it.
  for (const [name, sun] of [['low', [270, 5]], ['grazing', [184, 30]], ['both', [186, 5]]]) {
    await before(name, [-12000, 1500, 1350], 2000, sun);
    const got = await on(tab, shades, 0.1, 0.9, 0.05, 0.95);
    check(got.marked === 0, `edges: in a ${name} sun the wall is clean: ${JSON.stringify(got)}`);
  }
  check((await on(tab, () => window.pad.solids.gl.getError())) === 0, 'edges: the graphics have nothing to say');
} finally {
  await close();
}
