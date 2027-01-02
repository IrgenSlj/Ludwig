// A section opens in 3D, cut at the same place (V400): a key in the list of the drawing's view puts the solids there, cut open by its plane; the
// cut's faces lie where the drawing has them, white, with its lines on them; from behind the solids are whole; a reload finds it again.

import { check } from './common.mjs';
import { on, ready, served, until } from './page.mjs';
import { shaded } from './shade.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
const middle = (selector, text) => {
  const el = [...document.querySelectorAll(selector)].find((b) => !text || b.textContent === text);
  el?.scrollIntoView({ block: 'nearest' });
  const b = el?.getBoundingClientRect();
  return b?.width ? [b.x + b.width / 2, b.y + b.height / 2] : null;
};
const press = async (tab, selector, text) => tab.click(...(await until(tab, middle, Boolean, `opened: ${selector} ${text ?? ''} is there`, selector, text)));
const name = () => document.querySelector('.view-key').textContent;
/** The cut's boxes in the drawing, and for each what is painted a little within its left and right side and a little beside them: whether that is paper. */
const faces = (id) => {
  const { solids } = window.pad;
  const { gl } = solids;
  solids.draw();
  const [w, h] = [gl.drawingBufferWidth, gl.drawingBufferHeight];
  const v = solids.eye;
  const m = solids.brush.seen(v);
  const { head, items } = JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.meta.id === id);
  const { origin: o, u, v: up } = head.anchor.frame;
  /** Where a point of the drawing is painted, px of the canvas. */
  const at = (x, y) => {
    const p = [0, 1, 2].map((k) => (o[k] ?? 0) + u[k] * x + up[k] * y);
    const [cx, cy, , cw] = [0, 1, 2, 3].map((r) => m[r] * p[0] + m[4 + r] * p[1] + m[8 + r] * p[2] + m[12 + r]);
    return [((cx / cw + 1) / 2) * w, ((cy / cw + 1) / 2) * h];
  };
  const px = new Uint8Array(4);
  const white = ([x, y]) => (gl.readPixels(Math.round(x), Math.round(y), 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, px), px.join() === '255,255,255,255');
  const cuts = items.filter((i) => !i.meta.deleted && i.meta.id.startsWith('cut/'));
  return cuts.map(({ body: { start, spans } }) => {
    const [xs, ys] = [0, 1].map((k) => [start[k], ...spans.map((s) => s.to[k])]);
    const [l, r, y] = [Math.min(...xs), Math.max(...xs), (Math.min(...ys) + Math.max(...ys)) / 2];
    const [a, b] = [at(l, y), at(r, y)];
    const way = Math.sign(b[0] - a[0]) * 4;
    return [white([a[0] - way, a[1]]), white([a[0] + way, a[1]]), white([b[0] - way, b[1]]), white([b[0] + way, b[1]])].map(Number).join('');
  });
};
/** How dark the ground is at a place of the model, 0 to 255. */
const dark = (x, y) => {
  const { solids } = window.pad;
  const { gl } = solids;
  solids.draw();
  const m = solids.brush.seen(solids.eye);
  const [cx, cy, , cw] = [0, 1, 2, 3].map((r) => m[r] * x + m[4 + r] * y + m[12 + r]);
  const px = new Uint8Array(4);
  gl.readPixels(Math.round(((cx / cw + 1) / 2) * gl.drawingBufferWidth), Math.round(((cy / cw + 1) / 2) * gl.drawingBufferHeight), 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, px);
  return px[3];
};
const open = () => window.pad.solids.eye?.looks?.at(-13);

