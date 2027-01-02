// The windows beside the keys at the bottom right (apps/pad/panelframe.js, frames.js): a line each, which opens under the
// pointer and stays open at a press; and what stands over the drawing: the line about the parts.

import { asides, columns, measures, most, stack, width } from '../../apps/pad/tiles.js';
import { words } from '../../apps/pad/facts.js';
import { check } from './common.mjs';
import { drawn, on, ready, served, until, wait } from './page.mjs';

const same = (a, b, what) => check(JSON.stringify(a) === JSON.stringify(b), `frames: ${what}: ${JSON.stringify(a)}`);
const folded = [0, 1, 2].map((at) => ({ at, tall: 200, wide: 236, open: false, used: at }));
same(stack(folded, 1200, 800).map((w) => [w.below, w.tall]), [[13, 34], [58, 34], [103, 34]], 'three lines, each in the row of its key');
const with_ = (...open) => folded.map((w) => ({ ...w, open: open.includes(w.at) }));
same(stack(with_(1), 1200, 800).map((w) => w.below), [13, 58, 269], 'one that opens pushes up what stands above it alone');
const tiles = (...by) => stack(...by).map((w) => [w.below, w.off, w.tall]);
same(tiles(with_(0, 1, 2), 1200, 600), [[13, 0, 200], [224, 0, 200], [13, 247, 200]], 'one with no room over the others is a tile beside them (V620)');
const one = (at, thirds, tall = 300) => ({ at, tall, wide: [236, 483, 730][thirds - 1], open: true, used: at });
same(tiles([one(0, 2), one(5, 1), one(6, 1)], 1440, 800), [[13, 0, 300], [324, 0, 300], [13, 494, 300]], 'of two of one third the one that has no room over the others goes to the foot beside them');
same(tiles([one(0, 2), one(1, 2), one(2, 1), one(4, 3)], 1440, 800).map((w) => w[1]), [0, 0, 494, 494], 'and each goes where it stands lowest');
same([columns(1440, 800), columns(1440, 800, 494), columns(390, 844)], [5, 3, 1], 'as many thirds as there is room for beside the windows at the left');
// On a window so small that there is one column they share its height.
same(stack(with_(0, 1, 2), 560 + 100, 600, 300).map((w) => [w.below, w.tall]), [[13, 167], [191, 167], [369, 167]], 'without room all share the height (V402)');
const uneven = with_(0, 1, 2).map((w, i) => ({ ...w, tall: [120, 400, 400][i] }));
same(stack(uneven, 660, 700, 300).map((w) => w.tall), [120, 240, 240], 'one that needs less leaves the rest to the others');
same(stack(with_(0, 1, 2), 660, 400, 300).map((w) => w.tall > 100), [false, true, true], 'where a share is too low to read, the one used longest ago folds');
same([1, 2, 3].map((n) => width(n, null, 1200, 800)), [236, 483, 730], 'one, two or three thirds, however many there are (V620)');
same([width(1, 612, 1200, 800), width(2, 90, 1200, 800), width(1, 5000, 1200, 800), width(3, null, 768, 1024)], [612, 236, 1051, 619], 'as wide as a person drew it, within the window');
same([width(1, null, 390, 844), measures(390, 844).row], [317, 44], "a phone's reaches from its edge to the keys");
same([most(13, 1200, 800), most(103, 1200, 800), most(13, 1200, 400), most(10, 390, 844)], [400, 400, 200, 770], 'half the window at most, on a phone up to the top');
const left = (...open) => asides(open.map((o) => ({ open: Boolean(o), aside: o === 2 })));
same([left(1, 0), left(0, 1), left(0, 2), left(1, 1)], [[false, true], [false, false], [false, true], [false, true]], 'at the left one stands beside the other that is open');
same(words(1, 0, false).join(' · '), '1 part · passed', 'one part alone');
same(words(88, 2, true).join(' · '), '88 parts · 2 did not pass · tap to see', 'by a finger');

