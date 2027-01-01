// Solids moved, copied and turned in the page (OC10a): with 3D beside the plan a post is picked by a face and placed in the
// plan; its lines stay where they are, and what is deleted is the copy alone.

import { check } from './common.mjs';
import { on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
const hint = () => document.querySelector('#hint span').textContent;
/** The solids by name, each with where its figure's zero stands, and how many lines are drawn. */
const model = () => {
  const book = JSON.parse(window.pad.pad.book());
  const parts = book.parts.filter((p) => !p.meta.deleted).map((p) => `${p.name} ${p.places[0].origin.slice(0, 2).map(Math.round).join()}`);
  const lines = book.sheets.flatMap((s) => s.items).filter((i) => !i.meta.deleted && !i.meta.id.startsWith('seen/')).length;
  return `${parts.join(' | ')}; ${lines} lines`;
};
/** Where the figure's zero stands at each place of the first solid. */
const stands = () => JSON.parse(window.pad.pad.book()).parts[0].places.map((p) => p.origin.slice(0, 2).map(Math.round).join()).join(' ');
/** Where a place of the plan is on the screen. */
const place = (x, y) => {
  const m = window.pad.pad.view();
  const r = document.getElementById('pad').getBoundingClientRect();
  return [r.left + m[0] * x + m[2] * y + m[4], r.top + m[1] * x + m[3] * y + m[5]];
};
/** A point of the 3D view where the post is under the pointer, at the place of this number. */
const seen = (place = 0) => {
  const { solids } = window.pad;
  if (!solids.x || !solids.eye) return null; // the module has not come yet
  const { left, top, width, height } = solids.eye.el.getBoundingClientRect();
  solids.x.solid_look(solids.eye.n);
  for (let y = 10; y < height; y += 6) {
    for (let x = 10; x < width; x += 6) {
      const under = solids.json(solids.x.solid_pick(x, y));
      if (under?.name === 'Post' && under.place === place) return [left + x + 3, top + y + 3];
    }
  }
  return null;
};
/** The middle of what the selector finds. */
const middle = (selector) => {
  const r = document.querySelector(selector).getBoundingClientRect();
  return [r.x + r.width / 2, r.y + r.height / 2];
};

try {
  const tab = await browser.tab();
  await tab.still(); // a post is picked where it shows, which a view on its way soon belies
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Ground floor' });
  await on(tab, call, 'rectangle', { corners: [[0, 0], [400, 400]] });
  const post = await on(tab, () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Ground floor').items[0].meta.id);
  await on(tab, call, 'extrude', { outline: post, depth: 3000, name: 'Post' });
  await on(tab, send, { do: 'home' });
  await tab.click(...(await on(tab, middle, '.view-key')));
  await tab.click(...(await on(tab, middle, '[data-shape=beside]')));
  await until(tab, () => window.pad.solids.views?.length === 1 && Boolean(window.pad.solids.eye), Boolean, 'move solid: 3D is beside the plan');

  await on(tab, send, { do: 'pick', tool: 'copy' });
  const face = await until(tab, seen, Boolean, 'move solid: the post is in sight');
  if (!face) throw new Error('move solid: no post to pick');
  await tab.click(...face);
  await until(tab, hint, (t) => t.startsWith('1 part'), 'move solid: more may be picked until Enter');
  await tab.key('Enter');
  await until(tab, hint, (t) => t.startsWith('Pick the origin'), 'move solid: a pick of a face in 3D is what Copy waits for');
  await tab.click(...(await on(tab, place, 0, 0)));
  await tab.click(...(await on(tab, place, 800, 0)));
  const copied = await until(tab, model, (t) => /Post copy (79\d|80\d),/.test(t), 'move solid: a copy stands beside it');
  check(/^Post 0,0 \|/.test(copied) && copied.endsWith('; 1 lines'), `move solid: the first stays, and no line is copied: ${copied}`);
  if (process.env.SHOT) {
    (await import('node:fs')).writeFileSync(process.env.SHOT, Buffer.from(await tab.shot(), 'base64'));
  }

  // The lines of a solid are selected, and Tab says that the solid goes and not they.
  await on(tab, send, { do: 'pick', tool: 'select' });
  await tab.click(...(await on(tab, place, 400, 200)));
  await on(tab, send, { do: 'pick', tool: 'rotate' });
  const ways = () => document.getElementById('hint').textContent;
  await until(tab, ways, (t) => t.includes('Lines') || t.includes('Solids'), 'move solid: the tool offers lines or solids');
  await on(tab, send, { do: 'cancel' });

  await on(tab, call, 'delete_solid', { parts: ['Post copy'] });
  await until(tab, model, (t) => !t.includes('copy') && t.startsWith('Post 0,0'), 'move solid: the copy alone is deleted by its name');

  // Of a post that stands in three places, the one picked in 3D goes alone (V215).
  await on(tab, () => {
    const { pad, send } = window.pad;
    const part = JSON.parse(pad.book()).parts[0].meta.id;
    send({ do: 'row', id: 'array', sheet: pad.chrome().sheet, args: { part, columns: 3, rows: 1, spacing: [800, 0] } });
  });
  await until(tab, () => window.pad.solids.rows.map((r) => r.places?.length ?? 0).join(), (t) => t === '3', 'move solid: 3D shows three');
  await on(tab, () => window.pad.solids.keys.zoom_all());
  // The line selected on the plan would go along (V428).
  await on(tab, send, { do: 'cancel' });
  await on(tab, send, { do: 'pick', tool: 'move' });
  const second = await until(tab, seen, Boolean, 'move solid: the second post is in sight', 1);
  if (!second) throw new Error('move solid: no second post to pick');
  await tab.click(...second);
  await until(tab, hint, (t) => t.startsWith('1 part'), 'move solid: more may be picked until Enter');
  await tab.key('Enter');
  await until(tab, hint, (t) => t.startsWith('Pick the origin'), 'move solid: a pick of one of three is what Move waits for');
  await tab.click(...(await on(tab, place, 0, 0)));
  await tab.click(...(await on(tab, place, 0, 600)));
  const moved = await until(tab, stands, (t) => !/^0,0 800,0 /.test(t), 'move solid: the one picked moves');
  check(/^0,0 (799|80\d),(59\d|60\d) 1600,0$/.test(moved), `move solid: the others stay: ${moved}`);

  // The Delete key takes what is picked at rest (V398).
  await tab.key('Escape');
  await tab.key('Escape');
  await until(tab, () => window.pad.pad.chrome().current, (t) => t === 'select', 'move solid: nothing is in hand');
  const first = await until(tab, seen, Boolean, 'move solid: the first post is in sight', 0);
  await tab.click(...first);
  await until(tab, () => window.pad.pad.chrome().solids?.length, (n) => n === 1, 'move solid: one post is picked');
  await tab.key('Escape');
  await on(tab, () => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(() => r(true)))));
  // The pick and the key within one frame, as a quick hand on a slow device does it.
  await on(tab, () => {
    const { part, place } = window.pad.solids.rows.flatMap((r) => r.places.map((place) => ({ part: r.id, place })))[0];
    window.pad.send({ do: 'part', part, place });
    dispatchEvent(new KeyboardEvent('keydown', { key: 'Delete', code: 'Delete' }));
  });
  await until(tab, () => window.pad.solids.rows.map((r) => r.places?.length ?? 0).join(), (t) => t === '2', 'move solid: Delete takes the post that is picked');
} finally {
  await close();
}
