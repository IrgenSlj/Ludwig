// Walks (4.5): a scene that goes along a line that is picked, by hand and in one call; it says what it goes through, follows its line,
// and goes through other scenes too.

import { writeFileSync } from 'node:fs';
import { check } from './common.mjs';
import { on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  window.pad.chrome.on.fx(pad.commit(pad.call({ id, args }))); // as the page does it for an agent
};
const views = (asked) => JSON.parse(window.pad.answer(JSON.stringify({ ask: 'views', ...asked })));
const last = () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Room').items.at(-1).meta.id;
/** A point of the sheet drawn on, on the screen. */
const at = (x, y) => {
  const r = document.querySelector('#pad').getBoundingClientRect(), v = window.pad.pad.view();
  return [r.left + v[4] + (v[0] * x + v[2] * y), r.top + v[5] + (v[1] * x + v[3] * y)];
};
const middle = (selector, text) => {
  const el = [...document.querySelectorAll(selector)].find((b) => !text || b.textContent === text);
  el?.scrollIntoView({ block: 'nearest' });
  const b = el?.getBoundingClientRect();
  return b && [b.x + b.width / 2, b.y + b.height / 2];
};
/** The row of a walk, as it reads. */
const reads = (name) => document.querySelector(`#scenes [data-is="${name}"]`)?.innerText.replace(/\s+/g, ' ').trim();
/** Where the eye stands, m along x and y, and whether it is still on its way. */
const eye = () => {
  const { solids } = window.pad;
  const { middle: m, turn, tilt } = solids.stands();
  return { x: Math.round(m.x ?? m[0]) / 1000, y: Math.round(m.y ?? m[1]) / 1000, turn, tilt, on: Boolean(solids.stale || solids.trips.on?.size), kept: solids.eye?.kept };
};
/** The way of the middle of the view until it rests, one for each picture. */
const gone = () =>
  new Promise((ok) => {
    const { solids } = window.pad;
    const seen = [];
    const look = () => {
      const { middle: m } = solids.stands();
      seen.push(Math.round(m.x ?? m[0]) / 1000);
      solids.trips.on.size && seen.length < 1500 ? requestAnimationFrame(look) : ok(seen);
    };
    look();
  });
const shot = async (tab, name) => process.env.SHOT && writeFileSync(`${process.env.SHOT}-${name}.png`, Buffer.from(await tab.shot(), 'base64'));