const { url, browser, close } = await served();
try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.open(url());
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
  /** The frames have come to where they go: a slow machine takes longer over it than any wait that is fixed. */
  const settled = async () => {
    await drawn(tab);
    await until(tab, () => ['line', 'agent', 'properties'].every((id) => !document.getElementById(id).getAnimations({ subtree: true }).length), Boolean, 'frames: they come to rest');
    await drawn(tab);
  };
  const middle = (q) => on(tab, (q) => {
    const r = document.querySelector(q).getBoundingClientRect();
    return [r.x + r.width / 2, r.y + r.height / 2];
  }, q);

  await press('#ai-key');
  await are(false, 'open', false, 'one alone stands open');
  await tab.mouse('mouseMoved', 500, 300);
  await press('#line-key');
  await are('open', 'open', false, 'with a second both are open');
  await tab.size(1200, 330);
  await settled();
  const low = await on(tab, seen);
  check(low.line.is === 'open' && low.agent.is === 'open' && (low.agent.at[1] >= low.line.at[1] + low.line.at[3] + 10 || low.agent.at[0] + low.agent.at[2] <= low.line.at[0] - 10) && low.agent.at[1] + low.agent.at[3] <= 330 - 64, `frames: in a low window they share the height: ${JSON.stringify(low)}`);
  const inside = await on(tab, () => ['line', 'agent'].map((id) => document.querySelector(`#${id} .f-body`).getBoundingClientRect().top - document.getElementById(id).getBoundingClientRect().top));
  check(inside.every((n) => n >= -1), `frames: what is in one is not cut off at its top: ${inside}`);
  await tab.size(1200, 800);
  await tab.click(500, 300);
  await are('line', 'line', false, 'a press on the sheet folds both');
  const rows = JSON.stringify([[661, 13, 483, 34], [661, 58, 483, 34]]);
  await until(tab, seen, (s) => JSON.stringify([s.line.at, s.agent.at]) === rows, 'frames: each in the row of its key');

  // The pointer opens a line and folds it again; a press on its sign keeps it until the next one.
  await tab.mouse('mouseMoved', ...(await middle('#agent .f-last')));
  await are('line', 'open', false, 'the pointer opens one');
  await settled();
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
  await wait(500);
  await are('line', 'kept', false, 'and Esc leaves it pinned');
  await tab.click(...(await middle('#agent .f-sign')));
  await are('line', 'line', false, 'its sign again lets it go');
  await wait(300);
  await are('line', 'line', false, 'and a quick hand on it does not open it again');

  // Drawn away by its title it stands where it was let go, and near its place it goes back.
  await tab.click(...(await middle('#agent .f-sign')));
  await are('line', 'kept', false, 'kept again');
  await settled();
  const title = await middle('#agent .f-head b');
  await tab.drag(title, [title[0] - 300, title[1] - 200]);
  const away = await until(tab, seen, (s) => s.agent.at[1] > 200, 'frames: a window is moved by its title');
  await until(tab, seen, (s) => s.line.at[2] === 483, 'frames: and the one that stays is as wide as before');
  await settled();
  const now = await middle('#agent .f-head b');
  const twice = async (at) => (await tab.click(...at), await tab.click(...at));
  await twice(now);
  await until(tab, seen, (s) => s.agent.at[1] === 58, `frames: a double tap takes it home, from ${away.agent.at} and ${now}`);
  await are('line', 'kept', false, 'and it is as open as before');

  // Any edge or corner sizes it, and the others stay; one that lies beside its key or on its line takes it from there (V277).
  const box = () => {
    const r = document.getElementById('agent').getBoundingClientRect();
    return [r.left, r.top, r.right, r.bottom].map(Math.round);
  };
  const pull = async (corner, by, what) => {
    await settled();
    const [l, t, r, b] = await on(tab, box);
    const at = [corner.includes('left') ? l + 2 : corner.includes('right') ? r - 2 : (l + r) / 2, corner.includes('top') ? t + 2 : corner.includes('bottom') ? b - 2 : (t + b) / 2 + 20];
    await tab.drag(at, [at[0] + by[0], at[1] + by[1]]);
    const want = [l + (corner.includes('left') ? by[0] : 0), t + (corner.includes('top') ? by[1] : 0), r + (corner.includes('right') ? by[0] : 0), b + (corner.includes('bottom') ? by[1] : 0)];
    await until(tab, box, (is) => is.every((n, i) => Math.abs(n - want[i]) <= 1), `frames: ${what}: ${want}`);
  };
  await settled(); // it settles
  const home = await on(tab, box);
  await pull('top', [0, -60], 'its upper edge');
  await pull('left', [-90, 0], 'its left edge, by any width');
  await pull('top right', [-50, -30], 'a corner beside its key');
  await pull('bottom', [0, -40], 'its foot');
  await pull('bottom left', [30, -20], 'the corner across');
  await pull('right', [40, 0], 'and its right edge');
  await pull('right', [-20, 0], 'in again');
  await settled();
  const kept = await on(tab, box);
  same(JSON.parse(await on(tab, () => localStorage.getItem('ludwig.frames/1'))).agent.wide, kept[2] - kept[0], 'the browser keeps its width');
  await twice([(kept[0] + kept[2]) / 2 + 40, kept[1] + 16]);
  await until(tab, box, (is) => is.join() === home.join(), `frames: a double tap gives it its own place and size: ${home}`);

  // Two taps on an edge give back its own width, and nothing else of it (V620).
  await pull('left', [-90, 0], 'wider once more');
  await settled();
  const wider = await on(tab, box);
  await twice([wider[0] + 2, (wider[1] + wider[3]) / 2]);
  await until(tab, box, (is) => is.join() === home.join(), `frames: two taps on its edge give it its own width: ${home}`);

  // The pin keeps it open and lets it go; the mark is red, and what is not chosen has a thin black line.
  const pin = () => document.querySelector('#agent .pin').getAttribute('aria-pressed');
  same(await on(tab, pin), 'true', 'its pin is in');
  await tab.click(...(await middle('#agent .pin')));
  await until(tab, pin, (p) => p === 'false', 'frames: pressed, the pin is out');
  await tab.mouse('mouseMoved', 500, 300);
  await are('line', 'line', false, 'and it folds when the pointer leaves');
  await tab.mouse('mouseMoved', ...(await middle('#agent .f-last')));
  await are('line', 'open', false, 'the pointer opens it');
  await settled();
  await tab.click(...(await middle('#agent .pin')));
  await are('line', 'kept', false, 'and the pin keeps it');
  await tab.mouse('mouseMoved', 500, 300);
  const looks = await on(tab, () => {
    const line = (el) => getComputedStyle(el).boxShadow;
    return [document.querySelector('#agent .ask .switch'), ...document.querySelectorAll('#agent .ask button')].map(line);
  });
  check(looks.length === 4 && /^rgb\(\d+, \d+, \d+\) 0px 0px 0px 1px inset$/.test(looks[0]) && looks.slice(1).every((l) => l === 'none'), `frames: one thin line goes round the whole switch: ${looks}`);
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(process.env.SHOT, Buffer.from(await tab.shot(), 'base64'));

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
    send({ do: 'in_view', space: true });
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
  const covered = () => {
    const [words, list] = ['solid-facts', 'layers'].map((id) => document.getElementById(id).getBoundingClientRect());
    return `${list.width > 0}: ${words.left < list.right && words.right > list.left && words.top < list.bottom && words.bottom > list.top}`;
  };
  if (!(await on(tab, () => document.getElementById('layers').classList.contains('on')))) await press('#layers-key');
  await until(tab, covered, (c) => c === 'true: false', 'frames: beside the list, not under it');
  await press('#layers-key');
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
