// The building's grid (V228): laid once, it is on every plan and once in 3D, and its one layer hides it in both.

import { check } from './common.mjs';
import { on, post, ready, served, until, wait } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  pad.commit(pad.call({ id, args }));
};
const hint = () => document.querySelector('#hint span').textContent;
/** How many pieces of loose lines 3D draws. */
const lines = () => {
  const { solids } = window.pad;
  return solids.figures(false)?.length / 16;
};
/** The point of the screen, a few px beside the one that sees this place of the ground. */
const ground = ([x, y]) => {
  const { x: module, eye, json } = window.pad.solids;
  const { left, top, width, height } = eye.el.getBoundingClientRect();
  module.solid_look(eye.n);
  let best = [Infinity];
  for (let v = 100; v < height - 100; v += 3) {
    for (let u = 100; u < width - 100; u += 3) {
      const { through, eye: to } = json.call(window.pad.solids, module.solid_sight(u, v, 6)) ?? {};
      if (!to || to[2] <= 0) continue;
      const far = through[2] / to[2];
      const off = Math.hypot(through[0] - to[0] * far - x, through[1] - to[1] * far - y);
      if (off < best[0]) best = [off, left + u + 3, top + v];
    }
  }
  return best.slice(1);
};
/** How many px in the middle of the picture, where no button lies, are not paper: thin lines are drawn paler on one computer than on another. */
const inked = async (tab, name) => {
  await wait(300);
  const shot = await tab.shot();
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(`${process.env.SHOT}-${name}.png`, Buffer.from(shot, 'base64'));
  return on(tab, async (shot) => {
    const image = await createImageBitmap(await (await fetch(`data:image/png;base64,${shot}`)).blob());
    const flat = new OffscreenCanvas(image.width, image.height).getContext('2d');
    flat.drawImage(image, 0, 0);
    const { data } = flat.getImageData(image.width / 3, image.height / 4, image.width / 2, image.height / 2);
    let n = 0;
    for (let i = 0; i < data.length; i += 4) if (data[i] < 215) n += 1;
    return n;
  }, shot);
};

/** How long, in px, the pieces of the line through the second letter are, between the first two numbers. */
const pieces = async (tab) => {
  await wait(300);
  return on(tab, async (shot) => {
    const image = await createImageBitmap(await (await fetch(`data:image/png;base64,${shot}`)).blob());
    const flat = new OffscreenCanvas(image.width, image.height).getContext('2d');
    flat.drawImage(image, 0, 0);
    const { a, b, c, d, e, f } = new DOMMatrix(window.pad.pad.view());
    const at = (x, y) => [a * x + c * y + e, b * x + d * y + f];
    const [[from, y], [to]] = [at(400, 5000), at(5600, 5000)];
    const wide = Math.floor(to - from), { data } = flat.getImageData(from, y - 2, wide, 5);
    const ink = Array.from({ length: wide }, (_, x) => [0, 1, 2, 3, 4].some((v) => data[4 * (v * wide + x)] < 225));
    return ink.map((on) => (on ? '-' : ' ')).join('').split(/ +/).map((run) => run.length).slice(1, -1);
  }, await tab.shot());
};

