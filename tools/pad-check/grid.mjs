// The building's grid (V228): laid once, it is on every plan and once in 3D, and its one layer hides it in both.

import { check } from './common.mjs';
import { grid as gridWindow, hands, on, post, ready, served, until, wait } from './page.mjs';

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
  const bytes = solids.figures(false);
  return bytes && (bytes.length - 4) / 16; // no area is among them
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

/** How long, in px, the pieces of the line through the second letter are, between the second number and the third: the letter's name stands before them. */
const pieces = async (tab) => {
  await wait(300);
  return on(tab, async (shot) => {
    const image = await createImageBitmap(await (await fetch(`data:image/png;base64,${shot}`)).blob());
    const flat = new OffscreenCanvas(image.width, image.height).getContext('2d');
    flat.drawImage(image, 0, 0);
    const { a, b, c, d, e, f } = new DOMMatrix(window.pad.pad.view());
    const at = (x, y) => [a * x + c * y + e, b * x + d * y + f];
    const [[from, y], [to]] = [at(6400, 5000), at(11600, 5000)];
    const wide = Math.floor(to - from), { data } = flat.getImageData(from, y - 2, wide, 5);
    const ink = Array.from({ length: wide }, (_, x) => [0, 1, 2, 3, 4].some((v) => data[4 * (v * wide + x)] < 225));
    return ink.map((on) => (on ? '-' : ' ')).join('').split(/ +/).map((run) => run.length).slice(1, -1);
  }, await tab.shot());
};

/** Points at the foot of its window, so that it opens where it is folded. */
const point = async (tab) => {
  await tab.mouse('mouseMoved', ...(await on(tab, () => {
    const { left, bottom } = document.getElementById('grid').getBoundingClientRect();
    return [left + 60, bottom - 16];
  })));
  await until(tab, () => document.getElementById('grid').classList.contains('open'), Boolean, 'grid: its window opens under the pointer');
};

/** Presses the key of its window that says `text`. */
const press = async (tab, text) => {
  await point(tab);
  // The book changes before the window is drawn anew: a key pressed in between is gone before it is let go.
  const at = await on(tab, async (text) => {
    for (let i = 0; i < 2; i++) await new Promise(requestAnimationFrame);
    const key = [...document.querySelectorAll('#grid button')].find((b) => b.textContent === text && b.offsetParent);
    key?.scrollIntoView({ block: 'nearest' });
    // A window that grows is still moving.
    await Promise.all(document.getElementById('grid').getAnimations({ subtree: true }).map((a) => a.finished.catch(() => {})));
    const { left, top, width, height } = key?.getBoundingClientRect() ?? {};
    return key && [left + width / 2, top + height / 2];
  }, text);
  check(at, `grid: its window has the key ${text}`);
  if (at) await tab.click(...at);
};

/** How far its lines go past what is built (V477), in metres under Look. */
const clear = async (tab) => {
  const set = () => JSON.stringify(JSON.parse(window.pad.pad.book()).grids.filter((g) => !g.meta.deleted)[0].run_clear ?? null);
  const shows = () => [...document.querySelectorAll('#grid label.field')].find((l) => l.textContent.startsWith('Clear'))?.querySelector('input').value;
  await until(tab, shows, (v) => v === 'Auto', 'grid: by itself its lines go clear of what is built');
  for (const [typed, has, says] of [['2,5', '[2500,2500,2500,2500]', '2.5'], ['1, 2, 3, 4', '[1000,2000,3000,4000]', '1, 2, 3, 4']]) {
    await type(tab, 'Clear', typed);
    await until(tab, set, (v) => v === has, `grid: typed in metres, ${typed}`);
    await until(tab, shows, (v) => v === says, `grid: and said in metres, ${says}`);
  }
  await type(tab, 'Clear', 'far');
  await until(tab, () => document.querySelector('#grid [role=alert]')?.textContent ?? '', (t) => t.includes('Auto'), 'grid: what is no distance is refused');
  await type(tab, 'Clear', 'auto');
  await until(tab, set, (v) => v === 'null', 'grid: and by itself again');
};

