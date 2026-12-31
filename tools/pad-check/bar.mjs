// Bar in a real browser (OC15a): each of its numbers has a field beside the key, two clicks make a leaning tube, 3D
// measures it, and a lattice by one call stands beside it.

import { check } from './common.mjs';
import { hands, on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
const hint = () => document.querySelector('#hint span').textContent;
/** The fields beside the key, `name value`, in their order. */
const numbers = () => [...document.querySelectorAll('#hint .number input')].filter((f) => f.checkVisibility()).map((f) => `${f.title} ${f.value}`).join(' · ');
const field = (name) => {
  const f = [...document.querySelectorAll('#hint .number input')].find((i) => i.title.startsWith(name));
  f.select();
  const r = f.getBoundingClientRect();
  return [r.x + r.width / 2, r.y + r.height / 2];
};
/** The middle of a field once it stands still and nothing lies over it: beside its key it moves as long as the keys take their places. */
const still = async (name) => {
  const find = () => {
    const f = [...document.querySelectorAll('#hint .number input')].find((i) => i.title.startsWith(name));
    const r = f.getBoundingClientRect();
    const at = [r.x + r.width / 2, r.y + r.height / 2];
    return document.elementFromPoint(...at) === f && at;
  };
  const was = find();
  await new Promise((done) => setTimeout(done, 120));
  const now = find();
  return was && now && was.join() === now.join() && now;
};
const facts = () => {
  const all = document.createElement('div');
  all.innerHTML = window.pad.solids.rows.map((r) => window.pad.solids.row(r)).join(' ');
  return all.textContent;
};
/** A point of the figure, in model mm, on the screen. */
const place = (x, y) => {
  const m = window.pad.pad.view();
  const r = document.getElementById('pad').getBoundingClientRect();
  return [r.left + m[0] * x + m[2] * y + m[4], r.top + m[1] * x + m[3] * y + m[5]];
};
const shot = async (tab, name) => {
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(`${process.env.SHOT}.${name}.png`, Buffer.from(await tab.shot(), 'base64'));
};

try {
  const tab = await browser.tab();
  await tab.size(1200, 900);
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Frame' });
  await on(tab, call, 'line', { refs: [[0, 0], [4000, 0]] });
  // A climb in 24 pieces of one length, by one call: one part.
  const climb = Array.from({ length: 25 }, (_, i) => [2000 * Math.cos(i / 4), 5000 + 2000 * Math.sin(i / 4), 125 * i]);
  await on(tab, call, 'bar', { radius: 60, name: 'Climb', lines: [climb] });
  await on(tab, send, { do: 'home' });
  await on(tab, send, { do: 'pick', tool: 'bar' });
  await until(tab, hint, (t) => t.startsWith('Round: pick where it starts'), 'bar: the hint says the section and asks where it starts');
  // Without a bend each two places are a bar of their own.
  const start = 'Radius, mm 50 · Start height, mm 0 · End height, mm  · Height, mm 3000 · Bend, mm ';
  check((await on(tab, numbers)) === start, `bar: each number has its field: ${await on(tab, numbers)}`);
  await on(tab, send, { do: 'cycle' });
  await until(tab, numbers, (t) => t === start.replace(' · ', ' · Wall, mm 5 · '), 'bar: a tube has a wall');
  for (const [name, n] of [['Radius', '100'], ['Wall', '10'], ['End height', '3000']]) {
    await tab.click(...(await until(tab, still, Boolean, `bar: the field ${name} stands still under the pointer`, name)));
    await on(tab, field, name);
    await tab.type(n);
  }
  check((await on(tab, numbers)) === 'Radius, mm 100 · Wall, mm 10 · Start height, mm 0 · End height, mm 3000 · Height, mm 3000 · Bend, mm ', `bar: they are typed: ${await on(tab, numbers)}`);
  const made = await on(tab, () => JSON.parse(window.pad.pad.book()).parts.length);
  check(made === 1 && (await on(tab, hint)).startsWith('Tube: pick where it starts'), `bar: a click on a field is none on the drawing: ${made} parts, ${await on(tab, hint)}`);
  await shot(tab, 'fields');
  // Both ends of the line, which the pick is drawn to.
  await tab.click(...(await on(tab, place, 0, 0)));
  await until(tab, hint, (t) => t.includes('Pick where it ends'), 'bar: then where it ends');
  await tab.click(...(await on(tab, place, 4000, 0)));
  await until(tab, () => document.getElementById('toast').textContent, (t) => /Part 2 is made/.test(t), 'bar: the part is made');
  // A click that went elsewhere is told here by its place, not by a volume later.
  const stands = await on(tab, () => { const { places: [p], depth } = JSON.parse(window.pad.pad.book()).parts.at(-1); return [p.origin, p.u, p.v, depth].flat().map((n) => Math.round(n * 1000) / 1000).join(); });
  check(stands === '0,0,0,0,1,0,-0.6,0,0.8,5000', `bar: it goes from one end of the line to the other: ${stands}, the view ${await on(tab, () => window.pad.pad.view().join())}`);
  await hands(tab, '3d');
  // π (100² − 90²) × 5000 mm³.
  const said = await until(tab, facts, (t) => /0\.0298/.test(t), 'bar: 3D measures the leaning tube');
  check(/Climb in 24 places/.test(said.replace(/\s+/g, ' ')), `bar: the climb is one part in 24 places: ${said.slice(0, 200)}`);
  check(said.split('The solid passed its checks').length === 3, `bar: both passed their checks: ${said}`);
  await shot(tab, '3d');

  // The other way takes an outline: no radius to type, and the fields that are left keep their numbers.
  await hands(tab, 'design');
  await on(tab, send, { do: 'pick', tool: 'bar' });
  await until(tab, hint, (t) => t.startsWith('Tube'), 'bar: the last section stays');
  await on(tab, send, { do: 'cycle' });
  await until(tab, numbers, (t) => t.startsWith('Width, mm 50 · Depth, mm 100 · '), 'bar: a rectangle has two sides');
  await on(tab, send, { do: 'cycle' });
  await until(tab, numbers, (t) => t === 'Start height, mm 0 · End height, mm  · Height, mm 3000 · Bend, mm ', 'bar: an outline has no radius, and the height of an end was for one bar');
  await until(tab, hint, (t) => t.startsWith('Outline: pick it'), 'bar: it is picked first');
  await on(tab, send, { do: 'pick', tool: 'select' });
  await until(tab, numbers, (t) => t === '', 'bar: and none is left beside another tool');
} finally {
  await close();
}