/** The foot of its window: longer, hidden and shown, and deleted after a yes alone (V241). */
const foot = async (tab) => {
  const press = async (text) => {
    // The book changes before the window is drawn anew: a key pressed in between is gone before it is let go.
    const at = await on(tab, async (text) => {
      for (let i = 0; i < 2; i++) await new Promise(requestAnimationFrame);
      const key = [...document.querySelectorAll('#properties .tail button')].find((b) => b.textContent === text);
      const { left, top, width, height } = key?.getBoundingClientRect() ?? {};
      return key && [left + width / 2, top + height / 2];
    }, text);
    check(at, `grid: its window has the key ${text}`);
    if (at) await tab.click(...at);
  };
  const keys = () => [...document.querySelectorAll('#properties .tail button')].map((b) => b.textContent).join();
  const grid = () => JSON.parse(window.pad.pad.book()).grids.filter((g) => !g.meta.deleted)[0];
  await until(tab, keys, (t) => t === 'Shorter,Longer,Hide,Explode,Delete', 'grid: the foot of its window has its keys');
  await press('Longer');
  await until(tab, grid, (g) => g?.run_past === 15, 'grid: its lines run on longer');
  await press('Hide');
  await until(tab, keys, (t) => t === 'Shorter,Longer,Show,Explode,Delete', 'grid: hidden, its window shows it again');
  await press('Show');
  await until(tab, keys, (t) => t === 'Shorter,Longer,Hide,Explode,Delete', 'grid: and it is there again');
  await tab.key('Delete');
  check(await on(tab, grid), 'grid: the delete key leaves it');
  await press('Delete');
  await until(tab, keys, (t) => t === 'Keep it,Yes, delete', 'grid: its window asks first');
  if (process.env.SHOT) await inked(tab, 'asks');
  await press('Keep it');
  await until(tab, keys, (t) => t === 'Shorter,Longer,Hide,Explode,Delete', 'grid: and keeps it');
  await press('Delete');
  await until(tab, keys, (t) => t === 'Keep it,Yes, delete', 'grid: asked again, it asks again');
  await press('Yes, delete');
  await until(tab, () => JSON.parse(window.pad.pad.book()).grids.filter((g) => !g.meta.deleted).length, (n) => n === 0, 'grid: a yes deletes it');
  await on(tab, send, { do: 'undo' });
  check(await on(tab, grid), 'grid: one undo brings it back');
};

/** Explode in its window (G9): told first, then its lines are plain ones on every plan, a group on each. */
const apart = async (tab, at) => {
  const press = (text) => on(tab, (text) => [...document.querySelectorAll('#properties .tail button')].find((b) => b.textContent === text).click(), text);
  await press('Explode');
  const said = () => document.querySelector('#properties [role=alert]')?.textContent ?? '';
  await until(tab, said, (t) => t.startsWith('Explode the grid?') && t.includes('no longer goes along'), 'grid: Explode tells what it ends');
  if (process.env.SHOT) await inked(tab, 'explode');
  await press('Yes, explode');
  const pieces = () => {
    const { grids, sheets } = JSON.parse(window.pad.pad.book());
    const tied = sheets.map((s) => s.items.filter((i) => i.group && !i.meta.deleted)).filter((all) => all.length);
    return [grids.filter((g) => !g.meta.deleted).length, ...tied.map((all) => new Set(all.map((i) => i.group)).size)].join();
  };
  await until(tab, pieces, (t) => t === '0,1,1,1', 'grid: then it is a group of plain lines on each plan');
  if (process.env.SHOT) await inked(tab, 'exploded');
  // Restore (G10): one of its lines is picked, and it is the grid again.
  await tab.click(...at);
  await on(tab, send, { do: 'run', id: 'restore' });
  await until(tab, pieces, (t) => t === '1', 'grid: Restore builds it again from its lines');
  await on(tab, send, { do: 'undo' });
  await on(tab, send, { do: 'undo' });
  await until(tab, pieces, (t) => t === '1', 'grid: and one undo brings it back whole');
};

