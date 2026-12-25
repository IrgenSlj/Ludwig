// The windows beside the keys at the bottom right (apps/pad/panelframe.js, frames.js): a line each, which opens under the
// pointer and stays open at a press; and what stands over the drawing: the line about the parts and the free edge.

import { asides, hanging, measures, most, stack, width } from '../../apps/pad/tiles.js';
import { words } from '../../apps/pad/facts.js';
import { check } from './common.mjs';
import { on, ready, served, until, wait } from './page.mjs';

const same = (a, b, what) => check(JSON.stringify(a) === JSON.stringify(b), `frames: ${what}: ${JSON.stringify(a)}`);
const folded = [0, 1, 2].map((at) => ({ at, tall: 200, open: false, used: at }));
same(stack(folded, 1200, 800).map((w) => [w.below, w.tall]), [[13, 34], [58, 34], [103, 34]], 'three lines, each in the row of its key');
const with_ = (...open) => folded.map((w) => ({ ...w, open: open.includes(w.at) }));
same(stack(with_(1), 1200, 800).map((w) => w.below), [13, 58, 269], 'one that opens pushes up what stands above it alone');
same(stack(with_(0, 1, 2), 1200, 600).map((w) => w.tall > 100), [false, true, true], 'without room the one used longest ago folds');
same([1, 2, 3].map((n) => width(n, null, 1200, 800)), [236, 483, 236], 'two have a wide row each, one or three are slim');
same([width(1, null, 390, 844), measures(390, 844).row], [317, 44], "a phone's reaches from its edge to the keys");
same([most(13, 1200, 800), most(103, 1200, 800), most(13, 1200, 400), most(10, 390, 844)], [400, 400, 200, 770], 'half the window at most, on a phone up to the top');
same([hanging(83, 0, 800), hanging(83, 300, 800), hanging(700, 0, 800)], [705, 405, 120], 'one that hangs stays off the bottom, and off a window there');
const left = (...open) => asides(open.map((o) => ({ open: Boolean(o), aside: o === 2 })));
same([left(1, 0), left(0, 1), left(0, 2), left(1, 1)], [[false, true], [false, false], [false, true], [false, true]], 'at the left one stands beside the other that is open');
same(words(1, 0, false).join(' · '), '1 part · passed', 'one part alone');
same(words(88, 2, true).join(' · '), '88 parts · 2 did not pass · tap to see', 'by a finger');

