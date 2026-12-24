// The one-key shortcuts in the page (V150, T4): real keys with the command line closed, in 2D, 3D and Sketch, and what the
// keys on the screen say of them.

import { writeFileSync } from 'node:fs';
import { check } from './common.mjs';
import { on, ready, served, until, wait } from './page.mjs';

const [CTRL, SHIFT] = [2, 8];
const { url, browser, close } = await served();
try {
  const tab = await browser.tab();
  const shot = async (name) => process.env.SHOT && writeFileSync(`${process.env.SHOT}-${name}.png`, Buffer.from(await tab.shot(), 'base64'));
  const tool = () => window.pad.pad.chrome().current;
  const press = async (key, wanted, modifiers = 0) => {
    await tab.key(key, modifiers);
    await until(tab, tool, (s) => s === wanted, `shortcuts: ${modifiers ? 'Shift ' : ''}${key} starts ${wanted}`);
  };
  const middle = (q) => on(tab, (q) => {
    const r = document.querySelector(q).getBoundingClientRect();
    return [(r.left + r.right) / 2, (r.top + r.bottom) / 2];
  }, q);

  await tab.size(1200, 800);
  await tab.open(url('ludwig'));
  await ready(tab);
  await until(tab, () => !document.getElementById('line-key').hidden, (s) => s, 'shortcuts: 2D is there');

  // One key at once; Shift for its relative; the line in hand is closed by C, held a little long or not.
  await press('r', 'rectangle');
  await press('L', 'polyline', SHIFT);
  for (const at of [[500, 300], [800, 300], [800, 500]]) {
    await tab.click(...at);
    await wait(500); // each a tap of its own
  }
  await on(tab, () => {
    for (const repeat of [false, true, true]) window.dispatchEvent(new KeyboardEvent('keydown', { key: 'c', repeat, bubbles: true }));
  });
  await until(tab, () => window.pad.pad.book().includes('"closed":true') || !window.pad.pad.chrome().keys.some((k) => k.id === 'close'),
    (s) => s, 'shortcuts: C closes the line');
  check((await on(tab, tool)) === 'polyline', 'shortcuts: a held C starts no circle after it');
  await press('c', 'circle');

  // A key of the rail pressed with the mouse keeps the focus; the letters work on.
  await tab.click(...(await middle('#rail .key[data-hue="lines"]')));
  await press('d', 'dimension');
  await press('v', 'select');

  // The names beside an open column say the letters.
  await on(tab, () => document.querySelector('#rail .key[data-hue="modify"]').dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight', bubbles: true })));
  const says = () => [...document.querySelectorAll('#column .key')].map((k) => `${k.dataset.pick} ${k.querySelector('kbd')?.textContent ?? ''}`);
  await until(tab, says, (s) => s.includes('trim K') && s.includes('extend Shift K'), 'shortcuts: the column says the letters');
  await shot('column');
  await tab.key('Escape');

  // Open, the line takes the letters and the names say the short ones; a chord works on.
  await tab.click(...(await middle('#line-key')));
  await until(tab, () => document.getElementById('line').classList.contains('on'), (s) => s, 'shortcuts: the line opens');
  await tab.key('m');
  check((await on(tab, tool)) === 'select' && (await on(tab, () => document.querySelector('#line input').value)) === 'm', 'shortcuts: an open line takes the letter');
  await tab.key('Escape');
  check((await on(tab, () => document.querySelector('#rail .key[data-hue="modify"]').title)).includes('(TR)'), 'shortcuts: a key says its short name');
  const undone = await on(tab, () => window.pad.pad.chrome().can_redo);
  await tab.key('z', CTRL);
  await until(tab, () => window.pad.pad.chrome().can_redo, (s) => s && !undone, 'shortcuts: undo works with the line open');
  await tab.click(...(await middle('#line-key')));

  // 3D has its own letters.
  await on(tab, () => window.pad.send({ do: 'mode', mode: '3d' }));
  await until(tab, () => window.pad.solids.alone, (s) => s, 'shortcuts: 3D has the window');
  await press('s', 'subtract');
  await tab.key('Escape');

  // Sketch: the media; a letter typed in a note is only text.
  await tab.open(url('pad'));
  await ready(tab);
  await press('b', 'brush');
  await press('N', 'pen', SHIFT);
  await press('t', 'text');
  await tab.click(600, 400);
  await until(tab, () => document.activeElement.matches('textarea, input'), (s) => s, 'shortcuts: a note takes the typing');
  await tab.key('b');
  check((await on(tab, tool)) === 'text', 'shortcuts: a letter in a note starts nothing');
} finally {
  await close();
}
