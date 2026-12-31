// Choosing by what things are (G7b; design system, `ChooseBy`): the window at the bottom right, whose key stands under the one of
// Properties (V286), narrows the choice by one step after the other, like a stair, and a step that is taken away widens it.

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
  await tab.open(url());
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

  // Its key stands in the corner whatever is in hand, under the one of Properties (V402), and its window comes beside them.
  await on(tab, send, { do: 'pick', tool: 'line' });
  const [over, at, under] = [await on(tab, box, '#props-key'), await on(tab, box, '#choose-key'), await on(tab, box, '#ai-key')];
  check(over.bottom < at.top && at.bottom < under.top && over.left === at.left && under.left === at.left, `sift: its key is under the one of Properties: ${JSON.stringify([over, at, under])}`);
  await on(tab, send, { do: 'pick', tool: 'select' });
  await on(tab, send, { do: 'run', id: 'properties' }); // nothing is chosen: it waits
  await tab.click(...(await middle('#choose-key')));
  await until(tab, reads, (t) => t === 'Everything 4 | Kind: Lines 3, Circles 1', 'sift: it opens with what is there');
  await wait(400);
  const window_ = await on(tab, box, '#sift');
  check(window_.right < at.left && window_.bottom <= 800 && window_.height > 100, `sift: its window stands beside the corner's keys: ${JSON.stringify([at, window_])}`);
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
  // Properties, which is on, comes along with what is chosen, as a line over it: the window at work stays open and as wide.
  await until(tab, () => document.getElementById('properties').checkVisibility(), Boolean, 'sift: Properties comes with a choice');
  await wait(400);
  const [still, props] = [await on(tab, box, '#sift'), await on(tab, box, '#properties')];
  check(still.left === window_.left && still.right === window_.right && still.height > 100, `sift: it stays as wide when Properties comes: ${JSON.stringify([window_, still])}`);
  check(props.height < 50 && props.bottom <= still.top, `sift: Properties is a line over it: ${JSON.stringify(props)}`);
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
  await until(tab, () => document.getElementById('sift').getAnimations({ subtree: true }).length, (n) => n === 0, 'sift: the steps come to rest');
  await tab.mouse('mouseMoved', ...(await middle('#sift .step:nth-of-type(2) .away')));
  await until(tab, () => document.querySelector('#sift .stair .note').textContent, (t) => t === 'Without Lines: 1', 'sift: what there would be without a step');
  await shot(tab, 'SHOT_THREE');
  await tab.click(...(await middle('#sift .step:nth-of-type(3) .away')));
  await until(tab, reads, (t) => t.startsWith('Everything 4, Lines 3, Dashed 1 |'), 'sift: a step is taken away');
  await tab.key('Backspace');
  await until(tab, reads, (t) => t.startsWith('Everything 4, Lines 3 |'), 'sift: Backspace takes the last away');

  // The window makes room for what it lists: a tap goes where a key has come to rest.
  const rests = (q) => new Promise((done) => {
    let was, same = 0;
    const look = () => {
      const { x, y } = document.querySelector(q).getBoundingClientRect();
      same = `${x} ${y}` === was && !document.getElementById('sift').getAnimations({ subtree: true }).length ? same + 1 : 0;
      was = `${x} ${y}`;
      same < 6 ? requestAnimationFrame(look) : done(true);
    };
    look();
  });
  const tap = async (q) => (await on(tab, rests, q), tab.click(...(await middle(q))));

  // A tap on a step opens its own list, where another value joins it; what is taken out reads so, and a size has two ends (2.3).
  const name = '#sift .step:nth-of-type(2) span';
  await tap(name);
  await until(tab, reads, (t) => t === 'Everything 4, Lines 3 | Kind: Lines 3, Circles 1', 'sift: a step opens its own list');
  await on(tab, press, '.value', 'Circles');
  await until(tab, reads, (t) => t === 'Everything 4, Lines or Circles 4 | Kind: Lines 3, Circles 1', 'sift: a second value joins the first');
  await shot(tab, 'SHOT_TWO');
  await on(tab, press, '.value', 'Lines');
  await until(tab, reads, (t) => t.startsWith('Everything 4, Circles 1 |'), 'sift: and goes again');
  await on(tab, press, '.values button', 'Take out');
  await until(tab, reads, (t) => t.startsWith('Everything 4, Not Circles 3 | Kind:'), 'sift: the step takes out what it kept');
  await on(tab, press, '.does', 'Clear');
  await until(tab, reads, (t) => t.startsWith('Everything 4 | Kind:'), 'sift: cleared');
  await on(tab, press, '.values button', 'Take out');
  await on(tab, press, '.value', 'Lines');
  await until(tab, reads, (t) => t.startsWith('Everything 4, Not Lines 1 |'), 'sift: a value is taken out at once');
  await on(tab, press, '.does', 'Clear');
  await until(tab, reads, (t) => t.startsWith('Everything 4 | Kind:'), 'sift: cleared again');
  await on(tab, press, '.values button', 'Length');
  await until(tab, reads, (t) => t === 'Everything 4 | Length: 3000 mm 3, 2513.3 mm 1', 'sift: the lengths');
  await tap('#sift [name=choose-to]');
  await tab.type('2.6 m');
  await shot(tab, 'SHOT_SIZE');
  await tab.key('Enter');
  await until(tab, reads, (t) => t.startsWith('Everything 4, Length up to 2600 mm 1 | Length:'), 'sift: up to a length');

  // One thing alone gives its steps: all that is like it.
  await on(tab, send, { do: 'cancel' });
  await on(tab, send, { do: 'sift', steps: { dash: 'dashed' } });
  await until(tab, chosen, (n) => n === 1, 'sift: the dashed one');
  await on(tab, press, '.does', 'Clear');
  await tab.click(...(await on(tab, () => {
    const m = window.pad.pad.view();
    const r = document.getElementById('pad').getBoundingClientRect();
    return [r.left + m[0] * 700 + m[4], r.top + m[1] * 700 + m[5]];
  })));
  await until(tab, chosen, (n) => n === 1, 'sift: a line is picked');
  await until(tab, () => document.querySelector('#sift .values .actions')?.textContent, (t) => t === 'All that is like this line', 'sift: the key for what is like it');
  await on(tab, press, '.actions button', 'All that is like this line');
  await until(tab, reads, (t) => /^Everything 4, Lines 3, No layer 3, .+ 1, .+ 1, .+ 1 \|/.test(t), 'sift: the steps that it gives');
  await on(tab, rests, '#sift .step');
  await shot(tab, 'SHOT_LIKE');
  await on(tab, press, '.does', 'Clear');
  await on(tab, send, { do: 'sift', steps: { kind: 'line' } });
  await until(tab, reads, (t) => t.startsWith('Everything 4, Lines 3 |'), 'sift: the lines once more');
  await on(tab, () => document.querySelector('[aria-label="Close Properties"]').click()); // the click on the line had opened it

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

  // In 3D with no solid picked it opens too, and the page goes on drawing (V385).
  await on(tab, send, { do: 'mode', mode: '3d' });
  await on(tab, send, { do: 'run', id: 'choose' });
  await until(tab, () => document.getElementById('sift').checkVisibility(), Boolean, 'sift: it opens in 3D with nothing picked');
  await on(tab, send, { do: 'pick', tool: 'box' });
  await until(tab, () => document.querySelector('#hint span').textContent, (t) => /corner of the box/.test(t), 'sift: the page draws on in 3D');
} finally {
  await close();
}
