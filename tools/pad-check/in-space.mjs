// Move, Copy and Bar by clicks in 3D alone (PLAN OC18b): of four posts that are one solid one is moved, lifted and copied, and
// a bar runs from the top of one to the top of another. No click lands in a drawing, for none is in sight.

import { check } from './common.mjs';
import { on, ready, served, until } from './page.mjs';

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
/** A point of the screen where the post of this place is under the pointer. */
const post = (place) => {
  const { solids } = window.pad;
  if (!solids.x || !solids.eye) return null;
  const { left, top, width, height } = solids.eye.el.getBoundingClientRect();
  solids.x.solid_look(solids.eye.n);
  for (let y = 10; y < height; y += 6) {
    for (let x = 10; x < width; x += 6) {
      const under = solids.json(solids.x.solid_pick(x, y));
      if (under?.name === 'Post' && under.place === place) return [left + x, top + y];
    }
  }
  return null;
};

try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.open(url('ludwig'));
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
    await until(tab, hint, (t) => t.startsWith('1 picked'), `in space: a click on a post is what ${tool} waits for`);
    await tab.key('Enter');
    await until(tab, hint, (t) => t.includes('hold it by'), `in space: Enter goes on to where ${tool} holds it`);
  };

  await take('move', 1);
  await at([2000, 0, 3000]);
  await tab.mouse('mouseMoved', ...(await on(tab, corner, [4000, 0, 3000])));
  // The edges of the post at both its ends, four each and four between, the way there and the mark under the pointer.
  await until(tab, () => window.pad.pad.space().length / 32, (n) => n === 16, 'in space: the pointer carries the post along');
  check(await on(tab, () => getComputedStyle(document.getElementById('hint')).visibility === 'visible'), 'in space: what the tool waits for is read in 3D');
  await at([4000, 0, 3000]);
  await until(tab, stands, (t) => t === '0,0,0 4000,0,0 4000,0,0 6000,0,0', 'in space: one post moves from corner to corner');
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
  await until(tab, hint, (t) => t.includes('upright only'), 'in space: the hint says that it is held upright');
  const aside = await on(tab, corner, [6000, 0, 3000]);
  await tab.mouse('mouseMoved', ...aside);
  await until(tab, () => window.pad.pad.space().length / 32, (n) => n === 17, 'in space: the line it is held to shows');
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
  await until(tab, hint, (t) => t.startsWith('2 picked'), 'in space: two posts are picked for one Move');
  await tab.key('Enter');
  await tab.key('Escape');
  await on(tab, () => window.pad.solids.unpick());
  await on(tab, send, { do: 'run', id: 'copy' });
  await until(tab, hint, (t) => t.startsWith('Pick what'), 'in space: with none picked Copy asks for them');
  await tab.key('p');
  await until(tab, hint, (t) => t.startsWith('2 picked'), 'in space: P brings both back');
  await tab.key('Escape');
  await tab.click(...(await on(tab, post, 2)));
  await on(tab, send, { do: 'run', id: 'move' });
  await until(tab, hint, (t) => t.includes('hold it by'), 'in space: a post picked before is what Move takes');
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
  await tab.click(...foot);
  await tab.mouse('mouseMoved', ...head);
  await until(tab, framed, (f) => f === 'dashed', 'in space: a window to the left is dashed');
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(`${process.env.SHOT}-window.png`, Buffer.from(await tab.shot(), 'base64'));
  await tab.click(...head);
  await until(tab, lit, (t) => t === '0,1,2,3', 'in space: it takes every post');
  check((await on(tab, framed)) === null, 'in space: and is gone');
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(`${process.env.SHOT}-lit.png`, Buffer.from(await tab.shot(), 'base64'));
  await on(tab, send, { do: 'run', id: 'move' });
  await until(tab, hint, (t) => t.includes('hold it by'), 'in space: Move takes what the window took');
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
  await until(tab, hint, (t) => t.startsWith('4 picked'), 'in space: and says how many');
  // Where it is once it lies still: at the same place two frames on.
  const done = async () => {
    const at = () => {
      const key = [...document.querySelectorAll('#hint button')].find((b) => b.textContent === 'Done');
      const r = key?.getBoundingClientRect();
      return r && [r.x + r.width / 2, r.y + r.height / 2];
    };
    const was = at();
    await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
    const is = at();
    return was && is && was[0] === is[0] && was[1] === is[1] ? is : null;
  };
  const goes = await until(tab, done, Boolean, 'in space: a key on the screen goes on');
  await on(tab, () => {
    window.heard = [];
    for (const type of ['pointerdown', 'pointerup', 'pointercancel', 'contextmenu', 'click']) {
      window.addEventListener(type, (e) => window.heard.push(`${type} ${e.target.textContent?.slice(0, 12)} ${Math.round(e.timeStamp)}`), { capture: true });
    }
  });
  if (goes) await tab.tap(...goes);
  const moves = await until(tab, hint, (t) => t.includes('hold it by'), 'in space: to where Move holds them');
  check(moves.includes('hold it by'), `in space: what the key heard: ${await on(tab, () => window.heard.join(', '))}`);
  await tab.fingers(false);
  await tab.key('Escape');
  await tab.key('Escape');

  // R, after the origin of a turn: from the way back along x to the way along y.
  await on(tab, send, { do: 'run', id: 'rotate' });
  await tab.click(...(await on(tab, post, 1)));
  await until(tab, hint, (t) => t.startsWith('1 picked'), 'in space: a click on a post is what Rotate waits for');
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

  // A drag still turns the view, with a tool in hand.
  const [x, y] = await on(tab, middle, '#views');
  const look = () => JSON.stringify(window.pad.solids.stands());
  const was = await on(tab, look);
  await tab.drag([x, y], [x + 40, y + 15], [x + 80, y + 30]);
  check((await on(tab, look)) !== was && (await on(tab, parts)).length === 2, 'in space: a drag turns the view and takes no place');
} finally {
  await close();
}