/** The building's floors in its window (V236): added there, and one that is higher takes the post under it along. */
const floors = async (tab) => {
  const told = () => [...document.querySelectorAll('#properties .grid-line[aria-label^="Floor "]')].map((r) => [...r.querySelectorAll('input')].map((i) => i.value).join(' ')).join();
  const deep = () => JSON.parse(window.pad.pad.book()).parts[0].depth;
  const type = async (field, text) => {
    await on(tab, (field) => {
      const all = [...document.querySelectorAll('#properties input')];
      const at = all.find((i) => i.title === field || i.closest('label')?.firstChild.textContent === field);
      at.scrollIntoView({ block: 'center' });
      at.focus();
      at.select();
    }, field);
    await tab.type(text);
    await tab.tabKey();
  };
  await type('Add floor', '0');
  await until(tab, told, (t) => t === 'Floor 0 0', 'grid: a floor is added in its window');
  await type('Add floor', '3000');
  await until(tab, told, (t) => t === 'Floor 1 3000,Floor 0 3000', 'grid: and the next over it');
  await type('Floor Floor 0, mm up to the next floor', '3300');
  await until(tab, told, (t) => t === 'Floor 1 3300,Floor 0 3300', 'grid: a floor is made higher');
  check((await on(tab, deep)) === 3300, 'grid: and the post under it grows');
  if (process.env.SHOT) await inked(tab, 'floors');
  await on(tab, send, { do: 'undo' });
  await until(tab, deep, (d) => d === 3000, 'grid: in one step');
};

/** On a plan a click on a line of the grid chooses it, and the properties window tells and changes it line by line (G7). */
/** A second grid beside the first, turned: a click takes the one it is on, and the window changes that one alone. */
const two = async (tab) => {
  await on(tab, call, 'grid', { grid: 'Annex', corner: [-4000, 0], turned: 90, steps_across: '6000', steps_up: '5000' });
  await on(tab, send, { do: 'run', id: 'zoom_all' });
  const press = async (x, y) =>
    tab.click(...(await on(tab, ([x, y]) => {
      const { a, b, c, d, e, f } = new DOMMatrix(window.pad.pad.view());
      return [a * x + c * y + e, b * x + d * y + f];
    }, [x, y])));
  const named = () => [...document.querySelectorAll('#properties label.field')].find((l) => l.firstChild.textContent === 'Name')?.querySelector('input').value;
  await press(12000, 2500);
  await until(tab, named, (name) => name === 'Grid', 'grid: of two, a click takes the one it is on');
  await press(-6500, 6000);
  await until(tab, named, (name) => name === 'Annex', 'grid: and of the other, that one');
  await on(tab, () => {
    const name = [...document.querySelectorAll('#properties label.field')].find((l) => l.firstChild.textContent === 'Name').querySelector('input');
    name.focus();
    name.select();
  });
  await tab.type('Barn');
  await tab.tabKey();
  const names = () => JSON.parse(window.pad.pad.book()).grids.filter((g) => !g.meta.deleted).map((g) => g.name ?? 'Grid').join();
  await until(tab, names, (n) => n === 'Grid,Barn', 'grid: a name is typed for that one alone');
  if (process.env.SHOT) await inked(tab, 'two');
  const asks = () => document.querySelector('#properties [title^="Delete"][title$=": asks first"]').click();
  await on(tab, asks);
  const said = () => document.getElementById('properties').textContent;
  await until(tab, said, (t) => t.includes('Delete Barn?'), 'grid: the question names it');
  // By hand: the key lays one more, from a corner of its own.
  await on(tab, send, { do: 'run', id: 'grid' });
  await until(tab, hint, (t) => t.includes('C lays one more grid'), 'grid: its command says how to lay one more');
  await on(tab, () => document.activeElement.blur()); // a letter typed in a window is the window's
  await tab.key('c');
  await until(tab, hint, (t) => t.includes('corner'), 'grid: New grid asks for a corner');
  for (let i = 0; i < 2; i += 1) await on(tab, send, { do: 'undo' });
  check((await on(tab, () => JSON.parse(window.pad.pad.book()).grids.filter((g) => !g.meta.deleted).length)) === 1, 'grid: two undos leave the first');
  await on(tab, send, { do: 'pick', tool: 'select' });
  await on(tab, send, { do: 'home' });
};