/** Hidden and shown at its foot, and deleted under Look after a yes alone (V241). */
const whole = async (tab) => {
  const keys = () => [...document.querySelectorAll('#grid .actions button')].map((b) => b.textContent).join();
  const grid = () => JSON.parse(window.pad.pad.book()).grids.filter((g) => !g.meta.deleted)[0];
  const hidden = () => Boolean(JSON.parse(window.pad.pad.book()).layers.find((l) => l.name === 'Grid').hidden);
  await press(tab, '1–5');
  await press(tab, 'Shown');
  await until(tab, hidden, (is) => is, 'grid: its window hides it');
  await press(tab, 'Shown');
  await until(tab, hidden, (is) => !is, 'grid: and shows it again');
  await press(tab, 'Look');
  if (process.env.SHOT) await inked(tab, 'look');
  await until(tab, keys, (t) => t === 'Explode,Delete', 'grid: under Look stands what is done with all of it');
  await clear(tab);
  await press(tab, 'Solid');
  await until(tab, () => JSON.parse(window.pad.pad.book()).grids[0].dash, (d) => d === 'solid', 'grid: its lines are solid');
  await on(tab, send, { do: 'undo' });
  await press(tab, 'Delete');
  await until(tab, keys, (t) => t === 'Keep it,Yes, delete', 'grid: its window asks first');
  if (process.env.SHOT) await inked(tab, 'asks');
  await press(tab, 'Keep it');
  await until(tab, keys, (t) => t === 'Explode,Delete', 'grid: and keeps it');
  await press(tab, 'Delete');
  await until(tab, keys, (t) => t === 'Keep it,Yes, delete', 'grid: asked again, it asks again');
  await press(tab, 'Yes, delete');
  await until(tab, () => JSON.parse(window.pad.pad.book()).grids.filter((g) => !g.meta.deleted).length, (n) => n === 0, 'grid: a yes deletes it');
  await until(tab, () => document.querySelector('#grid .f-last').textContent, (t) => t === 'Make a grid', 'grid: without one its window offers to make it');
  if (process.env.SHOT) await inked(tab, 'empty');
  await on(tab, send, { do: 'undo' });
  check(await on(tab, grid), 'grid: one undo brings it back');
};

