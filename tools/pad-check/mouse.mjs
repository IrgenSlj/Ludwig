// The mouse over a drawing and over 3D (V287, V288, V318): the wheel zooms at the pointer, and pressed it moves the view; the right button
// held scrolls a drawing and turns 3D, and with Shift zooms both (V518); the left one only picks. First how a wheel is told from a trackpad, by what each browser and system
// says of the two (`apps/pad/scroll.js`), then the page.

import { scrolled, turned, turning } from '../../apps/pad/scroll.js';
import { check } from './common.mjs';
import { hands, on, ready, served, solid, until } from './page.mjs';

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

// How far a hand turns 3D, in degrees: the engine takes a quarter of one for each px (V623).
const degrees = (e, dx, dy = 0) => turned({ timeStamp: (t += 16), ...e }, dx, dy)[0] / 4;
const mouse = { type: 'pointermove', pointerType: 'mouse' };
check(degrees(mouse, 2560) < 360, `mouse: a drag across a wide screen is less than a whole turn: ${degrees(mouse, 2560)}`);
check(degrees(mouse, 1) === -degrees(mouse, -1), 'mouse: a drag there and back ends where it began');
check(degrees({ type: 'pointermove', pointerType: 'touch' }, 390) > 70, 'mouse: a finger across a phone still goes round a corner');
const slide = (...far) => far.map((dx) => degrees({ type: 'wheel' }, dx));
const sum = (all) => all.reduce((a, b) => a + b, 0);
t += 1000;
const [slow, flick] = [sum(slide(...Array(60).fill(3))), Array.from({ length: 90 }, (_, i) => 200 * 0.93 ** i)];
check(slow > 15 && slow < 25, `mouse: 180 px of a slow slide turn by about 20 degrees: ${slow}`);
t += 1000;
const spun = slide(...flick);
check(sum(flick) / 4 > 700 && sum(spun) > 45 && sum(spun) < 180, `mouse: a flick of the trackpad is no spin: ${sum(spun)} of ${sum(flick) / 4}`);
check(spun.every((d, i) => !i || Math.abs(d - spun[i - 1]) < 1), `mouse: and runs out without a jerk: ${spun.slice(0, 12)}`);
turning.by = 2;
check(degrees(mouse, 100) === 25, 'mouse: twice as far is as far as it went before');
turning.by = 1;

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
  await tab.still(); // a view goes where it is sent at once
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

  // The wheel clicked opens the keys that fit; a drag with the right button scrolls the sheet with a hand on it and puts them away.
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
  const wheel = async ([x, y]) => {
    await tab.mouse('mouseMoved', x, y);
    await tab.mouse('mousePressed', x, y, { button: 'middle', buttons: 4, clickCount: 1 });
    await tab.mouse('mouseReleased', x, y, { button: 'middle', clickCount: 1 });
  };
  await tab.click(...line);
  await wheel(line);
  await until(tab, open, Boolean, 'mouse: the wheel clicked opens the keys that fit');
  await shot(tab, 'SHOT_FITS');
  const was = await on(tab, view);
  await drag([400, 500], [520, 440]);
  await until(tab, () => document.getElementById('pad').classList.contains('held'), Boolean, 'mouse: a hand holds the sheet');
  await until(tab, open, (is) => !is, 'mouse: and the keys are gone');
  await up([520, 440]);
  const now = await until(tab, view, (v) => Math.hypot(v[4] - was[4] - 120, v[5] - was[5]) < 0.01, 'mouse: a drag with the right button scrolls the sheet, straight');
  check(!(await on(tab, open)) && now[0] === was[0], 'mouse: and does no more');
  await until(tab, () => document.getElementById('pad').classList.contains('held'), (is) => !is, 'mouse: let go');

  // The wheel pressed moves it any way, with those keys out too; it does not zoom under the finger, and pressed twice it shows all.
  await pause(); // else it is a second press of the wheel, which shows all
  await wheel(line);
  await until(tab, open, Boolean, 'mouse: the keys that fit are out again');
  await tab.pan([400, 500], [520, 440]);
  await until(tab, view, (v) => Math.hypot(v[4] - now[4] - 120, v[5] - now[5] + 60) < 0.01, 'mouse: the wheel pressed moves the sheet');
  check(!(await on(tab, open)), 'mouse: and puts the keys away');
  await on(tab, roll, at, { ...notch, buttons: 4 });
  check((await on(tab, view))[0] === now[0], 'mouse: rolled while it is pressed it does nothing');
  const twice = async ([x, y]) => {
    await tab.mouse('mouseMoved', x, y);
    for (const clickCount of [1, 2]) for (const type of ['mousePressed', 'mouseReleased']) await tab.mouse(type, x, y, { button: 'middle', clickCount, buttons: type === 'mousePressed' ? 4 : 0 });
  };
  await on(tab, send, { do: 'pick', tool: 'line' });
  await tab.click(600, 200);
  const begun = () => window.pad.pad.chrome().begun;
  await until(tab, begun, Boolean, 'mouse: a line has its first point');
  await twice([500, 600]);
  await until(tab, view, (v) => Math.hypot(...v.map((n, i) => n - was[i])) < 0.01, 'mouse: pressed twice it shows all of the drawing');
  check(await on(tab, begun), 'mouse: and what is begun goes on');
  await on(tab, send, { do: 'cancel' });
  await on(tab, send, { do: 'pick', tool: 'select' });

  // With Shift the right button zooms about where it went down, and back.
  const shift = async (from, to) => {
    const by = { ...right, modifiers: 8 };
    await tab.mouse('mouseMoved', ...from);
    await tab.mouse('mousePressed', ...from, { ...by, buttons: 2 });
    for (let i = 1; i <= 4; i++) await tab.mouse('mouseMoved', from[0] + ((to[0] - from[0]) * i) / 4, from[1] + ((to[1] - from[1]) * i) / 4, { button: 'right', buttons: 2, modifiers: 8 });
    await tab.mouse('mouseReleased', ...to, by);
  };
  const flat = await on(tab, view);
  await shift([400, 500], [420, 420]);
  const near = await until(tab, view, (v) => v[0] / flat[0] > 1.5, 'mouse: with Shift the right button zooms the sheet');
  const [sx, sy] = under(flat, near, [400, 500]);
  check(Math.hypot(sx - 400, sy - 500) < 0.01, `mouse: about where it went down: ${sx}, ${sy}`);
  await shift([400, 500], [390, 580]);
  await until(tab, view, (v) => Math.hypot(...v.map((n, i) => n - flat[i])) < 0.01, 'mouse: and back');

  // Another drawing beside it: the wheel zooms the one under it, and the right button or the wheel pressed takes it in hand and goes on at once.
  await on(tab, () => {
    const ids = JSON.parse(window.pad.pad.book()).sheets.map((s) => s.head.meta.id);
    window.pad.send({ do: 'ai', follow: true }); // else the window stays as the person has it
    window.pad.answer(JSON.stringify({ ask: 'views', shape: 'beside', show: ids.reverse() }));
  });
  await until(tab, parts, (p) => p === 'Ground floor*,Top', 'mouse: two drawings side by side');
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
  await until(tab, parts, (p) => p === 'Ground floor,Top*', 'mouse: the right button takes another drawing in hand');
  await until(tab, view, (v) => Math.hypot(v[4] - lies[4] - 80, v[5] - lies[5]) < 0.01, 'mouse: and scrolls it at once');
  const first = await on(tab, other);
  await tab.pan([300, 500], [380, 540]);
  await until(tab, parts, (p) => p === 'Ground floor*,Top', 'mouse: the wheel pressed takes it in hand too');
  await until(tab, view, (v) => Math.hypot(v[4] - first[4] - 80, v[5] - first[5] - 40) < 0.01, 'mouse: and moves it at once');

  // 3D: a notch is as large as over a drawing.
  await hands(tab, '3d');
  await until(tab, () => window.pad.solids.rows?.length, (n) => n === 1, 'mouse: 3D shows the block');

  // Alt and a drag turn the number of the command in hand there, and the view stays (V628).
  const told = () => window.pad.pad.chrome().line.turns;
  await on(tab, send, { do: 'pick', tool: 'fillet' });
  await until(tab, told, Boolean, 'mouse: a fillet in 3D has a number to turn');
  const numbers = () => JSON.stringify(window.pad.pad.chrome().line);
  const [unturned, stood] = [await on(tab, numbers), await on(tab, () => JSON.stringify([...window.pad.solids.eye.looks.slice(0, 16)]))];
  const alt = { button: 'left', modifiers: 1 };
  await tab.mouse('mouseMoved', 600, 300);
  await tab.mouse('mousePressed', 600, 300, { ...alt, buttons: 1, clickCount: 1 });
  for (const x of [640, 680, 720]) await tab.mouse('mouseMoved', x, 300, { ...alt, buttons: 1 });
  await tab.mouse('mouseReleased', 720, 300, { ...alt, clickCount: 1 });
  check((await on(tab, numbers)) !== unturned, 'mouse: Alt and a drag in 3D turn it');
  check((await on(tab, () => JSON.stringify([...window.pad.solids.eye.looks.slice(0, 16)]))) === stood, 'mouse: and the view stays as it was');
  await on(tab, send, { do: 'cancel' });
  await on(tab, send, { do: 'pick', tool: 'line' }); // the last command again, for the right click below
  await on(tab, send, { do: 'pick', tool: 'select' });
  await on(tab, () => {
    const { solids } = window.pad;
    window.moved = [];
    const move = solids.move.bind(solids);
    solids.move = (how, ...by) => (window.moved.push([how, ...by]), move(how, ...by));
    solids.keys.zoom_all();
  });
  /** What moved the view since it was asked last: 0 turns it, 1 moves it, 2 comes closer, 4 shows all. */
  const moved = () => window.moved.splice(0);
  const kinds = async () => [...new Set((await on(tab, moved)).map(([how]) => how))].join();
  const picked = () => window.pad.pad.chrome().solids?.length ?? 0;
  const windowed = () => document.querySelector('.eye .frame')?.style.borderStyle ?? null;
  await on(tab, pause);
  await on(tab, moved);
  await on(tab, roll, [600, 300], notch);
  const [by] = await on(tab, moved);
  check(by?.[0] === 2 && Math.abs(by.at(-1) - Math.exp(60 * 0.0015)) < 1e-6, `mouse: in 3D as much: ${by}`);

  await on(tab, () => window.pad.solids.keys.zoom_all());
  await on(tab, moved);

  // The left button picks, and nothing else: a click, or a drag, which draws the window that picks and begins on a solid as well.
  const block = await until(tab, solid, Boolean, 'mouse: the block is in sight');
  const { left, top, width, height } = await on(tab, () => window.pad.solids.eye.el.getBoundingClientRect().toJSON());
  const corners = [[left + 8, top + 60], [left + width - 90, top + height - 8]];
  const press = async (button, buttons, from, ...to) => {
    await tab.mouse('mouseMoved', ...from);
    await tab.mouse('mousePressed', ...from, { button, buttons, clickCount: 1 });
    for (const at of to) await tab.mouse('mouseMoved', ...at, { button, buttons });
  };
  const release = (button, at) => tab.mouse('mouseReleased', ...at, { button, clickCount: 1 });
  await press('left', 1, corners[0], [600, 400], corners[1]);
  await until(tab, windowed, (s) => s === '', 'mouse: in 3D a drag with the left button draws a window');
  await shot(tab, 'SHOT_WINDOW');
  await release('left', corners[1]);
  await until(tab, picked, (n) => n === 1, 'mouse: which picks what lies in it');
  check((await on(tab, windowed)) === null, 'mouse: and is gone');
  await tab.click(...corners[0]);
  await until(tab, picked, (n) => n === 0, 'mouse: a click beside the block picks nothing');
  await tab.click(...corners[0]);
  await until(tab, windowed, (s) => s === null, 'mouse: twice there it leaves nothing');
  const aside = [block[0] - 60, block[1] - 30];
  await press('left', 1, block, [block[0] - 20, block[1] - 10], aside);
  await until(tab, windowed, (s) => s === 'dashed', 'mouse: to the left it takes what it touches, begun on the block too');
  await release('left', aside);
  await until(tab, picked, (n) => n === 1, 'mouse: and has the block');
  check((await kinds()) === '', 'mouse: nothing of that moved the view');

  // The right button turns the view, and the wheel moves it: what is picked stays. A right click that trembles is a click.
  const turns = async () => {
    await tab.turn([600, 700], [700, 660]);
    const all = await on(tab, moved);
    return all.every(([how]) => how === 0) ? [1, 2].map((i) => Math.round(sum(all.map((m) => m[i])))).join() : String(all);
  };
  const usual = await turns();
  check(usual === '50,-20', `mouse: held, the right button turns the view, by half a px for each: ${usual}`);
  // How far is set in the settings (V623).
  check((await on(tab, () => document.querySelector('[aria-label="Turning in 3D"]').value)) === '100', 'mouse: the settings say 100 %');
  await on(tab, () => {
    const el = document.querySelector('[aria-label="Turning in 3D"]');
    el.value = '200';
    for (const type of ['input', 'change']) el.dispatchEvent(new Event(type, { bubbles: true }));
  });
  await until(tab, () => window.pad.pad.chrome().display.hand.turn, (k) => k === 2, 'mouse: set to twice as far');
  const twiceAsFar = await turns();
  check(twiceAsFar === '100,-40', `mouse: it turns twice as far: ${twiceAsFar}`);
  await on(tab, () => {
    const { pad } = window.pad;
    window.pad.send({ do: 'display', display: { ...pad.chrome().display, hand: { turn: 1 } } });
  });
  await shift([600, 700], [640, 620]);
  const zooms = await on(tab, moved);
  check(zooms.length && zooms.every(([how, x, y]) => how === 2 && Math.hypot(x - zooms[0][1], y - zooms[0][2]) < 0.01), `mouse: with Shift it zooms about one place: ${zooms[0]}`);
  check(Math.abs(zooms.reduce((k, z) => k * z[3], 1) - Math.exp(80 / 160)) < 0.01, 'mouse: closer, as much as on the zoom key');
  await tab.pan([600, 700], [700, 660]);
  check((await kinds()) === '1', 'mouse: and the wheel moves it');
  await on(tab, roll, [600, 300], { ...notch, buttons: 4 });
  check((await kinds()) === '', 'mouse: and does not zoom meanwhile');
  await twice([600, 700]);
  await until(tab, () => window.moved.at(-1)?.[0], (how) => how === 4, 'mouse: pressed twice it shows all');
  await on(tab, moved);
  await until(tab, open, (o) => !o, 'mouse: and no window stays open');
  await until(tab, picked, (n) => n === 1, 'mouse: the block is still picked');
  await press('right', 2, [600, 700], [602, 701], [601, 702], [602, 700], [600, 702], [602, 702]);
  await release('right', [602, 702]);
  await until(tab, () => window.pad.pad.chrome().tool, (t) => t === 'line', 'mouse: a right click takes the last command, though the hand trembles');
  check((await kinds()) === '' && !(await on(tab, open)), 'mouse: it turns nothing and opens nothing');
  await tab.key('Escape');

  // A trackpad has no other button to turn with: two fingers do, with Shift they move the view, and a pinch comes closer.
  await on(tab, pause);
  for (const [e, how, what] of [
    [{ deltaX: 8, deltaY: 20, wheelDeltaX: -24, wheelDeltaY: -60 }, '0,-2.1,-5.3', 'two fingers on a trackpad turn it, stiffly'],
    [{ deltaX: 8, deltaY: 20, wheelDeltaX: -24, wheelDeltaY: -60, shiftKey: true }, '1,-8,-20', 'with Shift they move it'],
  ]) {
    await on(tab, roll, [600, 300], e);
    const [to] = await on(tab, moved);
    check(String(to.map((n) => Math.round(n * 10) / 10)) === how, `mouse: ${what}: ${to}`);
  }
  await on(tab, roll, [600, 300], { deltaY: -2.5, wheelDeltaY: 7.5, ctrlKey: true });
  check((await kinds()) === '2', 'mouse: and a pinch comes closer');

  // A tool that waits for a place has it where the button is let go.
  await on(tab, () => window.pad.solids.keys.zoom_all());
  await on(tab, send, { do: 'pick', tool: 'select' });
  await tab.click(...(await until(tab, solid, Boolean, 'mouse: the block is in sight')));
  await until(tab, picked, (n) => n === 1, 'mouse: a click picks it');
  await on(tab, send, { do: 'run', id: 'move' });
  await until(tab, () => window.pad.pad.chrome().aims, Boolean, 'mouse: Move has the block and waits for a place');
  await on(tab, moved);
  const at3d = block.map(Math.round);
  await tab.drag([at3d[0] - 200, at3d[1] + 60], [at3d[0] - 100, at3d[1] + 60]);
  await until(tab, () => Boolean(window.pad.pad.space()?.run), Boolean, 'mouse: a drag gives it the place where it ends');
  check((await kinds()) === '' && (await on(tab, windowed)) === null, 'mouse: and draws no window');
} finally {
  await close();
}
