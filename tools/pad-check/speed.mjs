// How long a hand waits in the largest house that comes with Ludwig, each way that it waits (10.1). The goals are the plan's; what holds today is
// beside each, and may only fall.

import { check } from './common.mjs';
import { drawn, on, painted, ready, served, until, wait } from './page.mjs';

/** For each thing the hand does: what is held, in ms, the goal, and what no change may pass today. `frame` is the middle one of the frames while the
 * hand moves; `held` is the longest time the window is held, at the best of three, but of what is opened the first, which has nothing ready yet;
 * `up` is from the address. */
const LIMITS = {
  'the page answers': { of: 'up', goal: 500, today: 700 },
  'every solid is checked': { of: 'up', goal: 1500, today: 2500 },
  'every drawing of them is cut': { of: 'up', goal: 2500, today: 4000 },
  'opening it': { of: 'held', goal: 50, today: 200 },
  'turn in 3D': { of: 'frame', goal: 17, today: 21 },
  'zoom in 3D': { of: 'frame', goal: 17, today: 21 },
  'pan on the plan': { of: 'frame', goal: 17, today: 21 },
  'zoom on the plan': { of: 'frame', goal: 17, today: 21 },
  'open the plan': { of: 'held', goal: 150, today: 280 },
  'a line': { of: 'held', goal: 50, today: 95 },
  'undo': { of: 'held', goal: 50, today: 95 },
  'four views': { of: 'held', goal: 150, today: 240 },
  'a line, four views': { of: 'held', goal: 50, today: 95 },
  'undo, four views': { of: 'held', goal: 50, today: 95 },
  'a wall moved, four views': { of: 'held', goal: 50, today: 70 },
  'the wall back, four views': { of: 'held', goal: 50, today: 70 },
  // A phone's screen on a computer held to half its speed (10.8).
  'a phone, every solid is checked': { of: 'up', goal: 3000, today: 3000 },
  'a phone, opening it': { of: 'held', goal: 100, today: 260 },
  'a phone, its first page': { of: 'held', goal: 100, today: 150 },
  'a phone, its first page is there': { of: 'up', goal: 1000, today: 1000 },
};
/** What the drawings and the solids hold of a phone's memory once the villa stands, and with all its drawings cut, in MB. */
const HELD = [80, 240];
/** How often each is done that holds the window; once where no graphics card paints, as its times are only told. */
const TRIES = 3;
const [X, Y] = [800, 500];
/** A piece of plain work in ms on the computer that the limits are of, with nothing beside it; one that is busy has more time, up to so many times as much. */
const [PACE, MOST] = [5.1, 1.5];

export const speedReport = {};
const { url, browser, close } = await served();
const pocket = await served(); // a room of its own, where nothing was opened before
const middle = (of) => of.toSorted((a, b) => a - b)[of.length >> 1];
/** Keeps the time between frames, and how long each task of the page took. */
const watch = () => {
  const seen = (window.seen = { frames: [], tasks: [] });
  let last = 0;
  const frame = (at) => {
    if (last) seen.frames.push(at - last);
    last = at;
    requestAnimationFrame(frame);
  };
  requestAnimationFrame(frame);
  new PerformanceObserver((list) => seen.tasks.push(...list.getEntries().map((e) => e.duration))).observe({ type: 'longtask' });
};
/** A way for the hand there and back, and a turn of the wheel in and out. */
const way = Array.from({ length: 14 }, (_, i) => [X + 200 * Math.sin(i / 4), Y + 100 * Math.cos(i / 5)]);

