// A sketch's own layers in the window (2.7): with a sketch in hand the list is its, in 2D it is the project's again. Made, named,
// drawn on, hidden and removed with what lies on them after a yes, each by its key.

import { check } from './common.mjs';
import { drawn, list, on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const shown = () => [...document.querySelectorAll('#layers .layer')].map((r) =>
  `${r.classList.contains('on') ? '*' : ''}${r.querySelector('.name').textContent} ${r.querySelector('output').textContent}${r.classList.contains('hidden') ? ' hidden' : ''}`).join();
const sub = () => document.querySelector('#layers .f-head span').textContent;
/** The key in the row of a layer, or at the foot of the window, that says this. */
const key = (name, text) => {
  const el = [...document.querySelectorAll(name ? `#layers .layer[aria-label="${name}"] button` : '#layers .f-last button, #layer-settings button')]
    .find((b) => b.offsetParent && !b.disabled && (b.textContent.trim() === text || b.title.startsWith(text) || b.ariaLabel?.includes(text)));
  el?.click();
  return Boolean(el);
};
const press = (tab, name, text) => until(tab, key, Boolean, `sketch layers: the key ${text} is there`, name, text);
const named = async (tab, name) => {
  await until(tab, () => document.activeElement.ariaLabel, (l) => l === 'Layer name', 'sketch layers: a new layer waits for its name');
  await on(tab, (name) => {
    const input = document.activeElement;
    input.value = name;
    input.blur();
  }, name);
};

try {
  const tab = await browser.tab();
  await tab.still();
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'new_layer', name: 'Walls' });
  await on(tab, send, { do: 'mode', mode: 'sketch' });
  await tab.drag([500, 300], [600, 340], [700, 300]);
  await until(tab, () => window.pad.pad.chrome().in_sketch?.sketch, Boolean, 'sketch layers: a mark lays a sketch');
  await list(tab, 'layers');
  await until(tab, shown, (s) => s === '*No layer 1', 'sketch layers: it has none yet, and the project’s are not shown');
  check((await on(tab, sub)) === 'of Sketch 1', `sketch layers: the window says whose they are: ${await on(tab, sub)}`);

  await press(tab, null, 'Add layer');
  await named(tab, 'Shadows');
  await until(tab, shown, (s) => s === 'No layer 1,*Shadows –', 'sketch layers: a new one is in hand by its name');
  await tab.drag([500, 400], [600, 440], [700, 400]);
  await until(tab, shown, (s) => s === 'No layer 1,*Shadows 1', 'sketch layers: what is drawn lies on it');
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(`${process.env.SHOT}-sketch-layers.png`, Buffer.from(await tab.shot(), 'base64'));
  await press(tab, 'Shadows', 'Shadows: Shown');
  await press(tab, 'Shadows', 'Shadows: Faded');
  await until(tab, shown, (s) => s === 'No layer 1,*Shadows 1 hidden', 'sketch layers: its eye hides it');

  await on(tab, send, { do: 'mode', mode: 'design' });
  await drawn(tab); // each mode opens its own list first
  await list(tab, 'layers');
  await until(tab, shown, (s) => s.includes('*Walls –') && !s.includes('Shadows'), 'sketch layers: in 2D the list is the project’s');
  await on(tab, send, { do: 'mode', mode: 'sketch' });
  await on(tab, () => window.pad.send({ do: 'select', sheet: window.pad.pad.chrome().sheets.find((s) => s.name === 'Sketch 1').id }));
  await drawn(tab);
  await list(tab, 'layers');
  await until(tab, shown, (s) => s === 'No layer 1,*Shadows 1 hidden', 'sketch layers: and back on the sketch its own');

  await press(tab, 'Shadows', 'Remove Shadows');
  await press(tab, null, 'Remove');
  await press(tab, null, 'Yes, remove');
  await until(tab, shown, (s) => s === '*No layer 1', 'sketch layers: removed with what lay on it, after a yes');
  await on(tab, send, { do: 'undo' });
  await until(tab, shown, (s) => s.includes('Shadows 1 hidden'), 'sketch layers: one undo brings both back');

  await list(tab, 'sketches');
  await until(tab, () => {
    const el = document.querySelector('#layers .sheet.on .edit');
    el?.click();
    return Boolean(el);
  }, Boolean, 'sketch layers: the sketch in hand has its settings');
  await until(tab, () => {
    const el = [...document.querySelectorAll('#sheet-settings button')].find((b) => b.textContent.trim() === 'Copy');
    el?.click();
    return Boolean(el);
  }, Boolean, 'sketch layers: there it is copied');
  const copies = () => window.pad.pad.chrome().sheets.filter((s) => s.name.startsWith('Sketch')).map((s) => `${s.name}${s.id === window.pad.pad.chrome().sheet ? '*' : ''}`).join();
  await until(tab, copies, (s) => s === 'Sketch 1,Sketch 1 copy*', 'sketch layers: the copy is in hand');
  await list(tab, 'layers');
  await until(tab, shown, (s) => s.includes('Shadows 1 hidden'), 'sketch layers: with a layer of its own and the mark on it');
  await on(tab, send, { do: 'undo' });
  await until(tab, copies, (s) => s === 'Sketch 1*' || s === 'Sketch 1', 'sketch layers: one undo takes it back');
} finally {
  await close();
}
