// The small line beside the pointer (V368, V400), with a real mouse and real keys: it follows the pointer, says what is typed, gives
// way at the window's edge, and a finger, 3D or the switch in Assist leaves it out.

import { writeFileSync } from 'node:fs';
import { check } from './common.mjs';
import { on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const line = () => {
  const el = document.getElementById('at-pointer');
  const { left, top, right, bottom } = el.getBoundingClientRect();
  return { text: el.hidden ? '' : el.textContent, left, top, right, bottom };
};

try {
  const tab = await browser.tab();
  const says = (test, what) => until(tab, line, test, `at pointer: ${what}`);
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Plan' });
  await on(tab, send, { do: 'mode', mode: 'design' });
  await on(tab, send, { do: 'assist', osnap: false, polar: false });
  await tab.mouse('mouseMoved', 400, 400);
  check((await on(tab, line)).text === '', 'at pointer: at rest it says nothing');
  await on(tab, send, { do: 'run', id: 'line' });
  await tab.click(400, 400);
  await tab.mouse('mouseMoved', 700, 400);
  const level = await says((l) => /^[\d.]+ {2}0°$/.test(l.text), 'a level line says its length and 0°');
  check(level.left > 700 && level.left < 730 && level.top > 400 && level.top < 430, `at pointer: it stands beside the pointer: ${JSON.stringify(level)}`);
  if (process.env.SHOT) writeFileSync(process.env.SHOT, Buffer.from(await tab.shot(), 'base64'));
  await tab.mouse('mouseMoved', 1195, 795);
  await says((l) => l.text && l.right < 1195 && l.bottom < 795, 'at the edge it goes to the other side');
  await tab.mouse('mouseMoved', 700, 400);
  for (const c of '2500') await tab.key(c);
  await says((l) => l.text === '2500  0°', 'what is typed stands in place of the length');
  await tab.key('Enter');
  await tab.key('Enter');
  const long = await until(tab, () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.meta.id === window.pad.pad.chrome().sheet).items.at(-1)?.body, Boolean, 'at pointer: the line is drawn');
  const [a, b] = [long.start, long.spans[0].to];
  check(Math.abs(Math.hypot(b[0] - a[0], b[1] - a[1]) - 2500) < 1e-6 && Math.abs(b[1] - a[1]) < 1e-6, `at pointer: Enter draws what it said: ${JSON.stringify([a, b])}`);
  await on(tab, send, { do: 'run', id: 'line' });
  await tab.click(400, 300);
  await on(tab, send, { do: 'run', id: 'at_pointer' });
  await tab.mouse('mouseMoved', 720, 300);
  await says((l) => l.text === '', 'its switch leaves it out');
  await on(tab, send, { do: 'run', id: 'at_pointer' });
  await tab.mouse('mouseMoved', 730, 300);
  await says((l) => l.text !== '', 'and brings it back');
  await on(tab, send, { do: 'mode', mode: '3d' });
  await says((l) => l.right === 0, '3D has marks of its own');
} finally {
  await close();
}