const window_ = async (tab) => {
  await on(tab, send, { do: 'mode', mode: 'design' });
  await on(tab, send, { do: 'pick', tool: 'select' });
  await on(tab, send, { do: 'home' });
  const at = await on(tab, () => {
    const { a, b, c, d, e, f } = new DOMMatrix(window.pad.pad.view());
    return [a * 12000 + c * 2500 + e, b * 12000 + d * 2500 + f];
  });
  await tab.click(...at);
  await until(tab, () => document.getElementById('props-key').hidden, (off) => off === false, 'grid: a click on a line chooses it');
  await on(tab, () => document.getElementById('props-key').click());
  const lines = () => [...document.querySelectorAll('#properties .grid-line')].map((r) => [...r.querySelectorAll('input')].map((i) => i.value).join(' ') + (r.querySelector('[aria-pressed=true]') ? '*' : '')).join();
  const said = await until(tab, lines, (t) => t.startsWith('1 0,2 7700,3 4300'), 'grid: its lines are told');
  // Typed, then Tab: the next field has the focus, though the rows are built anew.
  await on(tab, () => document.querySelector('#properties [title^="Line 3,"]').focus());
  await on(tab, () => document.activeElement.select());
  await tab.type('5000');
  await tab.tabKey();
  check((await on(tab, () => document.activeElement.title)) === 'Hold it where it is', 'grid: and Tab goes on to its next key');
  await until(tab, lines, (t) => t.startsWith('1 0,2 7700,3 5000,'), 'grid: a step is typed');
  await on(tab, () => document.querySelector('#properties [title="Hold it where it is"]').click());
  await until(tab, lines, (t) => t.startsWith('1 0*,2 7700'), 'grid: a line is held');
  if (process.env.SHOT) await inked(tab, 'window');
  // What is refused stays in its field, and the window says why.
  const size = () => {
    const f = [...document.querySelectorAll('#properties label.field')].find((l) => l.firstChild.textContent === 'Text size').querySelector('input');
    f.focus();
    f.select();
  };
  await on(tab, size);
  await tab.type('askew');
  await tab.tabKey();
  const wrong = () => {
    const f = document.querySelector('#properties .field.wrong');
    return f && [f.querySelector('input').value, f.parentElement.querySelector('[role=alert]').textContent];
  };
  const [stays, why] = (await until(tab, wrong, (w) => w?.[0] === 'askew', 'grid: a wrong value stays in its field')) ?? [];
  check(why?.length > 5, `grid: and the window says why: ${stays}, ${why}`);
  await on(tab, send, { do: 'undo' });
  await on(tab, send, { do: 'undo' });
  await tab.click(...at);
  await until(tab, lines, (t) => t === said, 'grid: each was one step');
  await floors(tab);
  // An undo lets go of what was chosen.
  await tab.click(...at);
  await until(tab, () => document.getElementById('props-key').hidden, (off) => off === false, 'grid: chosen again');
  await foot(tab);
  await tab.click(...at);
  await until(tab, () => document.getElementById('props-key').hidden, (off) => off === false, 'grid: chosen to be exploded');
  await apart(tab, at);
  await two(tab);
  await on(tab, send, { do: 'cancel' });
  await on(tab, send, { do: 'mode', mode: '3d' });
};

