// The scenes (4.4): kept views in a window of their own, in the order a person gives them; a show of five by the arrow keys. A
// save is one step to undo, a move is none.

import { writeFileSync } from 'node:fs';
import { check } from './common.mjs';
import { on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  window.pad.chrome.on.fx(pad.commit(pad.call({ id, args }))); // as the page does it for an agent
};
const last = () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Room').items.at(-1).meta.id;
/** The rows as they read, a star at the one in sight and a tilde at the one the view was moved from; nothing while it is shut. */
const reads = () => {
  const el = document.getElementById('scenes');
  if (!el.checkVisibility()) return null;
  return [...el.querySelectorAll('[data-is]')].map((r) => `${r.dataset.is}${r.querySelector('.one').ariaPressed === 'true' ? '*' : ''}${r.querySelector('.both .does') ? '~' : ''}`).join();
};
const kept = () => (JSON.parse(window.pad.pad.book()).eyes ?? []).map((e) => `${e.name} ${Math.round(e.stand.turn)}`).join();
/** Degrees the eye stands round the model. */
const stands = () => Math.round(window.pad.solids.stands().turn);
const resting = () => !window.pad.solids.stale && !window.pad.solids.trips.on?.size;
const middle = (selector, text) => {
  const b = [...document.querySelectorAll(selector)].find((b) => !text || b.textContent === text || b.title === text)?.getBoundingClientRect();
  return b && [b.x + b.width / 2, b.y + b.height / 2];
};
/** How many colours the picture of a scene has. */
const painted = () => [...document.querySelectorAll('#scenes canvas')].map((c) => new Set(new Uint32Array(c.getContext('2d').getImageData(0, 0, c.width, c.height).data.buffer)).size);
const shot = async (tab, name) => process.env.SHOT && writeFileSync(`${process.env.SHOT}-${name}.png`, Buffer.from(await tab.shot(), 'base64'));