try {
  const tab = await browser.tab();
  await tab.size(1600, 1000);
  const took = {};
  const paces = [];
  /** Keeps how much slower than that the computer is right now, in a page held to a `rate` of its speed. */
  const pace = async (tab, rate = 1) => paces.push((await on(tab, () => {
    const from = performance.now();
    let n = 0;
    for (let i = 0; i < 4e7; i++) n = Math.imul(n ^ i, 0x01000193);
    window.plain = n; // or nothing is worked out
    return performance.now() - from;
  })) / (10 * PACE * rate));
  /** Opens the villa there; `whose` is before the name of each thing that it takes. */
  const opens = async (tab, whose = '') => {
    const from = Date.now();
    await tab.open(`${(whose ? pocket : { url }).url()}&book=villa-vergon`);
    await ready(tab);
    took[`${whose}the page answers`] = Date.now() - from;
    await until(tab, () => document.getElementById('solid-facts').textContent, (f) => /all passed/.test(f), `speed: ${whose}the villa stands`);
    took[`${whose}every solid is checked`] = Date.now() - from;
    took[`${whose}opening it`] = await on(tab, async () => {
      await window.pad.solids.arriving;
      return new Promise((told) => new PerformanceObserver((list) => told(Math.max(...list.getEntries().map((e) => e.duration)))).observe({ type: 'longtask', buffered: true }));
    });
    took[`${whose}every drawing of them is cut`] = Date.now() - from;
  };
  await opens(tab);
  await pace(tab);
  const card = await painted(tab);
  await on(tab, watch);

  const during = async (act, rest) => {
    await wait(rest);
    await on(tab, () => Object.values(window.seen).forEach((of) => (of.length = 0)));
    await act();
    await drawn(tab);
    await wait(rest);
    return on(tab, () => window.seen);
  };
  // A frame says something where a graphics card paints it. Without one, 24 of them take half a minute.
  const smooth = async (what, act) => card && (took[what] = middle((await during(act, 100)).frames));
  /** The best of a few tries, each with what it undoes after it. */
  const holds = async (pairs, tries = card ? TRIES : 1) => {
    for (let i = 0; i < tries; i++) {
      for (const [what, act] of Object.entries(pairs)) {
        const { tasks } = await during(act, 500);
        if (what in LIMITS) took[what] = Math.min(took[what] ?? Infinity, Math.max(0, ...tasks));
      }
    }
    await pace(tab);
  };
  const wheel = async () => {
    for (let i = 0; i < 24; i++) await tab.mouse('mouseWheel', X, Y, { deltaX: 0, deltaY: i < 12 ? 60 : -60 });
  };
  const show = (...names) => on(tab, (names) => {
    const { windows, pad } = window.pad;
    const { sheets } = pad.chrome();
    windows.shape(names.length > 1 ? 'four' : 'one');
    names.forEach((name, i) => windows.show(windows.parts[i], name ? { sheet: sheets.find((s) => !s.hidden && s.name.startsWith(name)).id } : { place: 0 }));
    windows.work(0);
  }, names);
  const line = () => on(tab, () => {
    const { pad, chrome } = window.pad;
    chrome.on.fx(pad.commit(pad.call({ id: 'line', args: { refs: [[0, 100], [3000, 150]] } })));
  });
  const undo = () => on(tab, () => window.pad.send({ do: 'undo' }));

  // What a phone has to paint again in each frame, and to hold (V576): nine round trees were 96 % of it.
  const heavy = await on(tab, () => [...window.pad.solids.meshes.values()].reduce((sum, m) => sum + m.indices.length / 3, 0));
  check(heavy < 200_000, `speed: the villa is painted with ${heavy} triangles`);

  await show('');
  await smooth('turn in 3D', () => tab.turn(...way));
  await smooth('zoom in 3D', wheel);
  await holds({ 'open the plan': () => show('Floor plan') }, 1);
  await smooth('pan on the plan', () => tab.pan(...way));
  await smooth('zoom on the plan', wheel);
  await holds({ 'a line': line, undo });
  await holds({ 'four views': () => show('Floor plan', 'South elevation', 'Section', '') }, 1);
  const read = () => on(tab, () => {
    const { read, x, rows } = window.pad.solids;
    return [read.nth, x.solid_reads(), rows.length];
  });
  const before = await read();
  await holds({ 'a line, four views': line, 'undo, four views': undo });
  check(`${await read()}` === `${before}`, `speed: a line on a drawing has the solids read again: ${before}, then ${await read()}`);
  // Only the wall travels to the solids (10.3).
  const moved = () => on(tab, () => {
    const { pad, chrome, solids } = window.pad;
    const wall = solids.rows.find((r) => r.name === 'Bath block, south wall');
    chrome.on.fx(pad.commit(pad.call({ id: 'move', args: { base: [0, 0], target: [50, 0], parts: [wall.id] } })));
  });
  await holds({ 'a wall moved, four views': moved, 'the wall back, four views': undo });
  // A call that is only tried leaves the model without a part in the module of the solids: with the next line 3D reads it again.
  const tried = await on(tab, () => {
    const { pad, solids } = window.pad;
    const went = pad.call({ id: 'delete_solid', args: { parts: [solids.rows[0].id] } });
    return [Boolean(went), solids.read.nth, solids.x.solid_reads()];
  });
  check(tried[0] && tried[1] !== tried[2], `speed: a part is erased on trial: ${tried}`);
  await line();
  await drawn(tab);
  const after = await read();
  check(after[0] === after[1] && after[2] === before[2], `speed: 3D has all its solids again after a trial: ${after}`);
  await undo();

  await tab.close();
  const phone = await pocket.browser.tab();
  await phone.handheld(393, 852);
  await phone.raw('Emulation.setCPUThrottlingRate', { rate: 2 });
  await opens(phone, 'a phone, ');
  await pace(phone, 2);
  const held = () => on(phone, () => [window.pad.pad, window.pad.solids].reduce((sum, { x }) => sum + x.memory.buffer.byteLength, 0) / 2 ** 20);
  const stands = await held();
  // The first look at a heavy page: the press is answered at once, and its lines come in goes that a hand fits between (10.2).
  await on(phone, watch);
  const [longest, there, left] = await on(phone, async () => {
    const { pad, send, solids } = window.pad;
    const frame = () => new Promise((r) => requestAnimationFrame(() => setTimeout(r)));
    const { id } = pad.chrome().sheets.find((s) => s.name.startsWith('Ground floor'));
    window.seen.tasks.length = 0;
    const from = performance.now();
    send({ do: 'select', sheet: id });
    window.seen.tasks.push(performance.now() - from);
    await solids.behind.coming;
    const there = performance.now() - from;
    for (let i = 0; i < 3; i++) await frame();
    return [Math.max(...window.seen.tasks), there, pad.follow(false) & 64];
  });
  check(!left, 'speed: a phone: the page is there when it says so');
  [took['a phone, its first page'], took['a phone, its first page is there']] = [longest, there];
  await on(phone, async () => void (await window.pad.chrome.file.whole()));
  const all = await held();
  check(stands <= HELD[0] && all <= HELD[1], `speed: a phone holds ${stands.toFixed(0)} MB and ${all.toFixed(0)} with each drawing cut, at most ${HELD.join(' and ')}`);
  if (process.env.SHOWN) console.log(`speed: a phone holds ${stands.toFixed(0)} MB, and ${all.toFixed(0)} with each drawing cut`);

  const slower = Math.min(MOST, Math.max(1, middle(paces)));
  if (slower > 1.05) console.log(`speed: this computer is ${slower.toFixed(2)} times slower now than the limits are for, and has so much more time`);
  for (const [what, { of, goal, today }] of Object.entries(LIMITS)) {
    if (!(what in took)) continue;
    const ms = Math.round(took[what]);
    speedReport[what] = { ms, goal };
    const said = `speed: ${what}: ${ms} ms${of === 'frame' ? ' a frame' : ''}, at most ${today} today and ${goal} in the end`;
    if (process.env.SHOWN) console.log(`${ms <= goal ? 'there' : '     '} ${said}`);
    check(!card || ms <= today * slower, said);
  }
  speedReport.card = card;
} finally {
  await close();
  await pocket.close();
}