/** Explode in its window (G9): told first, then its lines are plain ones on every plan, a group on each. */
const apart = async (tab, at) => {
  await press(tab, 'Look');
  await press(tab, 'Explode');
  const said = () => document.querySelector('#grid [role=alert]')?.textContent ?? '';
  await until(tab, said, (t) => t.startsWith('Explode the grid?') && t.includes('no longer goes along'), 'grid: Explode tells what it ends');
  if (process.env.SHOT) await inked(tab, 'explode');
  await press(tab, 'Yes, explode');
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

/** Types into the field of its window that is called so, and leaves it. */
const type = async (tab, field, text, tries = 3) => {
  const there = await on(tab, async (field) => {
    for (let i = 0; i < 2; i++) await new Promise(requestAnimationFrame);
    const at = [...document.querySelectorAll('#grid input')].find((i) => i.title === field || i.closest('label')?.firstChild.textContent === field);
    at?.scrollIntoView({ block: 'nearest' });
    at?.focus();
    at?.select();
    return Boolean(at);
  }, field);
  check(there, `grid: its window has the field ${field}`);
  await tab.type(text);
  // On a busy computer the window may be drawn anew between the two, and the caret is gone.
  const stands = await on(tab, (text) => document.activeElement.value === text, text);
  if (!stands && tries) return type(tab, field, text, tries - 1);
  await tab.tabKey();
};

/** The building's floors in its window (V236): added there, and one that is higher takes the post under it along. */
const floors = async (tab) => {
  const told = () => [...document.querySelectorAll('#grid .floor')].map((r) => [r.firstChild.textContent, ...[...r.querySelectorAll('input')].map((i) => i.value || '-')].join(' ').replace(/\u00a0/g, '')).join();
  const deep = () => JSON.parse(window.pad.pad.book()).parts[0].depth;
  await press(tab, 'Floors');
  await press(tab, 'Add floor');
  await until(tab, told, (t) => t === '0 Floor 0 -', 'grid: a floor is added in its window');
  await press(tab, 'Add floor');
  await until(tab, told, (t) => t === '1 Floor 1 -,0 Floor 0 3000', 'grid: and the next over it');
  await type(tab, 'Floor 0, mm up to Floor 1', '3300');
  await until(tab, told, (t) => t === '1 Floor 1 -,0 Floor 0 3300', 'grid: a floor is made higher');
  check((await on(tab, deep)) === 3300, 'grid: and the post under it grows');
  if (process.env.SHOT) await inked(tab, 'floors');
  await on(tab, send, { do: 'undo' });
  await until(tab, deep, (d) => d === 3000, 'grid: in one step');
};

/** A second grid beside the first, turned: a click takes the one it is on, and the window changes that one alone. */
const two = async (tab) => {
  await on(tab, call, 'grid', { grid: 'Annex', corner: [-4000, 0], turned: 90, steps_across: '6000', steps_up: '5000' });
  await on(tab, send, { do: 'run', id: 'zoom_all' });
  // On a busy computer a window that folds may still be over the place.
  const pick = async (x, y) =>
    tab.click(...(await until(tab, ([x, y]) => {
      const { a, b, c, d, e, f } = new DOMMatrix(window.pad.pad.view());
      const at = [a * x + c * y + e, b * x + d * y + f];
      return document.elementFromPoint(...at)?.localName === 'canvas' ? at : null;
    }, Boolean, 'grid: the place on the drawing is free', [x, y])));
  const named = () => [...document.querySelectorAll('#properties label.field')].find((l) => l.firstChild.textContent === 'Name')?.querySelector('input').value;
  await pick(12000, 2500);
  await until(tab, named, (name) => name === 'Grid', 'grid: of two, a click takes the one it is on');
  await pick(-6500, 6000);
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
  await until(tab, () => document.querySelector('#grid select').selectedOptions[0].textContent, (n) => n === 'Barn', 'grid: its own window goes along with what is chosen');
  await press(tab, 'Look');
  await press(tab, 'Delete');
  const said = () => document.getElementById('grid').textContent;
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
  await hands(tab, 'design');
  await on(tab, send, { do: 'pick', tool: 'select' });
  await on(tab, send, { do: 'home' });
  const at = await on(tab, () => {
    const { a, b, c, d, e, f } = new DOMMatrix(window.pad.pad.view());
    return [a * 12000 + c * 7500 + e, b * 12000 + d * 7500 + f]; // over the windows
  });
  await tab.click(...at);
  await until(tab, () => document.getElementById('props-key').disabled, (off) => off === false, 'grid: a click on a line chooses it');
  await on(tab, () => document.getElementById('props-key').click());
  await gridWindow(tab);
  const rows = () => [...document.querySelectorAll('#grid .side.at .grid-line')].map((r) => `${r.querySelector('.named').firstChild.textContent} ${r.querySelector('input').value}${r.querySelector('[aria-pressed=true]') ? '*' : ''}`).join().replace(/\u00a0/g, '');
  const said = await until(tab, rows, (t) => t === '2 7700,3 4300,4 6000,5 4500', 'grid: its lines are told');
  // Typed, then Tab: the next field has the focus, though the rows are built anew.
  await type(tab, '3, mm from the line before', '7700');
  await until(tab, rows, (t) => t === '2–3 2 × 7700,4 6000,5 4500', 'grid: equal steps share a row');
  check((await on(tab, () => document.activeElement.closest('#grid') !== null)), 'grid: and Tab stays in the window');
  if (process.env.SHOT) await inked(tab, 'window');
  await on(tab, () => document.querySelector('#grid .named[aria-expanded]').click());
  await until(tab, rows, (t) => t === '2–3 2 × 7700,2 7700,3 7700,4 6000,5 4500', 'grid: a row is spread');
  await on(tab, () => document.querySelector('#grid [aria-label="Lock line 3"]').click());
  await until(tab, rows, (t) => t === '2–3 2 × 7700,2 7700,3 7700*,4 6000,5 4500', 'grid: a line is locked');
  await type(tab, '2, mm from the line before', '7000');
  await until(tab, rows, (t) => t === '2 7000,3 8400*,4 6000,5 4500', 'grid: a locked line stays where it is');
  await type(tab, '5, mm from the line before', '2 × 4000');
  await until(tab, rows, (t) => t === '2 7000,3 8400*,4 6000,5–6 2 × 4000', 'grid: two at once');
  if (process.env.SHOT) await inked(tab, 'locked');
  await on(tab, () => document.querySelector('#grid [aria-label="Remove line 2"]').click());
  await until(tab, rows, (t) => t === '2 15400*,3 6000,4–5 2 × 4000', 'grid: one goes, the others stay, their names close up');
  await press(tab, 'A–C');
  await until(tab, rows, (t) => t === 'B–C 2 × 5000', 'grid: the letters');
  await press(tab, 'Add line');
  await until(tab, rows, (t) => t === 'B–D 3 × 5000', 'grid: one more after the last');
  for (let i = 0; i < 6; i += 1) await on(tab, send, { do: 'undo' });
  await press(tab, '1–5');
  const refused = () => document.querySelector('#grid .side.at [role=alert]')?.textContent;
  await type(tab, '3, mm from the line before', 'wide');
  await until(tab, refused, (t) => t === 'Not a distance. Try 7200 or 3 × 7200.', 'grid: what is no distance is refused with what would be one');
  await type(tab, '3, mm from the line before', '0');
  await until(tab, refused, (t) => t === 'Two lines cannot lie on each other. Try 4300.', 'grid: neither do two lie on each other');
  if (process.env.SHOT) await inked(tab, 'wrong');
  await type(tab, '3, mm from the line before', '4300');
  await until(tab, rows, (t) => t === said, 'grid: each was one step');
  // A grid of before, whose lines go so far on paper, still says so.
  await on(tab, call, 'grid', { run_past: 10 });
  // What is refused stays in its field, and the window says why. An undo let go of what was chosen.
  await tab.click(...at);
  await until(tab, () => document.querySelector('#properties.on') !== null, Boolean, 'grid: chosen again');
  const size = () => {
    const f = [...document.querySelectorAll('#properties label.field')].find((l) => l.firstChild.textContent === 'Past the end').querySelector('input');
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
  await floors(tab);
  await whole(tab);
  await apart(tab, at);
  await two(tab);
  await on(tab, send, { do: 'cancel' });
  await hands(tab, '3d');
};

try {
  const tab = await browser.tab();
  await tab.size(1200, 900);
  await tab.open(url());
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
  await hands(tab, '3d');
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
  await until(tab, hint, (t) => t.startsWith('1 part'), 'grid: the post is picked');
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
  await hands(tab, 'design');
  // The two windows lie over the plan here: they go first.
  await on(tab, () => document.querySelectorAll('#grid.on [aria-label^=Close], #layers.on [aria-label^=Close]').forEach((b) => b.click()));
  await wait(300);
  check((await inked(tab, 'hidden')) === 0, 'grid: and on the plan');
} finally {
  await close();
}
