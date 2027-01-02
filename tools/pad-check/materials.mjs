// The window of the materials (4.6): a picked solid has one in two taps, 3D shows its colour at once, and what is changed of a
// material changes all that is of it.

import { writeFileSync } from 'node:fs';
import { check } from './common.mjs';
import { hands, on, ready, served, until, wait } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  window.pad.chrome.on.fx(pad.commit(pad.call({ id, args }))); // as the page does it for an agent
};
const book = () => JSON.parse(window.pad.pad.book());
const last = () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.meta.id === window.pad.pad.chrome().sheet).items.at(-1).meta.id;
/** The rows as they read, a star at what is picked; nothing while the window is shut. */
const reads = () => {
  const el = document.getElementById('materials');
  if (!el.checkVisibility()) return null;
  return [...el.querySelectorAll('.one')].map((r) => `${r.textContent}${r.ariaPressed === 'true' ? '*' : ''}`).join(', ');
};
/** Whom a tap is for, as the foot of the window says it. */
const foot = () => document.querySelector('#materials .f-about').textContent;
const press = (text) => [...document.querySelectorAll('#materials button')].find((b) => b.textContent.trim().startsWith(text) || b.title === text).click();
/** The large picture of the material that is open: how much of it is painted, and its darkest and lightest point. */
const pictured = () => {
  const canvas = document.querySelector('#materials .large canvas');
  const { data } = canvas.getContext('2d').getImageData(0, 0, canvas.width, canvas.height);
  let [n, dark, light] = [0, 765, 0];
  for (let i = 0; i < data.length; i += 4) {
    if (data[i + 3] < 255) continue;
    const sum = data[i] + data[i + 1] + data[i + 2];
    [n, dark, light] = [n + 1, Math.min(dark, sum), Math.max(light, sum)];
  }
  return { much: n / (canvas.width * canvas.height), dark, light };
};
/** Moves the slider of that name without letting it go. */
const moves = ([name, value]) => {
  const el = [...document.querySelectorAll('#materials .slider')].find((s) => s.textContent === name).querySelector('input');
  el.value = value;
  el.dispatchEvent(new Event('input', { bubbles: true }));
};
/** How many points of the picture are blue, left of the windows. */
const blue = async (png) => {
  const image = await createImageBitmap(await (await fetch(`data:image/png;base64,${png}`)).blob());
  const g = Object.assign(document.createElement('canvas'), { width: image.width, height: image.height }).getContext('2d');
  g.drawImage(image, 0, 0);
  const { data } = g.getImageData(0, 0, Math.floor(image.width * 0.6), image.height);
  let n = 0;
  for (let i = 0; i < data.length; i += 4) n += data[i + 2] > data[i] + 40 && data[i + 2] > data[i + 1] + 40;
  return n;
};
const shot = async (tab, name) => process.env[name] && writeFileSync(process.env[name], Buffer.from(await tab.shot(), 'base64'));