const { url, browser, close } = await served();
try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.open(url('ludwig'));
  await ready(tab);
  // A line of the token file left open takes the next token with it, and what is painted by either shows nothing (2026-12-25).
  const unset = await on(tab, async () => {
    const written = (await (await fetch('tokens.css')).text()).matchAll(/[ ;{](--[\w-]+):/g);
    const root = getComputedStyle(document.documentElement);
    return [...new Set([...written].map((m) => m[1]))].filter((name) => !root.getPropertyValue(name));
  });
  same(unset, [], 'every token of the page is set');
  const press = (q) => on(tab, (q) => document.querySelector(q).click(), q);
  const seen = () => Object.fromEntries(['line', 'agent', 'properties'].map((id) => {
    const el = document.getElementById(id);
    const r = el.getBoundingClientRect();
    const is = (c) => el.classList.contains(c);
    return [id, is('on') && { is: is('kept') ? 'kept' : is('open') ? 'open' : 'line', at: [r.left, innerHeight - r.bottom, r.width, r.height].map(Math.round) }];
  }));
  const are = (...want) => until(tab, seen, (s) => JSON.stringify(Object.values(s).map((w) => w && w.is)) === JSON.stringify(want.slice(0, 3)), `frames: ${want[3]}`);
  const middle = (q) => on(tab, (q) => {
    const r = document.querySelector(q).getBoundingClientRect();
    return [r.x + r.width / 2, r.y + r.height / 2];
  }, q);

  await press('#ai-key');
  await are(false, 'open', false, 'one alone stands open');
  await tab.mouse('mouseMoved', 500, 300);
  await press('#line-key');
  await are('line', 'line', false, 'with a second both are lines');
  await wait(400);
  const lines = await on(tab, seen);
  same([lines.line.at, lines.agent.at], [[661, 13, 483, 34], [661, 58, 483, 34]], 'each in the row of its key');

  // The pointer opens a line and folds it again; a press on its sign keeps it, and Esc folds it.
  await tab.mouse('mouseMoved', ...(await middle('#agent .f-last')));
  await are('line', 'open', false, 'the pointer opens one');
  await wait(300);
  same((await on(tab, seen)).agent.at.filter((_, i) => i % 2 === 0), [661, 483], 'and its sign stays where the pointer finds it');
  await tab.mouse('mouseMoved', 500, 300);
  await are('line', 'line', false, 'and it folds once the pointer left');
  await tab.click(...(await middle('#agent .f-sign')));
  await are('line', 'kept', false, 'a press on its sign keeps it open');
  await tab.click(500, 300);
  await wait(500);
  await are('line', 'kept', false, 'also when one presses on the sheet');
  await on(tab, () => document.querySelector('#agent .f-sign').focus());
  await tab.key('Escape');
  await are('line', 'line', false, 'Esc folds it');

  // Drawn away by its title it stands where it was let go, and near its place it goes back.
  await tab.click(...(await middle('#agent .f-sign')));
  await are('line', 'kept', false, 'kept again');
  await wait(400);
  const title = await middle('#agent .f-head b');
  await tab.drag(title, [title[0] - 300, title[1] - 200]);
  const away = await until(tab, seen, (s) => s.agent.at[1] > 200, 'frames: a window is moved by its title');
  await until(tab, seen, (s) => s.line.at[2] === 236, 'frames: and the one that stays is alone beside the keys');
  await wait(400);
  const now = await middle('#agent .f-head b');
  // Its home is where it stands with its own width.
  await on(tab, () => document.querySelector('#agent .f-head').dispatchEvent(new MouseEvent('dblclick', { bubbles: true })));
  await until(tab, seen, (s) => s.agent.at[1] === 58, `frames: a double press takes it home, from ${away.agent.at} and ${now}`);

  // On a phone one is there at a time, and its key brings the other.
  await press('#line-key');
  await press('#ai-key');
  await are(false, false, false, 'both are away');
  await tab.size(390, 844);
  await press('#ai-key');
  await until(tab, seen, (s) => s.agent, 'frames: one comes on a phone'); // two in one frame come in the page's order
  await press('#line-key');
  await until(tab, seen, (s) => s.line && !s.agent && s.line.at[0] === 10 && s.line.at[2] === 317, 'frames: a phone shows the one used last, over its whole width');
  await press('#ai-key');
  await until(tab, seen, (s) => s.agent && !s.line, 'frames: the key of the other brings it');
  await press('#ai-key');
  await until(tab, seen, (s) => s.line && !s.agent, 'frames: and closes it');
  await press('#line-key');
  await tab.size(1200, 800);

  // The line about the parts, and the words about the one that is picked in its place.
  const call = (id, args) => window.pad.pad.commit(window.pad.pad.call({ id, args }));
  await on(tab, () => window.pad.send({ do: 'new_figure', name: 'Plan of a wall' }));
  await on(tab, call, 'rectangle', { corners: [[0, 0], [4000, 200]] });
  await on(tab, () => {
    const { pad, send } = window.pad;
    const sheet = JSON.parse(pad.book()).sheets.find((s) => s.head.name === 'Plan of a wall');
    pad.commit(pad.call({ id: 'extrude', args: { outline: sheet.items[0].meta.id, depth: 2700, holes: [], name: 'Wall' } }));
    send({ do: 'mode', mode: '3d' });
  });
  const facts = () => {
    const el = document.getElementById('solid-facts');
    return `${el.className}: ${el.textContent}`;
  };
  await until(tab, facts, (t) => t === 'line: 1 part · passed', 'frames: a line about the parts comes when they are checked');
  await tab.click(500, 790);
  await until(tab, facts, (t) => t.startsWith('line gone'), 'frames: and goes at a press on the drawing');
  const id = await on(tab, () => window.pad.solids.rows[0].id);
  await on(tab, (part) => window.pad.send({ do: 'part', part, place: 0 }), id);
  await until(tab, facts, (t) => t.startsWith('card: Wall'), 'frames: the words about a part that is picked come in its place');
  await press('#props-key');
  await are(false, false, 'open', 'the properties stand open alone');

  // One that did not pass is told until it does; a press on the line shows it.
  await on(tab, call, 'rectangle', { corners: [[0, 900], [400, 1300]] });
  await on(tab, () => {
    const { pad, send } = window.pad;
    const figure = JSON.parse(pad.book()).sheets.find((s) => s.head.name === 'Plan of a wall').items.at(-1).meta.id;
    pad.commit(pad.call({ id: 'extrude', args: { outline: figure, depth: 2700, holes: [], name: 'Bench' } }));
    const [wall, bench] = JSON.parse(pad.book()).parts.map((p) => p.meta.id);
    pad.commit(pad.call({ id: 'subtract', args: { part: wall, with: [bench] } })); // which does not touch it
    send({ do: 'undo' });
    send({ do: 'redo' });
    send({ do: 'part', part: null, place: null });
  });
  await until(tab, facts, (t) => t === 'line bad-parts: ! 1 part · 1 did not pass · press to see them', 'frames: a fault is told');
  await tab.click(500, 790);
  await wait(300);
  await until(tab, facts, (t) => t.startsWith('line bad-parts'), 'frames: and stays at a press on the drawing');
  await press('#solid-facts button');
  await until(tab, () => window.pad.solids.lit.map((s) => s.part), (l) => l.join() === id, 'frames: a press on it picks the part');
} finally {
  await close();
}