try {
  const tab = await browser.tab();
  await tab.still();
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  const press = async (selector, text) => tab.click(...(await until(tab, middle, Boolean, `scenes: ${selector} ${text ?? ''} is there`, selector, text)));
  const shows = (want, what) => until(tab, reads, (is) => is === want, `scenes: ${what}: ${want}`);
  const turned = (want, what) => until(tab, stands, (is) => is === want, `scenes: ${what}: ${want}`);

  await on(tab, send, { do: 'mode', mode: 'sketch' });
  await until(tab, () => document.getElementById('scenes-key').disabled, Boolean, 'scenes: a sketch has none, so its key is grey');
  await on(tab, send, { do: 'mode', mode: 'design' });
  await on(tab, send, { do: 'new_figure', name: 'Room' });
  await on(tab, call, 'rectangle', { corners: [[0, 0], [4000, 2000]] });
  await on(tab, call, 'extrude', { outline: await on(tab, last), depth: 2700, holes: [], name: 'Block' });
  const stand = (turn) => ({ middle: [2000, 1000, 1300], turn, tilt: 20, height: 7000, perspective: true });
  for (const [name, turn] of [['Street', 10], ['Garden', 60], ['Court', 110], ['Roof', 160]]) await on(tab, call, 'view', { kept: name, stand: stand(turn) });
  await on(tab, send, { do: 'mode', mode: '3d' });
  await until(tab, () => window.pad.solids.rows.length, (n) => n === 1, 'scenes: the block stands');

  // From the top, the owner's order (V396, V402).
  const tops = await on(tab, () => ['props', 'choose', 'materials', 'scenes', 'assist', 'ai', 'line'].map((k) => document.getElementById(`${k}-key`).getBoundingClientRect().top));
  check(tops.every((y, i) => !i || y > tops[i - 1] + 20), `scenes: the keys at the right stand in their order: ${tops}`);
  await tab.key('6', 2);
  await shows('Street,Garden,Court,Roof', 'Ctrl 6 opens them');
  await until(tab, painted, (n) => n.length === 4 && n.every((c) => c > 3), 'scenes: each has a small picture');

  // A tap goes there. Moved, it is no scene any more, and nothing was changed; Save makes it one again, in one step.
  await press('#scenes [data-is=Garden] .one');
  await shows('Street,Garden*,Court,Roof', 'one is in sight');
  await turned(60, 'it looks from there');
  await until(tab, resting, Boolean, 'scenes: it came to rest');
  const was = await on(tab, () => window.pad.pad.book());
  await on(tab, () => (window.pad.solids.move(0, 60, 0), true));
  await shows('Street,Garden~,Court,Roof', 'moved, it can be saved');
  const now = await on(tab, stands);
  check(now !== 60 && (await on(tab, () => window.pad.pad.book())) === was, `scenes: a move is no step: ${now}`);
  await shot(tab, 'moved');
  await press('#scenes [data-is=Garden] .does', 'Save');
  await shows('Street,Garden*,Court,Roof', 'saved, it is in sight again');
  check((await on(tab, kept)) === `Street 10,Garden ${now},Court 110,Roof 160`, 'scenes: from now on it is so');
  await on(tab, send, { do: 'undo' });
  await until(tab, kept, (k) => k === 'Street 10,Garden 60,Court 110,Roof 160', 'scenes: one undo takes the save back');

  // A new one, by the name that is typed.
  await press('#scenes .f-last .does', '+ View');
  await tab.type('Corner');
  await tab.key('Enter');
  await shows('Street,Garden,Court,Roof,Corner*', 'a new one is the last');

  // Sorted by dragging, by keys and by the arrows beside its name.
  const [from, to] = [await on(tab, middle, '#scenes [data-is=Corner] .one span'), await on(tab, middle, '#scenes [data-is=Street] .one span')];
  await tab.drag(from, to);
  await shows('Corner*,Street,Garden,Court,Roof', 'dragged onto the first it is the first');
  await press('#scenes [data-is=Roof] .ib');
  await press('#scenes .change button', 'Up');
  await shows('Corner*,Street,Garden,Roof,Court', 'one place earlier');
  await on(tab, () => {
    const field = document.querySelector('#scenes .change input');
    field.focus();
    field.value = 'Sky';
    field.blur();
  });
  await shows('Corner*,Street,Garden,Sky,Court', 'by another name');
  await shot(tab, 'list');

  // A real full screen stops this browser's answers; the show is the same without.
  await on(tab, () => void (Element.prototype.requestFullscreen = () => Promise.reject(new Error('none here'))));
  // The show: five by the arrow keys, no key in sight; turned in between, the next is still the next.
  await press('#scenes [data-is=Street] .one');
  await turned(10, 'the second');
  await press('#scenes .f-last .does', 'Show');
  await until(tab, () => document.body.classList.contains('presenting'), Boolean, 'scenes: the show has no keys');
  const goes = async (k, want) => {
    await tab.key(k);
    await until(tab, () => window.pad.solids.eye.kept, (is) => is === want, `scenes: ${k} goes to ${want}`);
  };
  await goes('ArrowLeft', 'Corner');
  await goes('ArrowLeft', 'Corner');
  for (const name of ['Street', 'Garden', 'Sky']) await goes('ArrowRight', name);
  await turned(160, 'and it looks from there');
  await until(tab, resting, Boolean, 'scenes: it came to rest again');
  await on(tab, () => (window.pad.solids.move(0, 60, 0), true));
  await goes('ArrowRight', 'Court');
  await goes('ArrowRight', 'Court');
  await turned(110, 'the last stays');
  const steps = await on(tab, kept);
  await tab.key('Escape');
  await until(tab, () => !document.body.classList.contains('presenting'), Boolean, 'scenes: Escape ends it');
  await on(tab, send, { do: 'undo' });
  await until(tab, kept, (k) => k !== steps && k.includes('Roof'), 'scenes: and the last step is the new name, not the show');
  await shows('Corner,Street,Garden,Roof,Court*', 'and the list is back');
  await press('#scenes [data-is=Court] .ib');
  await press('#scenes .change button', 'Remove');
  await shows('Corner,Street,Garden,Roof', 'one is removed');
  await tab.key('6', 2);
  await shows(null, 'Ctrl 6 shuts them');
} finally {
  await close();
}
