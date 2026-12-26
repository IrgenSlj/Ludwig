// "Back to before this" (N3.8e): a step of the program in the talk has a key that asks whether all goes back to before it, those
// of the person too; a yes is one step more, and one undo brings all of it again.

import { check } from './common.mjs';
import { on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const shot = async (tab, name) => process.env.SHOT && (await import('node:fs')).writeFileSync(`${process.env.SHOT}-${name}.png`, Buffer.from(await tab.shot(), 'base64'));
/** A program proposes a line at this height, and the person says yes. */
const program = (y) => {
  const ask = (q) => JSON.parse(window.pad.answer(JSON.stringify(q)));
  const { session, revision, sheet } = ask({ ask: 'read' });
  ask({ ask: 'propose', at: { session, revision, sheet }, request: { checks: [], id: 'line', args: { refs: [[0, y], [60, y]] } } });
};
const hand = (y) => {
  const { pad } = window.pad;
  window.pad.send({ do: 'row', id: 'line', sheet: pad.chrome().sheet, args: { refs: [[0, y], [40, y]] } });
};
const now = () => {
  const all = (q) => [...document.querySelectorAll(`#agent ${q}`)].filter((e) => e.checkVisibility()).map((e) => e.textContent);
  const items = JSON.parse(window.pad.pad.book()).sheets.flatMap((s) => s.items ?? []).filter((i) => !i.meta.deleted).length;
  return { items, asks: all('.asks')[0] ?? '', keys: all('.proposal button'), backs: all('.back').length, steps: all('.log .step p'), off: document.querySelector('#agent textarea').disabled };
};
const press = (q, at = 0) => [...document.querySelectorAll(`#agent ${q}`)].at(at).click();

try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.open(url('ludwig'));
  await ready(tab);
  for (const [i, y] of [0, 30].entries()) {
    await on(tab, program, y);
    await until(tab, now, (n) => n.keys.length > 1 && n.backs === 0, 'back: while one question waits there is no other');
    await on(tab, press, '.proposal .yes');
    await until(tab, now, (n) => n.backs === i + 1, 'back: each step that is drawn has its way back');
    await on(tab, hand, y + 10);
  }
  await until(tab, now, (n) => n.items === 4, 'back: the person draws in between');
  if (process.env.SHOT) await on(tab, () => window.pad.send({ do: 'home' }));
  await shot(tab, 'keys');

  await on(tab, press, '.step .back');
  let got = await until(tab, now, (n) => n.asks !== '', 'back: it asks first');
  check(/^Back to before Line on .+Takes back 4 steps, 2 of them yours\.$/.test(got.asks), `back: and says what goes: ${got.asks}`);
  check(got.keys.join() === 'Go back,Leave it' && got.off && got.items === 4, `back: with its own two keys: ${JSON.stringify(got)}`);
  await shot(tab, 'asks');
  await on(tab, press, '.proposal .no');
  got = await until(tab, now, (n) => n.asks === '' && n.backs === 2, 'back: left as it is');
  check(got.items === 4 && got.steps.length === 2, `back: that is no line in the talk: ${JSON.stringify(got)}`);

  await on(tab, press, '.step .back');
  await until(tab, now, (n) => n.asks !== '', 'back: asked again');
  await on(tab, press, '.proposal .yes');
  got = await until(tab, now, (n) => n.items === 0, 'back: a yes takes all of it back');
  got = await until(tab, now, (n) => n.steps.length === 3 && n.backs === 0, 'back: the talk goes on, with one line more');
  check(/^Done\. Back to before Line/.test(got.steps[2]), `back: which says so: ${got.steps[2]}`);
  await shot(tab, 'gone');
  await on(tab, () => window.pad.send({ do: 'undo' }));
  await until(tab, now, (n) => n.items === 4 && n.backs === 2, 'back: one undo brings all of it again');
} finally {
  await close();
}
