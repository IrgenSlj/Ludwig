// The size wheel in a real browser (C3): it follows a drag and a scroll from the first pixel, turns ten times finer with its
// Fine key or Shift, rests on the size when the hand lets go, and a double tap brings the default back.

import { writeFileSync } from 'node:fs';
import { check } from './common.mjs';
import { on, ready, served, until, wait } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
/** The size, where it stands on the wheel and what it draws, as the pad says. */
const now = () => {
  const { style, wheel } = window.pad.pad.chrome();
  return { size: style.pen.size, at: wheel.at, mm: wheel.mm };
};
const middle = (selector) => {
  const r = document.querySelector(selector)?.getBoundingClientRect();
  return r && [r.x + r.width / 2, r.y + r.height / 2];
};
/** Where the drum lies, in stops as it is long now. */
const drum = () => {
  const { height } = document.querySelector('.wheel .wedge').style;
  return -parseFloat(document.querySelector('.wheel .drum').style.getPropertyValue('--turn')) / (parseFloat(height) / 28);
};
const near = (a, b, by = 0.02) => Math.abs(a - b) <= by;

try {
  const tab = await browser.tab();
  await tab.size(1200, 900);
  await tab.open(url());
  await ready(tab);
  await on(tab, () => window.pad.send({ do: 'mode', mode: 'sketch' }));
  await on(tab, () => {
    window.pad.send({ do: 'display', display: { ...window.pad.pad.chrome().display, rest: { idle_s: 0, group_s: 0, plain_s: 0 } } });
  });
  await on(tab, send, { do: 'pick', tool: 'pen' });
  await on(tab, send, { do: 'style', size: 1 });
  const at = (place, what) => until(tab, now, (s) => near(s.at, place), `${what}: it stands at ${place}`);
  await at(12, 'to begin');
  const key = await until(tab, () => {
    const k = [...document.querySelectorAll('#values .key')].find((e) => e.title.startsWith('Size'));
    const r = k?.getBoundingClientRect();
    const at = r && [r.x + r.width / 2, r.y + r.height / 2];
    return at && k.contains(document.elementFromPoint(...at)) && at; // in its place, which it takes at the next frame
  }, Boolean, 'the size has a key');

  // Scrolled over its key, closed: a little turns it a little, and one notch of a mouse wheel is a stop.
  const scroll = (x, y, by, modifiers = 0) => tab.mouse('mouseWheel', x, y, { deltaX: 0, deltaY: 0, ...by, modifiers });
  await scroll(...key, { deltaY: -14 });
  await at(12.5, 'a scroll of 14 px');
  await wait(250); // the scroll has ended
  await scroll(...key, { deltaY: -100 });
  await at(13.5, 'a notch up');
  await wait(250);
  await scroll(...key, { deltaY: 100 });
  await at(12.5, 'a notch down');
  await wait(250);
  await scroll(...key, { deltaX: 100 }, 8);
  await at(12.4, 'a notch down with Shift, which some systems turn sideways');
  await on(tab, send, { do: 'style', size: 1 });
  await at(12, 'set again');

  // Open: a drag of two stops and a half, past the first 3 px that tell it from a tap.
  await tab.click(...key);
  const wheel = await until(tab, () => {
    const r = document.querySelector('#column .wheel')?.getBoundingClientRect();
    return r && [r.x + r.width / 2, r.y + r.height / 2];
  }, Boolean, 'a tap on the key opens the wheel');
  const [x, y] = wheel;
  const pull = async (by, modifiers = 0) => {
    const left = { button: 'left', clickCount: 1, modifiers };
    await tab.mouse('mouseMoved', x, y);
    await tab.mouse('mousePressed', x, y, { ...left, buttons: 1 });
    await tab.mouse('mouseMoved', x, y - 4 * Math.sign(by), { button: 'left', buttons: 1, modifiers });
    for (let i = 1; i <= 10; i++) await tab.mouse('mouseMoved', x, y - 4 * Math.sign(by) - (by * i) / 10, { button: 'left', buttons: 1, modifiers });
    return () => tab.mouse('mouseReleased', x, y - 4 * Math.sign(by) - by, left);
  };
  let drop = await pull(35);
  await at(14.5, 'a drag of 35 px');
  check(near(await on(tab, drum), 14.5), 'the drum follows the hand');
  await drop();
  drop = await pull(-34);
  await at(12, 'near a stop it rests on it');
  check(near(await on(tab, drum), 14.5 - 34 / 14), 'while the drum stays with the hand');
  await drop();
  await until(tab, drum, (d) => near(d, 12), 'let go, the drum rests there too');
  if (process.env.SHOT) writeFileSync(process.env.SHOT, Buffer.from(await tab.shot(), 'base64'));

  // Finely: by Shift, and by the key under the wheel, which is up again when the wheel is opened anew.
  drop = await pull(14, 8);
  await at(12.1, 'a drag of a stop with Shift');
  await drop();
  await on(tab, send, { do: 'style', size: 1 });
  await tab.click(...await on(tab, middle, '#column > .key'));
  await until(tab, () => document.querySelector('#column > .key').getAttribute('aria-pressed'), (p) => p === 'true', 'the Fine key is down');
  drop = await pull(35);
  await at(12.25, 'a drag of 35 px, finely');
  check(near(await on(tab, drum), 12.25, 0.005), 'the drum is ten times as long, and still follows the hand');
  await drop();
  const read = () => document.querySelector('.wheel .out b').textContent;
  await until(tab, read, (t) => /^\d\.\d{3} mm$/.test(t), 'and says thousandths of a mm');
  await tab.key('Escape');
  await until(tab, () => !document.querySelector('#column .wheel'), Boolean, 'Escape closes it');
  await tab.click(...key);
  await until(tab, () => document.querySelector('#column > .key')?.getAttribute('aria-pressed'), (p) => p === 'false', 'opened again it is not fine');
  await until(tab, read, (t) => /^\d\.\d{2} mm$/.test(t), 'and says hundredths');

  // Two taps bring the default size back; a tap that trembles is still a tap.
  await on(tab, send, { do: 'style', size: 4 });
  await at(20, 'set to 4');
  await tab.twice(x, y);
  await at(12, 'a double tap');

  // Every move of the hand is a command: 120 of them, a second of dragging, leave the screen its time.
  const each = await on(tab, () => {
    const t = performance.now();
    for (let i = 0; i < 120; i++) window.pad.send({ do: 'turn', to: 5 + i / 9.7, fine: true });
    return (performance.now() - t) / 120;
  });
  check(each < 2, `a turn takes ${each.toFixed(2)} ms`);
} finally {
  await close();
}
