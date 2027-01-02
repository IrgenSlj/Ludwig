// The folders of the lists of sketches and of scenes (V545): made of what is picked, named, folded, hidden as one, filled and emptied by
// dragging, taken apart and removed after a yes.

import { check } from './common.mjs';
import { hands, list, on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
/** The rows as they read, those in a folder after a `>`. */
const shown = (win) => [...document.querySelectorAll(`${win} :is([data-folder],[data-sheet],[data-is])`)]
  .map((r) => (r.dataset.folder ? `${r.querySelector('.name').innerText.replace(/\s+/g, ' ')}:` : `${r.classList.contains('inside') ? '>' : ''}${r.dataset.is ?? r.querySelector('.name').textContent}`)).join(', ');
const held = () => window.pad.pad.chrome().sheets.map((s) => `${s.name} ${s.folder ?? '-'}${s.hidden ? ' hidden' : ''}`).join(', ');
const middle = (at, text) => {
  const el = [...document.querySelectorAll(at)].find((e) => e.offsetParent && (!text || e.textContent.trim().startsWith(text)));
  const r = el?.getBoundingClientRect();
  return r && [r.left + Math.min(r.width / 2, 40), r.top + r.height / 2];
};
const pick = (at, text, how) => {
  const el = [...document.querySelectorAll(at)].find((e) => e.textContent.trim().startsWith(text));
  el.dispatchEvent(new MouseEvent('click', { bubbles: true, ...how }));
};
const type = (at, text) => {
  const field = document.querySelector(at);
  if (!field) return false;
  field.value = text;
  field.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
  return true;
};

try {
  const tab = await browser.tab();
  await tab.still();
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'mode', mode: 'sketch' });
  for (const name of ['Street', 'Hall', 'Garden']) await on(tab, send, { do: 'new_sheet', kind: 'trace', name });
  await list(tab, 'sketches');
  const reads = (want, what, win = '#layers') => until(tab, shown, (is) => is === want, `folders: ${what}: ${want}`, win);
  const press = async (at, text) => tab.click(...(await until(tab, middle, Boolean, `folders: ${at} ${text ?? ''} is there`, at, text)));
  await reads('Garden, Hall, Street', 'three sketches, the top one first');

  await on(tab, pick, '#layers [data-sheet] .name', 'Garden', { metaKey: true });
  await on(tab, pick, '#layers [data-sheet] .name', 'Hall', { metaKey: true });
  await until(tab, () => document.querySelectorAll('#layers .picked').length, (n) => n === 2, 'folders: two are picked');
  await press('#layers .new-folder');
  await until(tab, type, Boolean, 'folders: its name is typed at once', '#layers .folder input', 'First ideas');
  await reads('▾ First ideas 2:, >Garden, >Hall, Street', 'a folder of both');
  await press('#layers .folder .name', '▾');
  await reads('▸ First ideas 2:, Street', 'folded');
  await press('#layers .folder [aria-label^="Hide"]');
  await until(tab, held, (is) => is.endsWith('Street -, Hall First ideas hidden, Garden First ideas hidden'), 'folders: hidden as one');
  await on(tab, send, { do: 'undo' });
  await until(tab, held, (is) => is.endsWith('Street -, Hall First ideas, Garden First ideas'), 'folders: and one step back');

  const drag = async (from, to) => tab.drag(await on(tab, middle, ...from), await on(tab, middle, ...to));
  await drag(['#layers [data-sheet] .name', 'Street'], ['#layers .folder .name', '▸']);
  await reads('▾ First ideas 3:, >Garden, >Hall, >Street', 'one dropped on it goes in, and it opens');
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(process.env.SHOT, Buffer.from(await tab.shot(), 'base64'));

  await press('#layers .folder .more');
  await press('#sheet-folder button', 'Take apart');
  await reads('Garden, Hall, Street', 'taken apart, all stay');
  await on(tab, send, { do: 'undo' });
  await press('#layers .folder .more');
  await press('#sheet-folder button', 'Remove');
  await press('#sheet-folder button', 'Remove all');
  await until(tab, held, (is) => !/Garden|Hall|Street/.test(is), 'folders: removed after a yes, with all in it');
  await on(tab, send, { do: 'undo' });
  await until(tab, held, (is) => /Street.*Hall.*Garden/.test(is), 'folders: and back in one step');

  // The scenes of a folder stand beside each other, as they come in the show.
  await hands(tab, '3d');
  await on(tab, () => {
    const { pad } = window.pad;
    for (const [i, kept] of ['Gate', 'Court', 'Roof'].entries()) {
      pad.commit(pad.call({ id: 'view', args: { kept, stand: { middle: [0, 0, 0], turn: 60 * i, tilt: 20, height: 5000 } } }));
    }
  });
  await on(tab, () => document.getElementById('scenes-key').click());
  await reads('Gate, Court, Roof', 'three scenes', '#scenes');
  await on(tab, pick, '#scenes .one', '1', { metaKey: true });
  await on(tab, pick, '#scenes .one', '3', { metaKey: true });
  await press('#scenes .new-folder');
  await until(tab, type, Boolean, 'folders: and named', '#scenes .folder input', 'Outside');
  await reads('▾ Outside 2:, >Gate, >Roof, Court', 'two of them in a folder', '#scenes');
  check((await on(tab, () => window.pad.pad.chrome().scenes.all.map((s) => s.name).join())) === 'Gate,Roof,Court', 'folders: the show goes in that order');
} finally {
  await close();
}
