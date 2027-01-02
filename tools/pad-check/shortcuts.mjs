// The one-key shortcuts in the page (V150, T4): real keys with the command line closed, in 2D, 3D and Sketch, and what the
// keys on the screen say of them.

import { writeFileSync } from 'node:fs';
import { check } from './common.mjs';
import { drawn, on, ready, served, until, wait } from './page.mjs';

const [CTRL, SHIFT] = [2, 8];
const { url, browser, close } = await served();
try {
  const tab = await browser.tab();
  const shot = async (name) => process.env.SHOT && writeFileSync(`${process.env.SHOT}-${name}.png`, Buffer.from(await tab.shot(), 'base64'));
  const tool = () => window.pad.pad.chrome().current;
  // The page draws its keys, and takes a mode's letters, with its next frame; a hand is slower than that, a check is not.
  const drawn = () => on(tab, () => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => done(true)))));
  const press = async (key, wanted, modifiers = 0) => {
    await until(tab, () => window.pad.pad.chrome().keys.map((k) => k.id), (ids) => ids.includes(wanted), `shortcuts: ${wanted} has a key here`);
    await drawn();
    await tab.key(key, modifiers);
    await until(tab, tool, (s) => s === wanted, `shortcuts: ${modifiers ? 'Shift ' : ''}${key} starts ${wanted}`);
  };
  const middle = (q) => on(tab, (q) => {
    const r = document.querySelector(q).getBoundingClientRect();
    return [(r.left + r.right) / 2, (r.top + r.bottom) / 2];
  }, q);

  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  await until(tab, () => !document.getElementById('line-key').hidden, (s) => s, 'shortcuts: 2D is there');

  // One key at once; Shift for its relative; the line in hand is closed by C, held a little long or not.
  await press('r', 'rectangle');
  await press('p', 'polyline');
  for (const at of [[500, 300], [800, 300], [800, 500]]) {
    await tab.click(...at);
    await wait(500); // each a tap of its own
  }
  await on(tab, () => {
    for (const repeat of [false, true, true]) window.dispatchEvent(new KeyboardEvent('keydown', { key: 'c', repeat, bubbles: true }));
  });
  await until(tab, () => window.pad.pad.book().includes('"closed":true') || !window.pad.pad.chrome().keys.some((k) => k.id === 'close'),
    (s) => s, 'shortcuts: C closes the line');
  check((await on(tab, tool)) === 'polyline', 'shortcuts: a held C starts no copy after it');
  await press('C', 'circle', SHIFT);

  // A key of the rail pressed with the mouse keeps the focus; the letters work on.
  await tab.click(...(await middle('#rail .key[data-hue="lines"]')));
  await press('d', 'dimension');
  await press('v', 'select');

  // The names beside an open column say the letters.
  await drawn();
  await on(tab, () => document.querySelector('#rail .key[data-hue="modify"]').dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight', bubbles: true })));
  const says = () => [...document.querySelectorAll('#column.on .key')].map((k) => `${k.dataset.pick} ${k.querySelector('kbd')?.textContent ?? ''}`);
  await until(tab, says, (s) => s.includes('trim K') && s.includes('extend Shift K'), 'shortcuts: the column says the letters');
  await until(tab, () => getComputedStyle(document.getElementById('hint')).opacity, (s) => s === '0', 'shortcuts: the hint does not lie over the column');
  await shot('column');
  // They can be put off, and stay so (V247).
  const seen = () => getComputedStyle(document.querySelector('#column.on .key kbd')).display !== 'none';
  check(await on(tab, seen), 'shortcuts: the letters show at first');
  const box = () => [...document.querySelectorAll('label.row')].find((l) => l.textContent === 'Letters beside the keys').querySelector('input').click();
  const kept = () => {
    const at = Object.keys(localStorage).find((k) => k.startsWith('ludwig.prefs/1'));
    return [getComputedStyle(document.querySelector('#column.on .key kbd')).display !== 'none', JSON.parse(localStorage.getItem(at)).display.shown.letters].join();
  };
  await on(tab, box);
  await until(tab, kept, (s) => s === 'false,false', 'shortcuts: a setting puts them off, and is kept');
  await on(tab, box);
  await until(tab, kept, (s) => s === 'true,true', 'shortcuts: and on again');

  // Each sign has its name in sight, and a press on the name is one on the key (OC18d).
  const plain = () => [...document.querySelectorAll('#column.on .key .name')].filter((n) => getComputedStyle(n).opacity !== '1').length;
  await until(tab, plain, (n) => n === 0, 'shortcuts: every sign of an open menu has its name beside it');
  await tab.click(...(await middle('#column.on .key[data-pick="trim"] .name')));
  await until(tab, tool, (t) => t === 'trim', 'shortcuts: a press on a name takes the tool');
  await tab.key('Escape');
  await press('v', 'select');

  // Zoom (V190) waits, and says for what: a letter, or a window drawn over the sheet. The menu of the zoom key has the same. The key
  // Z waits for nothing: it shows the selection, or all that is drawn (V423).
  const zoom = () => window.pad.pad.chrome().zoom;
  const waits = () => window.pad.pad.chrome().keys.some((k) => k.chord === 'a' && k.id === 'zoom_all');
  const hint = () => [getComputedStyle(document.getElementById('hint')).opacity, document.getElementById('hint').firstElementChild.textContent];
  const z = async () => {
    await on(tab, () => void window.pad.send({ do: 'run', id: 'zoom' }));
    await until(tab, waits, (s) => s, 'shortcuts: Zoom waits for a letter');
    await drawn();
  };
  await z();
  await until(tab, hint, ([seen, says]) => seen === '1' && says.includes('Draw a window'), 'shortcuts: the hint says what Zoom waits for');
  await tab.key('a');
  await until(tab, waits, (s) => !s, 'shortcuts: a letter is enough');
  const whole = await on(tab, zoom);
  await tab.key('=');
  await until(tab, zoom, (n) => n > whole, 'shortcuts: = comes closer, though a key of the rail has the focus');
  await tab.key('z');
  await until(tab, zoom, (n) => Math.abs(n / whole - 1) < 1e-9, 'shortcuts: Z alone shows all that is drawn');
  check(!(await on(tab, waits)), 'shortcuts: and waits for nothing');
  await z();
  await tab.drag([500, 300], [800, 500]);
  await until(tab, zoom, (n) => n > 2 * whole, 'shortcuts: a window drawn after Zoom fills the view');
  check((await on(tab, tool)) === 'select' && !(await on(tab, waits)), 'shortcuts: then the tool goes on');
  const choose = async (name) => {
    // The menu stays open after a choice, for the next one.
    if (!(await on(tab, () => document.getElementById('column').classList.contains('on')))) await tab.click(...(await middle('#foot .key[aria-haspopup="true"]')));
    await until(tab, () => [...document.querySelectorAll('#column.on .key')].map((k) => k.getAttribute('aria-label')),
      (names) => names.some((n) => n?.startsWith(name)), `shortcuts: the zoom key offers ${name}`);
    await drawn();
    await tab.click(...(await middle(`#column.on .key[aria-label^="${name}"]`)));
  };
  await choose('Home');
  await until(tab, hint, ([seen, says]) => seen === '1' && says.includes('No home yet'), 'shortcuts: with no home kept, it asks for one');
  await shot('home');
  await tab.key('a');
  await until(tab, () => JSON.parse(window.pad.pad.book()).sheets.some((s) => s.head.home), (s) => s, 'shortcuts: what is chosen is kept as home');
  await tab.key('=');
  await wait(500); // a press of its own on the zoom key, not the second of two
  await choose('Home');
  await until(tab, zoom, (n) => Math.abs(n / whole - 1) < 1e-9, 'shortcuts: Home in the menu');
  await choose('Window');
  await until(tab, () => document.getElementById('column').classList.contains('on'), (s) => !s, 'shortcuts: the menu makes way for the window');
  await tab.drag([800, 500], [500, 300]);
  await until(tab, zoom, (n) => n > 2 * whole, 'shortcuts: Window in the menu');
  await z();
  await tab.key('Escape');
  await until(tab, waits, (s) => !s, 'shortcuts: Escape lets it go');

  // Open, the line takes the letters and the names say the short ones; a chord works on.
  await tab.click(...(await middle('#line-key')));
  await until(tab, () => document.getElementById('line').classList.contains('on'), (s) => s, 'shortcuts: the line opens');
  await tab.key('m');
  check((await on(tab, tool)) === 'select' && (await on(tab, () => document.querySelector('#line input').value)) === 'm', 'shortcuts: an open line takes the letter');
  await tab.key('Escape');
  await until(tab, () => document.querySelector('#rail .key[data-hue="modify"]').title, (s) => s.includes('(TR)'), 'shortcuts: a key says its short name');
  const undone = await on(tab, () => window.pad.pad.chrome().can_redo);
  await tab.key('z', CTRL);
  await until(tab, () => window.pad.pad.chrome().can_redo, (s) => s && !undone, 'shortcuts: undo works with the line open');
  // Closed by its key, or after any button or slider is pressed, the letters start commands again.
  await tab.click(...(await middle('#line-key')));
  check((await on(tab, () => document.activeElement.id)) === 'line-key', 'shortcuts: the key just pressed has the focus');
  await press('r', 'rectangle');
  await on(tab, () => {
    const slider = document.createElement('input');
    slider.type = 'range';
    document.body.append(slider);
    slider.focus();
  });
  await press('v', 'select');
  await on(tab, () => document.activeElement.remove());

  // Ctrl and a number opens a window, and puts it away again (V289).
  await on(tab, () => window.pad.send({ do: 'row', id: 'line', args: { refs: [[0, 0], [500, 0]] } }));
  await tab.key('a', CTRL);
  const there = () => [...document.querySelectorAll('.framed')].filter((w) => w.checkVisibility()).map((w) => w.id).sort().join();
  const before = await on(tab, there);
  for (const [number, id] of [['2', 'sift'], ['3', 'layers'], ['8', 'agent'], ['9', 'line']]) {
    await tab.key(number, CTRL);
    await until(tab, there, (s) => s.split(',').includes(id) && s !== before, `shortcuts: Ctrl ${number} opens ${id}`);
    await tab.key(number, CTRL);
    await until(tab, there, (s) => s === before, `shortcuts: and puts ${id} away`);
  }

  // 3D has its own letters, right after its key is pressed.
  await tab.click(...(await on(tab, () => {
    const r = [...document.querySelectorAll('button')].find((b) => b.textContent.trim() === '3D').getBoundingClientRect();
    return [(r.left + r.right) / 2, (r.top + r.bottom) / 2];
  })));
  await until(tab, () => window.pad.pad.chrome().keys.some((k) => k.chord === 's' && k.id === 'subtract'), (is) => is, 'shortcuts: the keys are those of 3D');
  await press('s', 'subtract');
  await tab.key('Escape');

  // Sketch: the media; a letter typed in a note is only text.
  await on(tab, () => window.pad.send({ do: 'mode', mode: 'sketch' }));
  await press('b', 'brush');
  await press('N', 'pen', SHIFT);

  // The painter's keys (V624): two digits typed fast are one percent; a digit with Alt is the key, whatever it types on this keyboard; Caps Lock.
  const style = () => [Math.round((window.pad.pad.chrome().style.pen.opacity ?? 1) * 100), window.pad.pad.chrome().prefs.stabilization].join();
  const both = (events) => on(tab, (events) => void events.forEach((e) => window.dispatchEvent(new KeyboardEvent('keydown', { bubbles: true, ...e }))), events);
  await both([{ key: '4', code: 'Digit4' }, { key: '5', code: 'Digit5' }]);
  await until(tab, style, (s) => s.startsWith('45,'), 'shortcuts: 4 and 5 are 45 percent');
  await both([{ key: '£', code: 'Digit3', altKey: true }, { key: '∞', code: 'Digit5', altKey: true }]);
  await until(tab, style, (s) => s === '45,35', 'shortcuts: with Alt they steady the hand');
  const pointer = () => document.documentElement.style.getPropertyValue('--drawing');
  await drawn(tab); // or it is still the sign of the tool before
  const signed = await on(tab, pointer);
  await both([{ key: 'CapsLock', code: 'CapsLock', modifierCapsLock: true }]);
  await until(tab, pointer, (s) => s !== signed, 'shortcuts: Caps Lock gives a fine cross');
  await both([{ key: 'Shift' }]);
  await until(tab, pointer, (s) => s === signed, 'shortcuts: and off again the sign of the tool');
  const keys = () => document.querySelector('#painters-keys').checked;
  await on(tab, () => document.querySelector('#painters-keys').click());
  await until(tab, () => window.pad.pad.chrome().prefs.painter, (is) => is === false, 'shortcuts: a setting puts them off');
  await on(tab, () => window.pad.send({ do: 'typed', text: 'set painters keys on' }));
  await until(tab, keys, (is) => is, 'shortcuts: and typed they are on again');
  await press('t', 'text');
  await tab.click(600, 400);
  await until(tab, () => document.activeElement.matches('textarea, input'), (s) => s, 'shortcuts: a note takes the typing');
  await tab.key('b');
  check((await on(tab, tool)) === 'text', 'shortcuts: a letter in a note starts nothing');
} finally {
  await close();
}
