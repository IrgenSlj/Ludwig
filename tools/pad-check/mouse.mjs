// The mouse over a drawing as over 3D (V287, V288): the wheel zooms at the pointer, with Shift or Alt it scrolls as it did, and a drag with
// the right button moves the sheet. First how a wheel is told from a trackpad, by what each browser and system says of the two
// (`apps/pad/scroll.js`), then the page.

import { scrolled } from '../../apps/pad/scroll.js';
import { check } from './common.mjs';
import { on, ready, served, until } from './page.mjs';

const SLOW = 4.000244140625;
let t = 0;
const told = (e, after = 1000) => {
  const { dx, dy, notched } = scrolled({ deltaMode: 0, deltaX: 0, deltaY: 0, wheelDeltaX: 0, wheelDeltaY: 0, ctrlKey: false, timeStamp: (t += after), ...e }, 800);
  return [notched ? 'wheel' : 'slide', Math.round(dx * 10) / 10, Math.round(dy * 10) / 10].join(' ');
};
for (const [what, e, want] of [
  ['a slow notch on a Mac', { deltaY: SLOW, wheelDeltaY: -120 }, 'wheel 0 60'],
  ['a quick turn there, two notches in one', { deltaY: 20 * SLOW, wheelDeltaY: -240 }, 'wheel 0 120'],
  ['one that the system made faster', { deltaY: -100 * SLOW, wheelDeltaY: 120 }, 'wheel 0 -400'],
  ['with Shift, which a Mac makes a push', { deltaX: SLOW, wheelDeltaX: -120, shiftKey: true }, 'wheel 60 0'],
  ['a slow notch in its own browser', { deltaY: SLOW, wheelDeltaY: -12 }, 'wheel 0 60'],
  ['a Mac with the page made larger', { deltaY: SLOW / 1.25, wheelDeltaY: -96 }, 'wheel 0 48'],
  ['a notch on Windows', { deltaY: 100, wheelDeltaY: -120 }, 'wheel 0 100'],
  ['a wheel with finer notches', { deltaY: 20 / 3, wheelDeltaY: -8 }, 'wheel 0 6.7'],
  ['a notch where the two are one number', { deltaY: 120, wheelDeltaY: -120 }, 'wheel 0 120'],
  ['a browser that counts lines', { deltaMode: 1, deltaY: 3, wheelDeltaY: -120 }, 'wheel 0 60'],
  ['and pages', { deltaMode: 2, deltaY: 1, wheelDeltaY: -120 }, 'wheel 0 800'],
  ['a trackpad on a Mac', { deltaY: 4, wheelDeltaY: -12 }, 'slide 0 4'],
  ['a quick slide there', { deltaY: 40, wheelDeltaY: -120 }, 'slide 0 40'],
  ['a touchpad on Windows', { deltaY: 7.5, wheelDeltaY: -7 }, 'slide 0 7.5'],
  ['both ways at once', { deltaX: 3, deltaY: 8, wheelDeltaX: -120, wheelDeltaY: -120 }, 'slide 3 8'],
  ['a pinch', { deltaY: 2.5, wheelDeltaY: -120, ctrlKey: true }, 'slide 0 2.5'],
  ['a browser that says px alone', { deltaY: 30, wheelDeltaY: undefined }, 'slide 0 30'],
]) {
  const got = told(e);
  check(got === want, `mouse: ${what}: ${got}, not ${want}`);
}
told({ deltaY: SLOW, wheelDeltaY: -120 });
check(told({ deltaY: 40, wheelDeltaY: -120 }, 100) === 'wheel 0 60', 'mouse: within one movement of the hand it stays a wheel');

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
const view = () => [...window.pad.pad.view()];
/** A wheel or a trackpad over a point of the screen, as the browser tells it. */
const roll = ([x, y], e) => {
  const at = { clientX: x, clientY: y, bubbles: true, cancelable: true };
  document.elementFromPoint(x, y).dispatchEvent(new WheelEvent('wheel', { ...at, ...e }));
};
const pause = () => new Promise((r) => setTimeout(r, 450));
const parts = () => window.pad.windows.parts.map((p) => window.pad.windows.name(p) + (p === window.pad.windows.worked ? '*' : '')).join();
const shot = async (tab, name) => process.env[name] && (await import('node:fs')).writeFileSync(process.env[name], Buffer.from(await tab.shot(), 'base64'));

