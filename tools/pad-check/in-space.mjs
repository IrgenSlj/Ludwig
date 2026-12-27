// Move, Copy and Bar by clicks in 3D alone (PLAN OC18b): of four posts that are one solid one is moved, lifted and copied, and
// a bar runs from the top of one to the top of another. No click lands in a drawing, for none is in sight.

import { check } from './common.mjs';
import { on, post, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
const hint = () => document.querySelector('#hint span').textContent;
const parts = () => JSON.parse(window.pad.pad.book()).parts.filter((p) => !p.meta.deleted);
/** Where the figure's zero stands at each place of the posts. */
const stands = () => JSON.parse(window.pad.pad.book()).parts[0].places.map((p) => p.origin.map(Math.round).join()).join(' ');
const middle = (selector) => {
  const r = document.querySelector(selector).getBoundingClientRect();
  return [r.x + r.width / 2, r.y + r.height / 2];
};
/** A point of the screen where a click takes this corner of a solid. */
const corner = (to) => {
  const { x, eye, json } = window.pad.solids;
  const { left, top, width, height } = eye.el.getBoundingClientRect();
  x.solid_look(eye.n);
  for (let v = 4; v < height; v += 4) {
    for (let u = 4; u < width; u += 4) {
      const seen = json.call(window.pad.solids, x.solid_sight(u, v, 6));
      if (seen?.caught === 'corner' && seen.at.every((n, i) => Math.abs(n - to[i]) < 1)) return [left + u, top + v];
    }
  }
  return null;
};
try {
  const tab = await browser.tab();
  await tab.still();
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Ground floor' });
  await on(tab, call, 'rectangle', { corners: [[0, 0], [400, 400]] });
  const outline = await on(tab, () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Ground floor').items[0].meta.id);
  await on(tab, call, 'extrude', { outline, depth: 3000, name: 'Post' });
  await on(tab, () => {
    const { pad, send } = window.pad;
    const part = JSON.parse(pad.book()).parts[0].meta.id;
    send({ do: 'row', id: 'array', sheet: pad.chrome().sheet, args: { part, columns: 4, rows: 1, spacing: [2000, 0] } });
  });
  await on(tab, send, { do: 'mode', mode: '3d' });
  await until(tab, () => window.pad.solids.rows?.map((r) => r.places?.length ?? 0).join(), (t) => t === '4', 'in space: 3D shows four posts');
  await on(tab, () => window.pad.solids.keys.zoom_all());

  /** Clicks the corner of a solid at this place of the model. */
  const at = async (to) => {
    const px = await until(tab, corner, Boolean, `in space: the corner ${to} is in sight`, to);
    if (!px) throw new Error(`in space: no corner at ${to}`);
    await tab.click(...px);
  };
  /** Takes a tool and picks the post of this place for it. */
  const take = async (tool, place) => {
    await on(tab, send, { do: 'run', id: tool });
    const px = await until(tab, post, Boolean, `in space: post ${place} is in sight`, place);
    await tab.click(...px);
    await until(tab, hint, (t) => t.startsWith('1 part'), `in space: a click on a post is what ${tool} waits for`);
    await tab.key('Enter');
    await until(tab, hint, (t) => t.startsWith('Pick the origin'), `in space: Enter goes on to where ${tool} holds it`);
  };

  await take('move', 1);
  await at([2000, 0, 3000]);
  await tab.mouse('mouseMoved', ...(await on(tab, corner, [4000, 0, 3000])));
  const shows = () => {
    const { marks } = window.pad.solids.sight;
    const { went, was, run, far, by } = marks.space ?? {};
    return JSON.stringify({ went: went?.map((w) => w.by), was: was?.length, run, far, by, caught: marks.caught?.caught });
  };
  const moved = { went: [[2000, 0, 0]], was: 12, run: [[2000, 0, 3000], [4000, 0, 3000]], far: 2000, caught: 'corner' };
  await until(tab, shows, (t) => t === JSON.stringify(moved), 'in space: the pointer carries the post along, with dashes where it stands and how far it goes');
  check(await on(tab, () => getComputedStyle(document.getElementById('hint')).visibility === 'visible'), 'in space: what the tool waits for is read in 3D');
  await at([4000, 0, 3000]);
  await until(tab, stands, (t) => t === '0,0,0 4000,0,0 4000,0,0 6000,0,0', 'in space: one post moves from corner to corner');
  check(await on(tab, () => window.pad.solids.sight.marks.space === null), 'in space: then the marks are gone');
  await until(tab, () => document.body.innerText.includes('Moved 2\u2009000 mm along X'), Boolean, 'in space: it says how far the post went');
  await on(tab, send, { do: 'undo' });

  await take('move', 0);
  await at([0, 0, 0]);
  await at([0, 0, 3000]);
  await until(tab, stands, (t) => t === '0,0,3000 2000,0,0 4000,0,0 6000,0,0', 'in space: one post goes straight up');
  await on(tab, send, { do: 'undo' });

  await take('copy', 3);
  await at([6000, 0, 0]);
  await at([6000, 0, 3000]);
  await until(tab, stands, (t) => t === '0,0,0 2000,0,0 4000,0,0 6000,0,0 6000,0,3000', 'in space: a copy stands on the post');
  await on(tab, send, { do: 'undo' });

  // L holds it upright: a click far aside lifts the post and moves it nowhere else.
  await take('move', 1);
  await at([2000, 0, 0]);
  await on(tab, send, { do: 'run', id: 'lock_axis' });
  await until(tab, hint, (t) => t.startsWith('Locked on Vertical'), 'in space: the hint says that it is held upright');
  const aside = await on(tab, corner, [6000, 0, 3000]);
  await tab.mouse('mouseMoved', ...aside);
  await until(tab, shows, (t) => JSON.parse(t).by === 'Vertical' && JSON.parse(t).far === 3000, 'in space: the line it is held to shows, by its name');
  if (process.env.SHOT) {
    (await import('node:fs')).writeFileSync(process.env.SHOT, Buffer.from(await tab.shot(), 'base64'));
  }
  await tab.click(...aside);
  await until(tab, stands, (t) => t === '0,0,0 2000,0,3000 4000,0,0 6000,0,0', 'in space: held upright, it only goes up');
  await on(tab, send, { do: 'undo' });

  // Two posts, brought back by P for the next command; and one that was picked before it goes in at once.
  await until(tab, corner, Boolean, 'in space: the post is down again', [2000, 0, 0]);
  await on(tab, send, { do: 'run', id: 'move' });
  for (const place of [1, 2]) await tab.click(...(await on(tab, post, place)));
  await until(tab, hint, (t) => t.startsWith('2 parts'), 'in space: two posts are picked for one Move');
  await tab.key('Enter');
  await tab.key('Escape');
  await on(tab, () => window.pad.solids.unpick());
  await on(tab, send, { do: 'run', id: 'copy' });
  await until(tab, hint, (t) => t.startsWith('Pick what'), 'in space: with none picked Copy asks for them');
  await tab.key('p');
  await until(tab, hint, (t) => t.startsWith('2 parts'), 'in space: P brings both back');
  await tab.key('Escape');
  await tab.click(...(await on(tab, post, 2)));
  await on(tab, send, { do: 'run', id: 'move' });
  await until(tab, hint, (t) => t.startsWith('Pick the origin'), 'in space: a post picked before is what Move takes');
  await tab.key('Escape');
  await tab.key('Escape');

  // A window by two clicks: to the left it takes all that it touches, and Move takes them; to the right what lies in it.
  // Escape drops one, and with a finger the second tap closes it.
  const lit = () => window.pad.solids.lit.map((s) => s.place).sort().join();
  const framed = () => document.querySelector('#parts .eye .frame')?.style.borderStyle ?? null;
  /** Two points beside the posts: before the first and past the last, above them all and below. */
  const round = () => {
    const { solids } = window.pad;
    const { left, top, width, height } = solids.eye.el.getBoundingClientRect();
    solids.x.solid_look(solids.eye.n);
    const box = [Infinity, Infinity, -Infinity, -Infinity];
    for (let y = 2; y < height; y += 4) {
      for (let x = 2; x < width; x += 4) {
        if (solids.x.solid_pick(x, y)) box.splice(0, 4, Math.min(box[0], x), Math.min(box[1], y), Math.max(box[2], x), Math.max(box[3], y));
      }
    }
    return [[left + box[0] - 12, top + box[1] - 12], [left + box[2] + 12, top + box[3] + 12]];
  };
  const [head, foot] = await on(tab, round);
  const seen = () => document.querySelector('#parts .eye .frame')?.checkVisibility({ visibilityProperty: true }) ?? null;
  await tab.click(...foot);
  await until(tab, seen, (is) => is === false, 'in space: a click beside the posts begins a window, and leaves no dot');
  await tab.mouse('mouseMoved', ...head);
  await until(tab, framed, (f) => f === 'dashed', 'in space: a window to the left is dashed');
  check(await on(tab, seen), 'in space: and in sight');
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(`${process.env.SHOT}-window.png`, Buffer.from(await tab.shot(), 'base64'));
  await tab.click(...head);
  await until(tab, lit, (t) => t === '0,1,2,3', 'in space: it takes every post');
  check((await on(tab, framed)) === null, 'in space: and is gone');
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(`${process.env.SHOT}-lit.png`, Buffer.from(await tab.shot(), 'base64'));
  await on(tab, send, { do: 'run', id: 'move' });
  await until(tab, hint, (t) => t.startsWith('Pick the origin'), 'in space: Move takes what the window took');
  await tab.key('Escape');
  await tab.key('Escape');
  await until(tab, lit, (t) => t === '', 'in space: Escape ends it, and once more lets them go');
  await tab.click(...head);
  await tab.mouse('mouseMoved', ...foot);
  await until(tab, framed, (f) => f === '', 'in space: a window to the right is not dashed');
  await tab.key('Escape');
  await until(tab, framed, (f) => f === null, 'in space: Escape drops a window');

  // By finger: a tap beside the posts and one across, or a drag for the second, and a key on the screen in place of Enter.
  await tab.fingers(true);
  await on(tab, send, { do: 'run', id: 'move' });
  await tab.tap(...foot);
  await tab.touch('touchStart', [foot[0] - 40, foot[1] - 40]);
  await tab.touch('touchMove', [head[0] + 40, head[1] + 40]);
  await tab.touch('touchMove', head);
  await until(tab, framed, (f) => f === 'dashed', 'in space: a finger draws a window and does not turn the view');
  await tab.touch('touchEnd');
  await until(tab, lit, (t) => t === '0,1,2,3', 'in space: and it takes every post');
  // The words come a frame later and move the key beside them.
  await until(tab, hint, (t) => t === '4 parts · touch more, or confirm', 'in space: and says how many');
  /** The key that takes the place of Enter: what it confirms and where it is, or null while it is hidden. */
  const confirm = () => {
    const el = document.getElementById('confirm');
    if (getComputedStyle(el).visibility !== 'visible' || getComputedStyle(el).opacity !== '1') return null;
    const [r, line] = [el.querySelector('button'), document.getElementById('line-key')].map((k) => k.getBoundingClientRect());
    return { words: el.querySelector('span').textContent, at: [r.x + r.width / 2, r.y + r.height / 2], beside: Math.round(line.left - r.right) };
  };
  // By mouse: GitHub's Linux browser makes no click of a finger's tap here, for a cause not found. A finger on Done is in touch.mjs.
  const confirms = async (words, why) => {
    const key = await until(tab, confirm, (k) => k?.words === words, why);
    await tab.fingers(false);
    if (key) await tab.click(...key.at);
    return key;
  };
  const four = await confirms('4 parts', 'in space: a key takes the place of Enter and says what it confirms');
  check(four?.beside === 9, `in space: it stands left of the command key: ${four?.beside}`);
  await until(tab, hint, (t) => t.startsWith('Touch the origin'), 'in space: to where Move holds them');
  await tab.key('Escape');
  await tab.key('Escape');

  // A finger slides to the origin and lets go; then to the destination, which waits for the key. The view stays as it is.
  await on(tab, send, { do: 'run', id: 'move' });
  await tab.click(...(await on(tab, post, 1)));
  await tab.key('Enter');
  const [origin, goal] = [await on(tab, corner, [2000, 0, 0]), await on(tab, corner, [4000, 0, 0])];
  const slide = async (at) => {
    await tab.fingers(true);
    await tab.touch('touchStart', [at[0] - 30, at[1] - 30]);
    await tab.touch('touchMove', [at[0] - 10, at[1] - 10]);
    await tab.touch('touchMove', at);
    await until(tab, shows, (t) => JSON.parse(t).caught === 'corner', 'in space: the corner under the finger is marked');
    await tab.touch('touchEnd');
  };
  await slide(origin);
  await until(tab, hint, (t) => t.startsWith('Slide to the destination'), 'in space: letting go takes the origin');
  check((await on(tab, confirm)) === null, 'in space: where there is nothing to confirm');
  await slide(goal);
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(`${process.env.SHOT}-finger.png`, Buffer.from(await tab.shot(), 'base64'));
  await until(tab, stands, (t) => t === '0,0,0 2000,0,0 4000,0,0 6000,0,0', 'in space: a slide alone moves nothing');
  // Two fingers move the view: the place stays the one that the first slide found.
  await tab.touch('touchStart', [400, 300], [500, 300]);
  await tab.touch('touchMove', [430, 330], [530, 330]);
  await tab.touch('touchEnd');
  check(String(await on(tab, corner, [4000, 0, 0])) !== String(goal), 'in space: two fingers move the view meanwhile');
  await confirms('2\u202f000', 'in space: the key says how far');
  await until(tab, stands, (t) => t === '0,0,0 4000,0,0 4000,0,0 6000,0,0', 'in space: and the post goes there');
  await until(tab, confirm, (k) => k === null, 'in space: then the key is gone');
  await on(tab, send, { do: 'undo' });
  await on(tab, () => window.pad.solids.keys.zoom_all());

  // R, after the origin of a turn: from the way back along x to the way along y.
  await on(tab, send, { do: 'run', id: 'rotate' });
  await tab.click(...(await on(tab, post, 1)));
  await until(tab, hint, (t) => t.startsWith('1 part'), 'in space: a click on a post is what Rotate waits for');
  await tab.key('Enter');
  await at([2000, 0, 0]);
  await until(tab, hint, (t) => t.includes('R takes a reference'), 'in space: the hint offers a reference');
  await tab.key('r');
  await until(tab, hint, (t) => t.includes('as the reference'), 'in space: R asks for it');
  await at([0, 0, 0]);
  await until(tab, hint, (t) => t.includes('turns to'), 'in space: and then for what it has to match');
  await tab.key('Escape');
  await tab.key('Escape');
  await on(tab, () => window.pad.solids.unpick());

  // From the front, a place aside goes right and up, and no deeper.
  const from = (place) => window.pad.solids.go(window.pad.solids.eye, place);
  await on(tab, from, 1);
  await take('move', 1);
  await at([2000, 0, 0]);
  const [u, v] = await on(tab, corner, [2000, 0, 0]);
  await tab.click(u + 120, v - 200);
  const went = await until(tab, stands, (t) => /^0,0,0 2\d\d\d,0,[1-9]\d* 4000,0,0 6000,0,0$/.test(t), 'in space: from the front a post moves in the plane of the view');
  check(went !== null, `in space: ${went}`);
  await on(tab, send, { do: 'undo' });
  await on(tab, from, 4);
  await on(tab, () => window.pad.solids.keys.zoom_all());

  await on(tab, send, { do: 'run', id: 'bar' });
  await at([0, 0, 3000]);
  await at([2000, 0, 3000]);
  const all = await until(tab, parts, (p) => p.length === 2, 'in space: a bar is made');
  check(Math.abs(all[1].depth - 2000) < 1e-6 && Math.abs(all[1].places[0].origin[2] - 3000) < 60, `in space: it lies on the posts and is as long as they are apart: ${JSON.stringify(all[1])}`);
  check((await on(tab, stands)) === '0,0,0 2000,0,0 4000,0,0 6000,0,0', 'in space: the posts stay');

  // The right button still turns the view, with a tool in hand.
  const [x, y] = [600, 500];
  const look = () => JSON.stringify(window.pad.solids.stands());
  const was = await on(tab, look);
  await tab.turn([x, y], [x + 40, y + 15], [x + 80, y + 30]);
  check((await on(tab, look)) !== was && (await on(tab, parts)).length === 2, 'in space: the right button turns the view and takes no place');
} finally {
  await close();
}
