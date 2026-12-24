// A program's proposal in the page (N3.7d): the panel at the side shows it with a yes and a no, a yes saves it as one step to
// undo, and a no with words goes back to the program.

import { check } from './common.mjs';
import { on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
/** What a program does over the page's own line: reads, proposes, and asks to save. */
const ask = (q) => JSON.parse(window.pad.answer(JSON.stringify(q)));
const propose = (args) => {
  const ask = (q) => JSON.parse(window.pad.answer(JSON.stringify(q)));
  const { session, revision, sheet } = ask({ ask: 'read' });
  const at = { session, revision, sheet };
  const { record } = ask({ ask: 'propose', at, request: { checks: [], ...args } });
  return { ask: 'commit', at, proposal: record.proposal, person: true };
};
const panel = () => {
  const p = document.querySelector('#agent');
  const text = (q) => p.querySelector(q)?.textContent ?? null;
  const shown = getComputedStyle(p).display !== 'none';
  const items = JSON.parse(window.pad.pad.book()).sheets.flatMap((s) => s.items ?? []).filter((i) => !i.meta.deleted).length;
  return { shown, asks: text('.asks'), yes: text('.yes'), no: text('.no'), before: text('details'), items };
};
const line = { id: 'line', args: { refs: [[0, 0], [60, 40]] } };
try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.open(url('ludwig'));
  await ready(tab);
  check(!(await on(tab, panel)).shown, 'no panel before a program proposes');

  const first = await on(tab, propose, line);
  let got = await until(tab, panel, (p) => p.shown, 'a proposal opens the panel');
  check(/^Line on .+: makes 1 item/.test(got.asks) && got.yes === 'Yes' && got.no === 'No', `it says what: ${got.asks}`);
  check((await on(tab, ask, first)).waiting === true && got.items === 0, 'the program waits, and nothing is drawn yet');
  await on(tab, () => document.querySelector('#agent .yes').click());
  got = await until(tab, panel, (p) => p.items === 1 && p.yes === null, 'a yes draws it');
  check(got.yes === null && /Saved/.test(got.before), `and the panel says so: ${got.before}`);
  check((await on(tab, ask, first)).revision > first.at.revision, 'the program finds it saved');

  const second = await on(tab, propose, line);
  await until(tab, panel, (p) => p.yes === 'Yes', 'the next one asks again');
  // What is typed here is no key of the drawing, and Enter is a no with words.
  await on(tab, () => document.querySelector('#agent input').focus());
  await tab.type('longer');
  await on(tab, () => document.activeElement.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true })));
  got = await until(tab, panel, (p) => p.yes === null, 'a word and Enter answers it');
  const { refused } = await on(tab, ask, second);
  check(refused.code === 'declined' && refused.message.endsWith('said: longer'), `the word goes back: ${refused.message}`);
  check(got.items === 1 && /No: longer/.test(got.before), `the panel keeps it: ${got.before}`);

  // One whose check fails can only be turned down; a stroke of the hand takes it away.
  await on(tab, propose, { ...line, checks: [{ item: 0, length: 5 }] });
  await until(tab, panel, (p) => p.no === 'No' && p.yes === null, 'no yes for one that failed its check');
  await on(tab, () => window.pad.send({ do: 'undo' }));
  got = await until(tab, panel, (p) => p.asks === null && p.items === 0, 'the drawing changed: nothing left to answer');
  check(/The drawing changed first/.test(got.before), 'and it says why');

  // On a sheet that is not open even a program that need not ask waits; the person can go and look, and a yes draws it there.
  const page = await on(tab, () => window.pad.pad.chrome().sheet);
  await on(tab, () => window.pad.send({ do: 'new_figure', name: 'Frame' }));
  const away = await on(tab, (args, sheet) => {
    const ask = (q) => JSON.parse(window.pad.answer(JSON.stringify(q)));
    const { session, revision } = ask({ ask: 'read' });
    const at = { session, revision, sheet };
    return { ask: 'commit', at, proposal: ask({ ask: 'propose', at, request: { checks: [], ...args } }).record.proposal };
  }, line, page);
  await until(tab, panel, (p) => p.yes === 'Yes', 'a change elsewhere is asked about');
  check((await on(tab, ask, away)).waiting === true, 'it waits, though the program was not told to ask');
  await on(tab, () => document.querySelector('#agent .there').click());
  await until(tab, () => ({ on: window.pad.pad.chrome().sheet, key: !!document.querySelector('#agent .there') }),
    (p) => p.on === page && !p.key, 'the key goes to its sheet');
  check((await on(tab, ask, away)).waiting === true, 'going there is no yes');
  await on(tab, () => document.querySelector('#agent .yes').click());
  await until(tab, panel, (p) => p.items === 1 && p.yes === null, 'a yes draws it there');
  if (process.env.SHOT) {
    const room = { id: 'polyline', args: { refs: [[0, 0], [400, 0], [400, 260], [0, 260]], closed: true } };
    await on(tab, propose, room);
    await until(tab, panel, (p) => p.yes === 'Yes', 'a room');
    await on(tab, () => document.querySelector('#agent .yes').click());
    await until(tab, panel, (p) => p.items === 1 && p.yes === null, 'drawn');
    await on(tab, () => window.pad.send({ do: 'run', id: 'zoom_fit' }));
    const [{ meta }] = await on(tab, () => JSON.parse(window.pad.pad.book()).sheets.flatMap((s) => s.items ?? []).filter((i) => !i.meta.deleted));
    await on(tab, propose, { id: 'move', args: { items: [meta.id], base: [0, 0], target: [60, 40] } });
    await until(tab, panel, (p) => p.yes === 'Yes', 'moved');
    (await import('node:fs')).writeFileSync(process.env.SHOT, Buffer.from(await tab.shot(), 'base64'));
  }
} finally {
  await close();
}