try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  const press = async (selector, text) => tab.click(...(await until(tab, middle, Boolean, `walks: ${selector} ${text ?? ''} is there`, selector, text)));
  const row = (name, want, what) => until(tab, reads, (is) => want.test(is ?? ''), `walks: ${what}: ${want}`, name);

  await on(tab, send, { do: 'mode', mode: 'design' });
  await on(tab, send, { do: 'new_figure', name: 'Room' });
  await on(tab, call, 'rectangle', { corners: [[0, 0], [2000, 4000]] });
  await on(tab, call, 'extrude', { outline: await on(tab, last), depth: 2700, holes: [], name: 'Block' });
  await on(tab, call, 'line', { refs: [[-3000, 1000], [3000, 1000]] });
  const line = await on(tab, last);
  // Without a line that is picked or two views there is nothing to go along.
  await tab.key('6', 2);
  await until(tab, () => [...document.querySelectorAll('#scenes .f-last .does')].map((b) => `${b.textContent}${b.disabled ? '-' : ''}`).join(), (is) => is === '+ View-,+ Walk-,Show-', 'walks: nothing to go along yet');
  await on(tab, () => window.pad.windows.shape('beside'));
  await until(tab, () => window.pad.solids.rows.length, (n) => n === 1, 'walks: the block stands');
  await on(tab, send, { do: 'run', id: 'zoom_fit' });

  // By hand: the line is picked, the key asks for a name, and it goes.
  await on(tab, send, { do: 'pick', tool: 'select' });
  await tab.click(...(await on(tab, at, -1500, 1000)));
  await until(tab, () => window.pad.pad.chrome().status.selected, (n) => n === 1, 'walks: the line is picked');
  await press('#scenes .f-last .does', '+ Walk');
  await until(tab, () => document.querySelector('#scenes .f-last input')?.value, (is) => is === 'Walk 1', 'walks: it asks for a name');
  await tab.key('Enter');
  await row('Walk 1', /Walk 1 .*\b5 s.*Goes through Block at 3\.0 m\./, 'its time and what it goes through');
  await until(tab, eye, (e) => e.on && e.kept === 'Walk 1' && e.x > 0.5, 'walks: a new one goes at once');
  await shot(tab, 'goes');
  await until(tab, eye, (e) => !e.on && e.kept === 'Walk 1' && Math.abs(e.x - 6) < 0.01 && e.y === 1, 'walks: at the end of the line it looks ahead, and is still that scene');

  // In one call it goes in the seconds that are given, one way only and without a jump, and the answer says what it meets.
  await on(tab, send, { do: 'ai', follow: true });
  const said = await on(tab, views, { show: ['Walk 1'], seconds: 1 });
  check(/^Walk 1: 6\.0 m in 5 s, goes through Block at 3\.0 m$/.test(said.note), `walks: what an agent is told: ${JSON.stringify(said)}`);
  await until(tab, eye, (e) => e.on && e.x < 1, 'walks: first to where it begins');
  const way = await on(tab, gone);
  const from = way.indexOf(Math.min(...way));
  const steps = way.slice(from + 1).map((x, i) => x - way[from + i]);
  check(way.length > 10 && steps.every((s) => s >= -0.001 && s < 1.5) && Math.abs(way.at(-1) - 6) < 0.01, `walks: along in one go: ${way.slice(from).join(' ')}`);

  // Taken by hand midway it stays there, and is the scene no more; nothing offers to save it as one that stands still.
  await press('#scenes [data-is="Walk 1"] .one');
  await until(tab, eye, (e) => e.on && e.x > 1.5 && e.x < 5, 'walks: on its way again');
  await on(tab, () => (window.pad.solids.move(0, 20, 0), true));
  const stopped = await until(tab, eye, (e) => !e.on && e.kept === undefined, 'walks: stopped by hand');
  check(stopped.x < 5.9 && !(await on(tab, middle, '#scenes [data-is="Walk 1"] .both .does')), `walks: it stays there: ${JSON.stringify(stopped)}`);

  // The line moves out of the block and the walk follows; its pace is typed, and the other end is one key.
  await tab.still();
  await on(tab, call, 'move', { items: [line], base: [0, 0], target: [0, -2000] });
  await row('Walk 1', /^1 Walk 1 5 s Name/, 'the line moved, the way is free');
  await on(tab, () => document.querySelector('#scenes .change input[aria-label="Metres a second"]').select());
  await tab.type('3');
  await tab.key('Enter');
  await row('Walk 1', /Walk 1 3 s/, 'faster, it is shorter');
  await press('#scenes .change .does', 'From the other end');
  await until(tab, () => document.querySelector('#scenes .change [aria-pressed=true].does')?.textContent, (is) => is === 'From the other end', 'walks: it goes from the other end');
  await until(tab, () => window.pad.solids.stale, (is) => !is, 'walks: 3D has read it');
  await shot(tab, 'window');
  await press('#scenes [data-is="Walk 1"] .one');
  await until(tab, eye, (e) => !e.on && e.y === -1 && Math.abs(e.x + 6) < 0.01, 'walks: with less motion it is at the end at once');

  // Through two views in one call, and the line is gone.
  const stand = (turn) => ({ middle: [1000, 2000, 1300], turn, tilt: 20, height: 9000, perspective: true });
  for (const [name, turn] of [['Street', 10], ['Garden', 60]]) await on(tab, call, 'view', { kept: name, stand: stand(turn) });
  await on(tab, call, 'view', { kept: 'Round', walk: { through: ['Street', 'Garden'], pace: 2 } });
  await row('Round', /Round \d+ s/, 'through two views');
  // 3D reads the book again while the list is scrolled down: it stays there, and a press meets what stood under it.
  await on(tab, middle, '#scenes [data-is="Round"] .one');
  const down = () => document.querySelector('#scenes [data-is]').parentElement.scrollTop;
  const [was, row1] = [await on(tab, down), await on(tab, () => ((window.row1 = document.querySelector('#scenes [data-is]')), window.pad.solids.followed(), true))];
  await until(tab, () => window.row1.isConnected, (is) => !is, 'walks: the list is made anew');
  check(row1 && was > 0 && (await on(tab, down)) === was, `walks: the list stays where it was scrolled to: ${was}, then ${await on(tab, down)}`);
  await press('#scenes [data-is="Round"] .one');
  await until(tab, eye, (e) => !e.on && e.kept === 'Round' && Math.round(e.turn) === 60, 'walks: it ends at the last of them');
  await press('#scenes [data-is="Round"] .ib');
  await until(tab, () => [...document.querySelectorAll('#scenes .through button')].map((b) => b.textContent).join(), (is) => is === '1 Street,2 Garden', 'walks: the views it goes through, with their places');
  await shot(tab, 'through');
  await on(tab, call, 'delete', { items: [line] });
  await row('Walk 1', /Its line is gone\./, 'a walk without its line says so');

  // The house that comes with the page: in through the door and along the room, in one call.
  await tab.open(`${url()}&book=steel-house`);
  await ready(tab);
  const read = () => until(tab, () => window.pad.solids.x && !window.pad.solids.stale && window.pad.solids.names.join(), Boolean, 'walks: the house stands');
  await read();
  await on(tab, send, { do: 'mode', mode: 'design' });
  await on(tab, send, { do: 'new_figure', name: 'Room' });
  await on(tab, call, 'polyline', { refs: [[-6000, 3700], [8500, 3700], [10500, 1700], [20500, 1700], [22500, 4000]] });
  await on(tab, call, 'view', { kept: 'In', walk: { line: await on(tab, last) } });
  await on(tab, send, { do: 'mode', mode: '3d' });
  await on(tab, send, { do: 'ai', follow: true });
  await until(tab, () => !window.pad.solids.stale && window.pad.solids.names.join(), (is) => is === 'Home,In', 'walks: 3D knows the way into the house');
  const { note } = await on(tab, views, { show: ['In'] });
  check(note === 'In: 30.4 m in 23 s, goes through Door panes at 12.8 m, Wardrobe at 27.6 m', `walks: through the house: ${note}`);
  await until(tab, eye, (e) => !e.on && e.kept === 'In' && e.x > 22, 'walks: it ends in the house');
} finally {
  await close();
}
