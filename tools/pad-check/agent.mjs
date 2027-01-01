// A program's proposal in the page (N3.7d): the panel at the side shows it with a yes and a no, a yes saves it as one step to
// undo, and a no with words goes back to the program.

import { check } from './common.mjs';
import { on, ready, served, until, wait } from './page.mjs';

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
  return { shown, asks: text('.asks'), yes: text('.proposal .yes'), no: text('.proposal .no'), last: text('.log .step:last-child'), before: document.querySelectorAll('#agent .log .step').length, items };
};
const line = { id: 'line', args: { refs: [[0, 0], [60, 40]] } };
try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  check(!(await on(tab, panel)).shown, 'no panel before a program proposes');

  const first = await on(tab, propose, line);
  let got = await until(tab, panel, (p) => p.shown, 'a proposal opens the panel');
  check(/^Proposal: Line on .+Makes 1 item/.test(got.asks) && got.yes === 'Yes' && got.no === 'No', `it says what: ${got.asks}`);
  check((await on(tab, ask, first)).waiting === true && got.items === 0, 'the program waits, and nothing is drawn yet');
  await on(tab, () => document.querySelector('#agent .proposal .yes').click());
  got = await until(tab, panel, (p) => p.items === 1 && p.yes === null, 'a yes draws it');
  check(got.yes === null && /^Done\. Line on/.test(got.last), `and the panel says so: ${got.last}`);
  check((await on(tab, ask, first)).revision > first.at.revision, 'the program finds it saved');

  const second = await on(tab, propose, line);
  await until(tab, panel, (p) => p.yes === 'Yes', 'the next one asks again');
  // What is typed here is no key of the drawing, and Enter is a no with words.
  await on(tab, () => document.querySelector('#agent textarea').focus());
  await tab.type('longer');
  await on(tab, () => document.activeElement.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true })));
  got = await until(tab, panel, (p) => p.yes === null, 'a word and Enter answers it');
  const { refused } = await on(tab, ask, second);
  check(refused.code === 'declined' && refused.message.endsWith('said: longer'), `the word goes back: ${refused.message}`);
  check(got.items === 1 && /^No: longer/.test(got.last) && got.before === 2, `the panel keeps it: ${got.last}, ${got.before}`);

  // Folded, the line asks shortly and has both answers. "Change it" gives the caret to the field, and Yes waits for that.
  await on(tab, propose, line);
  await until(tab, panel, (p) => p.yes === 'Yes', 'a third one');
  const seen = () => {
    const there = (q) => Boolean(document.querySelector(`#agent ${q}`)?.checkVisibility({ visibilityProperty: true }));
    const off = document.querySelector('#agent .proposal .yes')?.disabled;
    return { open: there('.proposal'), asks: there('.question .yes'), field: there('textarea'), says: document.querySelector('#agent .question').textContent, off, caret: document.activeElement.tagName };
  };
  let at = await until(tab, seen, (w) => w.open && !w.asks && w.field, 'open, it is asked in the talk, over the field');
  await on(tab, () => document.querySelector('#agent .change').click());
  at = await until(tab, seen, (w) => w.off, 'while it is changed Yes waits');
  check(at.caret === 'TEXTAREA' && at.open, `and the caret is in the field: ${at.caret}`);
  const escape = () => document.activeElement.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }));
  await on(tab, escape);
  at = await until(tab, seen, (w) => !w.off, 'Escape leaves the field, and Yes is there again');
  await on(tab, escape);
  at = await until(tab, seen, (w) => !w.open && w.asks && !w.field, 'the next one folds the window to a question');
  check(at.says === 'Line?YesNo', `it is short: ${at.says}`);
  await on(tab, () => document.querySelector('#agent .question .no').click());
  await until(tab, seen, (w) => !w.asks && w.field, 'answered there, the line is for words again');
  // What has a size says it, and in full where it lies (S7).
  const shape = await on(tab, propose, { id: 'rectangle', args: { corners: [[20, 10], [120, 50]] } });
  await until(tab, panel, (p) => p.asks?.includes('100 × 40 mm at 20, 10'), 'a rectangle is asked with its size and place');
  check((await on(tab, seen)).says === 'Rectangle 100 × 40 mm?YesNo', `and in short with its size: ${(await on(tab, seen)).says}`);
  await on(tab, () => document.querySelector('#agent .proposal .no').click());
  check((await on(tab, ask, shape)).refused.code === 'declined', 'the rectangle is turned down');

  // One whose check fails can only be turned down; a stroke of the hand takes it away.
  await on(tab, propose, { ...line, checks: [{ item: 0, length: 5 }] });
  await until(tab, panel, (p) => p.no === 'No' && p.yes === null, 'no yes for one that failed its check');
  await on(tab, () => window.pad.send({ do: 'undo' }));
  got = await until(tab, panel, (p) => p.asks === null && p.items === 0, 'the drawing changed: nothing left to answer');
  check(/^The drawing changed first/.test(got.last), 'and it says why');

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
  await on(tab, () => document.querySelector('#agent .proposal .yes').click());
  await until(tab, panel, (p) => p.items === 1 && p.yes === null, 'a yes draws it there');
  if (process.env.SHOT) {
    const room = { id: 'polyline', args: { refs: [[0, 0], [400, 0], [400, 260], [0, 260]], closed: true } };
    await on(tab, propose, room);
    await until(tab, panel, (p) => p.yes === 'Yes', 'a room');
    await on(tab, () => document.querySelector('#agent .proposal .yes').click());
    await until(tab, panel, (p) => p.items === 2 && p.yes === null, 'drawn');
    await on(tab, () => window.pad.send({ do: 'run', id: 'zoom_fit' }));
    const [{ meta }] = await on(tab, () => JSON.parse(window.pad.pad.book()).sheets.flatMap((s) => s.items ?? []).filter((i) => !i.meta.deleted));
    await on(tab, propose, { id: 'move', args: { items: [meta.id], base: [0, 0], target: [60, 40] } });
    await until(tab, panel, (p) => p.yes === 'Yes', 'moved');
    (await import('node:fs')).writeFileSync(process.env.SHOT, Buffer.from(await tab.shot(), 'base64'));
  }
  // Its work has the time it was drawn at, though no hand moves: an agent reads from it what is newer than what.
  const late = () => Date.now() - Math.max(...JSON.parse(window.pad.pad.book()).sheets.flatMap((s) => s.items ?? []).map((i) => i.meta.at_ms));
  const was = await on(tab, late);
  await wait(1500);
  await on(tab, propose, line);
  await until(tab, panel, (p) => p.yes === 'Yes', 'one more');
  await on(tab, () => document.querySelector('#agent .proposal .yes').click());
  await until(tab, panel, (p) => p.yes === null, 'and a yes');
  const is = await on(tab, late);
  check(is < was + 700, `what a program draws has its own time: ${was} ms, then ${is} ms ago`);
} finally {
  await close();
}
