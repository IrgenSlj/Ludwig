// Choosing by what things are (PLAN G7b; design system, `ChooseBy`): the window beside Select's key narrows the choice by one
// step after the other, like a stair, and a step that is taken away widens it.

import { writeFileSync } from 'node:fs';
import { check } from './common.mjs';
import { on, ready, served, until, wait } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
/** The window as it reads: its steps, then the list that is looked at; nothing while it is shut. */
const reads = () => {
  const el = document.getElementById('sift');
  if (!el.checkVisibility()) return null;
  const all = (q) => [...el.querySelectorAll(q)].map((r) => [...r.querySelectorAll('span,b')].map((t) => t.textContent.trim()).join(' ')).join(', ');
  const tab = el.querySelector('[aria-pressed=true]')?.textContent ?? '';
  return `${all('.step')} | ${tab}: ${all('.value')}`;
};
const chosen = () => window.pad.pad.chrome().status.selected;
const press = (q, text) => [...document.querySelectorAll(`#sift ${q}`)].find((b) => b.textContent.trim().startsWith(text) || b.title === text).click();
const box = (sel) => {
  const { left, top, right, bottom, height } = document.querySelector(sel).getBoundingClientRect();
  return { left, top, right, bottom, height };
};
const shot = async (tab, name) => process.env[name] && writeFileSync(process.env[name], Buffer.from(await tab.shot(), 'base64'));

try {
  const tab = await browser.tab();
  const middle = (q) => on(tab, (q) => {
    const r = document.querySelector(q).getBoundingClientRect();
    return [r.x + r.width / 2, r.y + r.height / 2];
  }, q);
  await tab.size(1200, 800);
  await tab.open(url('ludwig'));
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Second floor' });
  await on(tab, send, { do: 'mode', mode: 'design' });
  for (const y of [0, 500, 1000]) await on(tab, call, 'line', { refs: [[0, y], [3000, y]] });
  await on(tab, call, 'circle', { center: [1500, 2000], radius: 400 });
  const ids = await on(tab, () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Second floor').items.map((i) => i.id ?? i.meta.id));
  await on(tab, call, 'restyle', { items: ids.slice(1, 3), colour: '#A84A2C' });
  await on(tab, call, 'restyle', { items: ids.slice(2, 3), dash: 'dashed' });
  await on(tab, send, { do: 'pick', tool: 'select' });
  await on(tab, send, { do: 'run', id: 'zoom_fit' });

  // Its key stands beside Select's, and its window hangs from it, the line above. The page begins with Line in hand, and Line picked
  // again would be put down: so Select comes first, and each answer is one that only a new frame gives.
  const kept = () => document.getElementById('choose-key').hidden;
  await until(tab, kept, (is) => !is, 'sift: its key comes with Select');
  await on(tab, send, { do: 'pick', tool: 'line' });
  await until(tab, kept, (is) => is, 'sift: its key is there only with Select');
  await on(tab, send, { do: 'pick', tool: 'select' });
  await until(tab, kept, (is) => !is, 'sift: its key comes back with Select');
  const at = await on(tab, box, '#choose-key');
  await tab.click(...(await middle('#choose-key')));
  await until(tab, reads, (t) => t === 'Everything 4 | Kind: Lines 3, Circles 1', 'sift: it opens with what is there');
  await wait(400);
  const [window_, foot] = [await on(tab, box, '#sift'), await on(tab, box, '#sift .f-foot')];
  check(Math.abs((at.top + at.bottom) / 2 - (foot.top + foot.bottom) / 2) < 1 && foot.top - window_.top < 2 && window_.left > at.right, `sift: it hangs from its key: ${JSON.stringify([at, window_, foot])}`);
  check((await on(tab, chosen)) === 0, 'sift: opening it chooses nothing');
  check(await on(tab, () => document.querySelector('#sift .f-last button').disabled), 'sift: nothing to clear yet');
  await shot(tab, 'SHOT');

  // What the pointer is on lights up, and is not chosen.
  await tab.mouse('mouseMoved', ...(await middle('#sift .value')));
  await wait(100);
  check((await on(tab, chosen)) === 0, 'sift: a value that is looked at chooses nothing');
  await shot(tab, 'SHOT_LOOK');

  await tab.click(...(await middle('#sift .value')));
  await until(tab, reads, (t) => t.startsWith('Everything 4, Lines 3 | Colour:'), 'sift: the lines');
  const now = () => document.activeElement.className;
  check((await on(tab, now)) === 'value', `sift: the hand is on the next value: ${await on(tab, now)}`);
  await on(tab, press, '.value', 'Red').catch(() => on(tab, press, '.value', ''));
  await until(tab, chosen, (n) => n === 2 || n === 1, 'sift: of them one colour');
  await on(tab, press, '.does', 'Clear');
  await until(tab, reads, (t) => t.startsWith('Everything 4 |'), 'sift: Clear takes all steps away');
  const comes = await on(tab, async () => {
    const value = document.querySelector('#sift .value');
    const from = value.getBoundingClientRect().top;
    value.click();
    for (let i = 0; i < 60 && document.querySelectorAll('#sift .step').length < 2; i++) await new Promise(requestAnimationFrame);
    const step = document.querySelector('#sift .step.last');
    return [from, step.getBoundingClientRect().top, step.getAnimations().length];
  });
  check(comes[2] === 1 && Math.abs(comes[0] - comes[1]) < 40, `sift: a step comes in from the value that was pressed: ${comes}`);
  await on(tab, press, '.does', 'Clear');
  await until(tab, reads, (t) => t.startsWith('Everything 4 |'), 'sift: and Clear again');

  // Three steps, and the one in the middle taken away.
  await on(tab, send, { do: 'sift', steps: { kind: 'line', colour: '#A84A2C', dash: 'dashed' } });
  await until(tab, reads, (t) => /^Everything 4, Lines 3, .+ 2, Dashed 1 \| : $/.test(t), 'sift: three steps, each lower');
  check((await on(tab, () => document.querySelector('#sift .values').textContent)) === 'This one is left.', 'sift: nothing more to keep');
  await tab.mouse('mouseMoved', ...(await middle('#sift .step:nth-of-type(2) .away')));
  await until(tab, () => document.querySelector('#sift .stair .note').textContent, (t) => t === 'Without Lines: 1', 'sift: what there would be without a step');
  await shot(tab, 'SHOT_THREE');
  await tab.click(...(await middle('#sift .step:nth-of-type(3) .away')));
  await until(tab, reads, (t) => t.startsWith('Everything 4, Lines 3, Dashed 1 |'), 'sift: a step is taken away');
  await tab.key('Backspace');
  await until(tab, reads, (t) => t.startsWith('Everything 4, Lines 3 |'), 'sift: Backspace takes the last away');

  // On a phone it is a window at the foot like the others, with a title.
  await tab.size(390, 780);
  await wait(400);
  const low = await on(tab, box, '#sift');
  check(low.left === 10 && low.right <= 390 && Math.abs(low.bottom - 770) < 1, `sift: at the foot of a phone: ${JSON.stringify(low)}`);
  check(await on(tab, () => document.querySelector('#sift .f-head').checkVisibility()), 'sift: with a title there');
  await shot(tab, 'SHOT_NARROW');

  // Its cross shuts it, and what is chosen stays.
  await on(tab, () => document.querySelector('#sift [aria-label="Close Choose by"]').click());
  await until(tab, reads, (t) => t === null, 'sift: shut');
  check((await on(tab, chosen)) === 3 && (await on(tab, () => window.pad.pad.chrome().choose === undefined)), 'sift: the choice stays, and the pad knows it is shut');
} finally {
  await close();
}