try {
  const tab = await browser.tab();
  await tab.still();
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  const middle = (q) => on(tab, (q) => {
    const r = document.querySelector(q).getBoundingClientRect();
    return [r.x + r.width / 2, r.y + r.height / 2];
  }, q);
  await on(tab, send, { do: 'mode', mode: 'sketch' });
  await until(tab, () => document.getElementById('materials-key').disabled, (is) => is, 'materials: a sketch has none, so its key is grey');
  await hands(tab, 'design');
  await on(tab, send, { do: 'new_figure', name: 'Room' });
  for (const [name, corners] of [['Block', [[0, 0], [3000, 3000]]], ['Post', [[9000, 0], [9300, 300]]]]) {
    await on(tab, call, 'rectangle', { corners });
    await on(tab, call, 'extrude', { outline: await on(tab, last), depth: 3000, holes: [], name });
  }
  await hands(tab, '3d');
  await until(tab, () => !window.pad.solids.stale && window.pad.solids.rows.filter((r) => r.places?.length).length, (n) => n === 2, 'materials: two solids stand in 3D');
  const parts = (await on(tab, book)).parts.map((p) => p.meta.id);

  // Its key stands between the one of the scenes and the one of Properties.
  const boxes = await on(tab, () => ['props-key', 'materials-key', 'scenes-key'].map((id) => document.getElementById(id).getBoundingClientRect().top));
  check(boxes[0] < boxes[1] && boxes[1] < boxes[2], `materials: its key is over the one of the scenes: ${boxes}`);
  await tab.click(...(await middle('#materials-key')));
  await until(tab, reads, (t) => t === '', 'materials: it opens, and nothing has a material yet');

  // From the library to what is picked; then two taps for the next one: the solid, and the material.
  await on(tab, send, { do: 'part', part: parts[0], place: 0 });
  await until(tab, foot, (t) => t === 'To 1 solid', 'materials: it says whom a tap is for');
  await on(tab, press, '+ Library');
  await until(tab, reads, (t) => t.startsWith('Painted steel, ') && t.split(', ').length === 25, 'materials: the library');
  await shot(tab, 'SHOT_LIBRARY');
  await on(tab, press, 'Copper');
  await until(tab, reads, (t) => t === 'Copper1*', 'materials: the project has it, and the picked solid is of it');
  await until(tab, foot, (t) => t === '1 solid: Copper', 'materials: the foot names what it is of now');
  await on(tab, send, { do: 'part', part: parts[1], place: 0 });
  await until(tab, reads, (t) => t === 'Copper1', 'materials: the other one is not');
  await tab.click(...(await middle('#materials .one')));
  await until(tab, reads, (t) => t === 'Copper2*', 'materials: two taps gave it to the other');

  // With nothing picked a tap shows where it is.
  await on(tab, send, { do: 'part' });
  await until(tab, foot, (t) => t === 'Nothing picked', 'materials: and that nothing is picked');
  await on(tab, press, 'Copper');
  await until(tab, () => window.pad.pad.chrome().looked?.length, (n) => n === 2, 'materials: with nothing picked its solids light up');
  await on(tab, press, 'Copper');
  await tab.mouse('mouseMoved', 600, 100);
  await until(tab, () => window.pad.pad.chrome().looked?.length ?? 0, (n) => n === 0, 'materials: and a second tap lets them go');

  // Another colour: all that is of it follows, in 3D at once.
  await on(tab, press, 'Change Copper');
  await until(tab, () => document.querySelector('#materials input[type=color]')?.value, (v) => /^#/.test(v ?? ''), 'materials: what can be changed of it');
  // Each name stands clear of its field, all fields in one line (V398).
  const lefts = await on(tab, () => [...document.querySelectorAll('#materials .change .field')].map((f) => {
    const [name, field] = [...f.children].map((c) => c.getBoundingClientRect());
    return [Math.round(field.left), field.left - name.left >= 60];
  }));
  check(lefts.length > 1 && lefts.every(([x, clear]) => clear && x === lefts[0][0]), `materials: the fields stand in line: ${JSON.stringify(lefts)}`);
  // Its picture: a ball in a light, which follows a slider while a hand still moves it; then a slab. The book waits till the hand lets go.
  const before = await on(tab, () => window.pad.pad.book());
  await on(tab, moves, ['Matt to glossy', 0]);
  const matt = await on(tab, pictured);
  check(matt.much > 0.6 && matt.much < 0.75 && matt.light > matt.dark + 60, `materials: a ball that is round: ${JSON.stringify(matt)}`);
  await on(tab, moves, ['Matt to glossy', 90]);
  const glossy = await on(tab, pictured);
  check(glossy.light > matt.light + 60, `materials: the light is mirrored in a glossy one: ${JSON.stringify([matt, glossy])}`);
  await shot(tab, 'SHOT');
  check(await on(tab, () => [...document.querySelectorAll('#materials *')].every((el) => el.scrollWidth <= el.clientWidth + 1 || getComputedStyle(el).overflowX === 'visible')), 'materials: nothing in it runs out at the side');
  await on(tab, moves, ['See through', 50]);
  check((await on(tab, pictured)).much === 0, 'materials: what is clear lets through what is behind it');
  for (const shape of ['cube', 'slab']) await on(tab, press, `Copper as a ${shape === 'cube' ? 'ball' : 'cube'}. Tap for a ${shape}`);
  await on(tab, moves, ['See through', 0]);
  const slab = await on(tab, pictured);
  check(slab.much > 0.3 && slab.much < 0.55, `materials: a slab: ${JSON.stringify(slab)}`);
  check((await on(tab, () => window.pad.pad.book())) === before, 'materials: nothing is changed while a hand moves it');
  check((await on(tab, blue, await tab.shot())) < 500, 'materials: nothing is blue before');
  await on(tab, () => {
    const el = document.querySelector('#materials input[type=color]');
    el.value = '#2040e0';
    el.dispatchEvent(new Event('change', { bubbles: true }));
  });
  await until(tab, () => JSON.parse(window.pad.pad.book()).materials[0].colour, (c) => c.toLowerCase() === '#2040e0', 'materials: the colour is the material’s');
  await on(tab, send, { do: 'run', id: 'zoom_fit' });
  let seen = 0;
  for (let i = 0; i < 40 && seen < 5000; i += 1) {
    await wait(100);
    seen = await on(tab, blue, await tab.shot());
  }
  await shot(tab, 'SHOT_BLUE');
  check(seen >= 5000, `materials: 3D shows it: ${seen} blue points`);
  check(await on(tab, () => [...document.querySelectorAll('#materials button')].find((x) => x.textContent === 'Remove').disabled), 'materials: what something is of stays');
  await on(tab, send, { do: 'undo' });
  await until(tab, () => JSON.parse(window.pad.pad.book()).materials[0].colour.toLowerCase(), (c) => c !== '#2040e0', 'materials: one undo takes the colour back');

  // Another one begins as it, and its settings are open; then it is put wherever the first one is, and one undo takes that back.
  await on(tab, press, 'Copy');
  await until(tab, reads, (t) => t === 'Copper2, Copper 20', 'materials: a copy, which nothing is of yet');
  await until(tab, () => document.querySelector('#materials .change input')?.value, (v) => v === 'Copper 2', 'materials: its settings are open');
  check(await on(tab, () => !document.querySelector('#materials .change select')), 'materials: nothing is of it, so there is nothing to replace');
  await on(tab, press, 'Change Copper');
  await on(tab, () => {
    const el = document.querySelector('#materials .change select');
    el.value = 'Copper 2';
    el.dispatchEvent(new Event('change', { bubbles: true }));
  });
  await until(tab, reads, (t) => t === 'Copper0, Copper 22', 'materials: it is put wherever the other was');
  await on(tab, send, { do: 'undo' });
  await until(tab, reads, (t) => t === 'Copper2, Copper 20', 'materials: in one step');
  await tab.key('5', 2);
  await until(tab, reads, (t) => t === null, 'materials: Ctrl 5 shuts it');
} finally {
  await close();
}
