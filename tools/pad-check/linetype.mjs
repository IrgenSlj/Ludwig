// A line type made by hand on a phone, in ten taps at most (2.5, V282), and a hatch without a colour (V281).

import { writeFileSync } from 'node:fs';
import { check } from './common.mjs';
import { on, ready, served, until, wait } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const pen = () => window.pad.pad.chrome().style.pen;
/** The middle of the one that shows, once it rests and lies on the screen. */
const spot = (css) => {
  const el = [...document.querySelectorAll(css)].find((e) => e.checkVisibility());
  if (!el) return null;
  const r = el.getBoundingClientRect();
  const at = [r.x + r.width / 2, r.y + r.height / 2];
  return el.contains(document.elementFromPoint(...at)) ? at : null;
};
const items = () => JSON.parse(window.pad.pad.book()).sheets.flatMap((s) => s.items).filter((i) => !i.meta.deleted);

try {
  const tab = await browser.tab();
  await tab.handheld(390, 844);
  await tab.open(url());
  await ready(tab);
  let taps = 0;
  const tap = async (css) => {
    let was = null;
    const at = await until(tab, spot, (now) => {
      const rests = now && was && now[0] === was[0] && now[1] === was[1];
      was = now;
      return rests;
    }, `${css} can be tapped`, css);
    if (!at) throw new Error(`${css} cannot be tapped: it is not there, or something lies over it`);
    taps += 1;
    await tab.tap(...at);
  };
  await on(tab, send, { do: 'mode', mode: 'design' });
  await on(tab, send, { do: 'pick', tool: 'polyline' });

  await tap('#values [aria-label^="Line"]');
  await tap('#column [data-value="make"]');
  await until(tab, () => document.querySelectorAll('#line-type .pieces button').length, (n) => n === 4, 'the window has a strip of four pieces');
  await tap('#line-type .pieces button:nth-child(3)');
  await until(tab, () => document.querySelector('#line-type .pieces button:nth-child(3)')?.className, (c) => c === 'dot', 'a tap makes the third a dot');
  await tap('#line-type .pieces button:nth-child(1)');
  await tap('#line-type .pieces button:nth-child(1)');
  await tap('#line-type .pieces button:nth-child(1)');
  await until(tab, () => document.querySelector('#line-type .pieces button')?.className, (c) => c === 'line', 'three taps go round: dot, gap, line');
  const at = await until(tab, spot, Boolean, 'a slider says how strong the piece is', '#line-type .slider:last-of-type input');
  taps += 1;
  await tab.tap(at[0] - 30, at[1]);
  if (process.env.LINETYPE) writeFileSync(process.env.LINETYPE, Buffer.from(await tab.shot(), 'base64'));
  await tap('#line-type .actions .inked');
  const said = await until(tab, pen, (p) => p.dash.startsWith('made '), 'Use gives it to the pen');
  check(/^made 10@\d0 -3 0 -3$/.test(said.dash), `it is what was made: ${said.dash}`);
  check(taps <= 10, `${taps} taps`);
  check(await on(tab, () => !document.querySelector('#line-type').checkVisibility()), 'the window goes');
  await until(tab, () => document.querySelector('#values [aria-label^="Line"]')?.ariaLabel, (l) => /Line type 1/.test(l), 'the project calls it Line type 1');

  // A drag along a piece is its length.
  await tap('#values [aria-label^="Line"]');
  check((await on(tab, () => document.querySelectorAll('#column [data-value^="made "]').length)) === 1, 'it is kept beside the others');
  await tap('#column [data-value="make"]');
  const piece = await until(tab, spot, Boolean, 'the strip opens with it', '#line-type .pieces button:nth-child(1)');
  await tab.touch('touchStart', piece);
  for (let i = 1; i <= 5; i++) await tab.touch('touchMove', [piece[0] + 8 * i, piece[1]]);
  await wait(200); // it rests where it is right: one that leaves in full swing takes the next tap along on Linux (2026-12-31)
  await tab.touch('touchEnd');
  await wait(100);
  await tap('#line-type .actions .inked');
  await until(tab, pen, (p) => /^made 20@/.test(p.dash), 'forty px are ten line widths');

  // The project keeps them by a name, for whoever opens its file next (2.18, V403).
  const kept = () => window.pad.pad.chrome().line_types.map((l) => l.name).join();
  check((await on(tab, kept)) === 'Line type 1,Line type 2', 'other pieces are another line type');
  check(await on(tab, () => JSON.parse(window.pad.pad.book()).line_types.length === 2), 'the file has both');
  await tap('#values [aria-label^="Line"]');
  await tap('#column [data-value="make"]');
  await tap('#line-type [aria-label="Name"]');
  await on(tab, () => document.activeElement.select());
  await tab.type('Fence');
  await tap('#line-type .actions .inked');
  await until(tab, kept, (names) => names === 'Line type 1,Fence', 'the same pieces under another name are called that');
  await tap('#values [aria-label^="Line"]');
  await until(tab, () => [...document.querySelectorAll('#column .name')].map((n) => n.textContent), (names) => names.includes('Fence'), 'and offered by it');
  await tap('#column [data-value="make"]');
  await tap('#line-type [aria-label="Take Fence out of the project"]');
  await until(tab, kept, (names) => names === 'Line type 1', 'it is taken out by one key');
  await tap('#line-type .close, #line-type [aria-label="Close"]');

  // A hatch of no colour is its outline alone.
  await on(tab, send, { do: 'pick', tool: 'hatch' });
  await tap('#values [aria-label^="Colour"]');
  await tap('#column [data-value="none"]');
  await until(tab, pen, (p) => p.outline?.startsWith('alone '), 'the first choice of its colour is none');
  await until(tab, () => document.querySelector('#values [aria-label^="Colour"]')?.ariaLabel, (l) => /No colour/.test(l), 'and its key says so');
  await tap('#values [aria-label^="Outline"]');
  await until(tab, () => Boolean(document.querySelector('#column [data-value="medium"]')), Boolean, 'the outline has its colours');
  check(await on(tab, () => !document.querySelector('#column [data-value="none"]')), 'and no None: a hatch has one of the two');
  check((await on(tab, items)).length === 0, 'nothing was drawn by it');
} finally {
  await close();
}