try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Ground floor' });
  await on(tab, call, 'rectangle', { corners: [[0, 0], [4000, 3000]] });
  await on(tab, call, 'extrude', { outline: await on(tab, () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Ground floor').items[0].meta.id), depth: 900 });
  await on(tab, send, { do: 'run', id: 'zoom_all' });
  const notch = { deltaY: -SLOW, wheelDeltaY: 120 };
  const at = [500, 300];
  /** What lay under a point of the screen when the view was `was`, on the screen now. */
  const under = ([a, , , d, e, f], now, [x, y]) => [now[0] * ((x - e) / a) + now[4], now[3] * ((y - f) / d) + now[5]];

  for (const mode of ['sketch', 'design']) {
    await on(tab, send, { do: 'mode', mode });
    await on(tab, pause);
    const was = await on(tab, view);
    await on(tab, roll, at, notch);
    const near = await on(tab, view);
    const to = under(was, near, at);
    check(Math.abs(near[0] / was[0] - 1.09) < 0.001 && Math.hypot(to[0] - at[0], to[1] - at[1]) < 0.01, `mouse: ${mode}: a notch comes closer to the pointer: ${near[0] / was[0]}, ${to}`);
    for (const [e, goes, what] of [
      [{ deltaX: SLOW, wheelDeltaX: -120, shiftKey: true }, [0, -60], 'with Shift it goes down'],
      [{ deltaY: SLOW, wheelDeltaY: -120, altKey: true }, [-60, 0], 'with Alt sideways'],
    ]) {
      const from = await on(tab, view);
      await on(tab, roll, at, e);
      const now = await on(tab, view);
      check(now[0] === from[0] && Math.hypot(now[4] - from[4] - goes[0], now[5] - from[5] - goes[1]) < 0.01, `mouse: ${mode}: ${what}: ${now[4] - from[4]}, ${now[5] - from[5]}`);
    }
    await on(tab, pause);
    const from = await on(tab, view);
    await on(tab, roll, at, { deltaX: 8, deltaY: 20, wheelDeltaX: -24, wheelDeltaY: -60 });
    const now = await on(tab, view);
    check(now[0] === from[0] && Math.hypot(now[4] - from[4] + 8, now[5] - from[5] + 20) < 0.01, `mouse: ${mode}: a trackpad moves the sheet as ever`);
  }

  // The right button: a click opens the keys that fit, a drag moves the sheet with a hand on it and puts them away.
  await on(tab, send, { do: 'run', id: 'zoom_all' });
  await on(tab, send, { do: 'pick', tool: 'select' });
  const right = { button: 'right', clickCount: 1 };
  const down = async ([x, y]) => (await tab.mouse('mouseMoved', x, y), tab.mouse('mousePressed', x, y, { ...right, buttons: 2 }));
  const drag = async (from, to) => {
    await down(from);
    for (let i = 1; i <= 4; i++) await tab.mouse('mouseMoved', from[0] + ((to[0] - from[0]) * i) / 4, from[1] + ((to[1] - from[1]) * i) / 4, { button: 'right', buttons: 2 });
  };
  const up = ([x, y]) => tab.mouse('mouseReleased', x, y, right);
  const line = await on(tab, () => {
    const [a, , , d, e, f] = window.pad.pad.view();
    return [e + 2000 * a, f + 3000 * d]; // on the side of the rectangle
  });
  const open = () => document.getElementById('fits').classList.contains('on');
  await down(line);
  await up(line);
  await until(tab, open, Boolean, 'mouse: a right click opens the keys that fit');
  await shot(tab, 'SHOT_FITS');
  const was = await on(tab, view);
  await drag([400, 500], [520, 440]);
  await until(tab, () => document.getElementById('pad').classList.contains('held'), Boolean, 'mouse: a hand holds the sheet');
  await until(tab, open, (is) => !is, 'mouse: and the keys are gone');
  await up([520, 440]);
  const now = await until(tab, view, (v) => Math.hypot(v[4] - was[4] - 120, v[5] - was[5] + 60) < 0.01, 'mouse: a drag with the right button moves the sheet');
  check(!(await on(tab, open)) && now[0] === was[0], 'mouse: and does no more');
  await until(tab, () => document.getElementById('pad').classList.contains('held'), (is) => !is, 'mouse: let go');

  // Another drawing beside it: the wheel zooms the one under it, and the right button takes it in hand and moves it at once.
  await on(tab, () => {
    const ids = JSON.parse(window.pad.pad.book()).sheets.map((s) => s.head.meta.id);
    window.pad.send({ do: 'ai', follow: true }); // else the window stays as the person has it
    window.pad.answer(JSON.stringify({ ask: 'views', shape: 'beside', show: ids.reverse() }));
  });
  await until(tab, parts, (p) => p === 'Ground floor*,Plan', 'mouse: two drawings side by side');
  const other = () => {
    const at = window.pad.windows.panes.findIndex((p) => p.part);
    const { left, top } = window.pad.windows.panes[at].canvas.getBoundingClientRect();
    return [...window.pad.pad.paneView(at)].map((n, i) => n + (i === 4 ? left : i === 5 ? top : 0));
  };
  await on(tab, pause);
  const [mine, theirs] = [await on(tab, view), await on(tab, other)];
  await on(tab, roll, [900, 300], notch);
  check(Math.abs((await on(tab, other))[0] / theirs[0] - 1.09) < 0.001 && (await on(tab, view)).join() === mine.join(), 'mouse: over another drawing the wheel zooms that one');
  const lies = await on(tab, other);
  await drag([900, 500], [980, 540]);
  await up([980, 540]);
  await until(tab, parts, (p) => p === 'Ground floor,Plan*', 'mouse: the right button takes another drawing in hand');
  await until(tab, view, (v) => Math.hypot(v[4] - lies[4] - 80, v[5] - lies[5] - 40) < 0.01, 'mouse: and moves it at once');

  // 3D: a notch is as large as over a drawing.
  await on(tab, send, { do: 'mode', mode: '3d' });
  const eye = () => window.pad.solids.eye && window.pad.solids.views.length;
  await until(tab, eye, Boolean, 'mouse: 3D stands');
  await on(tab, () => {
    window.zoomed = [];
    const move = window.pad.solids.move.bind(window.pad.solids);
    window.pad.solids.move = (how, ...by) => (window.zoomed.push([how, ...by]), move(how, ...by));
  });
  await on(tab, pause);
  await on(tab, roll, [600, 300], notch);
  const by = await on(tab, () => window.zoomed.at(-1));
  check(Math.abs(by.at(-1) - Math.exp(60 * 0.0015)) < 1e-6, `mouse: in 3D as much: ${by}`);
} finally {
  await close();
}