try {
  const tab = await browser.tab();
  await tab.size(1200, 900);
  await tab.open(url('ludwig'));
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Ground floor' });
  await on(tab, send, { do: 'new_figure', name: 'First floor' });
  const bare = await inked(tab, 'bare');
  await on(tab, call, 'grid', { steps_across: '3x6000 4500', steps_up: '2x5000' });
  await on(tab, send, { do: 'home' });
  const laid = await inked(tab, 'laid');
  check(laid > bare + 300, `grid: a plan shows it: ${bare} px drawn, then ${laid}`);
  // Dash and dot by turns, on a line finer than a px as well (V240).
  const runs = await pieces(tab);
  const mixed = runs.length > 4 && runs.every((l, i) => (l > 8) === (runs[0] > 8 === (i % 2 === 0)) && l > 0);
  check(mixed, `grid: its lines are dash and dot by turns: ${runs}`);
  await on(tab, send, { do: 'mode', mode: '3d' });
  await until(tab, lines, (n) => n > 100, 'grid: 3D shows it');
  // Its keys stand beside it, and one changes what is laid.
  await on(tab, send, { do: 'run', id: 'grid' });
  const keys = await on(tab, () => window.pad.pad.chrome().controls.join());
  check(keys === 'size,dash,colour', `grid: its keys are there: ${keys}`);
  const red = () => on(tab, () => JSON.parse(window.pad.pad.book()).grids[0].colour ?? '');
  await on(tab, send, { do: 'style', colour: '#c02020' });
  check((await red()) === '#c02020', 'grid: a colour goes on it at once');
  await on(tab, send, { do: 'undo' });
  check((await red()) === '', 'grid: and one undo takes it back');
  // The lines run on behind all else there is.
  const space = await inked(tab, 'space');
  check(space > 1000, `grid: and as far as they run: ${space} px`);
  // A post held by one crossing and put down by the next, each clicked a few px beside, goes one step to the bit.
  await on(tab, call, 'rectangle', { corners: [[1000, 1000], [1400, 1400]] });
  await on(tab, () => {
    const { pad, send } = window.pad;
    const outline = JSON.parse(pad.book()).sheets.find((s) => s.items.length).items[0].meta.id;
    send({ do: 'row', id: 'extrude', sheet: pad.chrome().sheet, args: { outline, depth: 3000, name: 'Post' } });
  });
  await until(tab, () => window.pad.solids.rows?.length, (n) => n === 1, 'grid: a post stands beside it');
  await on(tab, send, { do: 'run', id: 'move' });
  await on(tab, () => window.pad.solids.keys.zoom_all());
  await tab.click(...(await until(tab, post, Boolean, 'grid: the post is in sight', 0)));
  await until(tab, hint, (t) => t.startsWith('1 picked'), 'grid: the post is picked');
  await tab.key('Enter');
  for (const at of [[0, 5000], [6000, 5000]]) await tab.click(...(await on(tab, ground, at)));
  const stands = () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.items.length).items[0].body.start.join();
  await until(tab, stands, (at) => at === '7000,1000', 'grid: a click in 3D lands on a crossing');
  // A line laid under the post, then moved: said to be a column the post goes along, in the plan and in 3D.
  await on(tab, () => {
    const { pad, send } = window.pad;
    const part = JSON.parse(pad.book()).parts[0].meta.id;
    send({ do: 'row', id: 'describe', sheet: pad.chrome().sheet, args: { part, role: 'column' } });
  });
  const row = (args) => {
    const { pad, send } = window.pad;
    send({ do: 'row', id: 'grid', sheet: pad.chrome().sheet, args });
  };
  await on(tab, row, { grid_line: '2', stands: 7200 });
  check((await on(tab, stands)) === '7000,1000', 'grid: a line that comes to a post does not push it');
  await on(tab, row, { grid_line: '2', stands: 7700 });
  await until(tab, stands, (at) => at === '7500,1000', 'grid: a post goes along with its line');
  // And one stands on every crossing: five lines across, three up.
  await on(tab, () => {
    const { pad, send } = window.pad;
    const part = JSON.parse(pad.book()).parts[0].meta.id;
    send({ do: 'row', id: 'array', sheet: pad.chrome().sheet, args: { part, crossings: true } });
  });
  await until(tab, () => JSON.parse(window.pad.pad.book()).parts[0].places.length, (n) => n === 15, 'grid: a post stands on every crossing');
  await inked(tab, 'posts');
  await on(tab, send, { do: 'undo' });
  await window_(tab);
  await on(tab, call, 'layer', { layer: 'Grid', hidden: true });
  await until(tab, lines, (n) => n === 0, 'grid: its layer hides it in 3D');
  await on(tab, send, { do: 'mode', mode: 'design' });
  check((await inked(tab, 'hidden')) === 0, 'grid: and on the plan');
} finally {
  await close();
}