try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.still();
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Room' });
  await on(tab, call, 'rectangle', { corners: [[0, 0], [5000, 4000]] });
  await on(tab, call, 'rectangle', { corners: [[300, 300], [4700, 3700]] });
  await on(tab, call, 'rectangle', { corners: [[2000, 2500], [3000, 3200]] });
  const [walls, hole, table] = await on(tab, () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Room').items.map((i) => i.meta.id));
  await on(tab, call, 'extrude', { outline: walls, holes: [hole], depth: 2600, name: 'Walls' });
  await on(tab, call, 'extrude', { outline: table, depth: 750, name: 'Table' });
  await on(tab, call, 'section', { from: [-500, 1500], to: [5500, 1500], name: 'Across' });
  const id = await until(tab, () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Across')?.head.meta.id, Boolean, 'opened: the section is there');
  await until(tab, (id) => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.meta.id === id).items.filter((i) => i.meta.id.startsWith('cut/')).length, (n) => n === 2, 'opened: it cuts two walls', id);
  await on(tab, (id) => window.pad.send({ do: 'select', sheet: id }), id);
  await until(tab, name, (n) => n === 'Across', 'opened: the drawing is in sight');

  await press(tab, '.view-key');
  await press(tab, '#views [aria-label=Shows] button', 'In 3D');
  await until(tab, name, (n) => n === 'Across in 3D', 'opened: the view is called by its section');
  await until(tab, open, (is) => is === 1, 'opened: it is cut open');
  await until(tab, () => window.pad.solids.trips?.on.size ?? 0, (n) => n === 0, 'opened: it came to rest');
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(`${process.env.SHOT}-straight.png`, Buffer.from(await tab.shot(), 'base64'));
  const straight = await on(tab, faces, id);
  check(straight.join() === '0110,0110', `opened: the faces are white where the drawing has them, and not beside: ${straight}`);

  // Turned a little it is cut still, and the faces are where they were in the model.
  await on(tab, () => window.pad.solids.move(7, 25, 20));
  await until(tab, () => window.pad.solids.trips?.on.size ?? 0, (n) => n === 0, 'opened: it was turned');
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(`${process.env.SHOT}-turned.png`, Buffer.from(await tab.shot(), 'base64'));
  const turned = await on(tab, faces, id);
  check((await on(tab, open)) === 1 && turned.join() === '0110,0110', `opened: turned, they lie in the model: ${turned}`);

  // The walls that are cut away leave no shade on the ground before the cut; what stands behind it has its own.
  await shaded(tab);
  const shades = [await on(tab, dark, 4850, 1300), await on(tab, dark, 2500, 2450)];
  check(shades[0] === 0 && shades[1] > 20, `opened: the ground before the cut is bare: ${shades}`);

  // A click picks the table through the wall that is cut away.
  const picked = await on(tab, () => {
    const { solids } = window.pad;
    const m = solids.brush.seen(solids.eye);
    const p = [2500, 2500, 400];
    const [x, y, , w] = [0, 1, 2, 3].map((r) => m[r] * p[0] + m[4 + r] * p[1] + m[8 + r] * p[2] + m[12 + r]);
    const [, , wide, high] = solids.eye.box;
    solids.x.solid_look(solids.eye.n);
    const pick = solids.json(solids.x.solid_pick(((x / w + 1) / 2) * wide, ((1 - y / w) / 2) * high));
    return solids.rows.find((r) => r.id === pick?.part)?.name;
  });
  check(picked === 'Table', `opened: a click goes through what is cut away: ${picked}`);

  await tab.open(url());
  await ready(tab);
  await until(tab, open, (is) => is === 1, 'opened: a reload finds it open');
  const found = () => `${document.querySelector('.view-key').textContent}; kept ${localStorage.getItem('ludwig.window/1')}; drawings ${window.pad.pad.chrome().sheets.map((s) => s.name)}`;
  check((await on(tab, name)) === 'Across in 3D', `opened: and called so: ${await on(tab, found)}`);

  // From behind the solids are whole, and so they are from a place of 3D.
  await on(tab, () => window.pad.solids.move(7, 180, 0));
  await until(tab, open, (is) => is === 0, 'opened: from behind it is whole');
  await press(tab, '.view-key');
  await press(tab, '#views [aria-label=From] button', 'Perspective');
  await until(tab, name, (n) => n === 'Perspective', 'opened: a place of 3D is that place');
  await on(tab, () => window.pad.solids.move(7, 30, 0));
  check((await on(tab, open)) === 0, 'opened: and cut no more');
} finally {
  await close();
}
