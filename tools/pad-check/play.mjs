// A house built before one's eyes (FH6): its address starts an empty drawing and plays the chapters in it, a command at a
// time; a person stops it anywhere and draws on, and what was made is kept. Played to its end it is the house that opens.

import { check } from './common.mjs';
import { concrete, on, ready, served, until, wait } from './page.mjs';

const { url, browser, close } = await served(concrete);
const bar = () => {
  const el = document.getElementById('play');
  return el && { title: el.querySelector('strong').textContent, count: el.querySelector('.count').textContent, said: el.querySelector('.said').textContent, keys: [...el.querySelectorAll('button')].filter((b) => !b.hidden).map((b) => b.textContent) };
};
const press = (text) => [...document.querySelectorAll('#play button')].find((b) => b.textContent === text).click();
const parts = () => JSON.parse(window.pad.pad.book()).parts?.map((p) => p.def?.name ?? p.name) ?? [];
/** All that is there and not removed: figures, what is drawn on them, and parts. */
const things = () => {
  const { sheets, parts = [] } = JSON.parse(window.pad.pad.book());
  const live = (all) => all.filter((x) => !(x.meta ?? x.head.meta).deleted);
  return [...live(sheets), ...sheets.flatMap((s) => live(s.items)), ...live(parts)].length;
};
const step = () => Number(document.querySelector('#play .count').textContent.split(' ')[0]);
const halves = () => window.pad.windows.parts.map((p) => `${p.kept ?? 'drawing'} ${p.box.join()}`).join(' | ');
const HALVES = 'Home 80,0,1120,400 | drawing 80,400,1120,400';
const shot = async (tab, name) => process.env.SHOT && (await import('node:fs')).writeFileSync(`${process.env.SHOT}-${name}.png`, Buffer.from(await tab.shot(), 'base64'));

try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  const address = `${url()}&book=concrete-house&build`;
  await tab.open(address);
  await ready(tab);
  await until(tab, bar, (b) => b && /The columns/.test(b.title), 'play: it starts by itself');
  check((await on(tab, halves)) === HALVES, `play: the house from its view above the drawing: ${await on(tab, halves)}`);
  await until(tab, parts, (p) => p.length > 1, 'play: the first solids stand');
  await shot(tab, 'columns');

  // Stopped, it stays as it is; one step more is one more; undo takes it back.
  await on(tab, press, 'Pause');
  const at = await on(tab, step);
  await wait(900);
  check((await on(tab, step)) === at, 'play: Pause holds it');
  const before = await on(tab, things);
  await on(tab, press, 'Next step');
  const played = (await on(tab, step)) - at;
  check(played > 0 && (await on(tab, things)) > before, 'play: Next step plays one that shows');
  const said = (await on(tab, bar)).said;
  check(/^\w+ on .+: /.test(said), `play: it says what the command did: ${said}`);

  await on(tab, (n) => {
    for (let i = 0; i < n; i++) window.pad.send({ do: 'undo' });
  }, played);
  check((await on(tab, things)) === before, 'play: undo takes back what it played, a step at a time');

  // Drawn on and left, it is there again and does not start by itself.
  await on(tab, press, 'Draw on');
  check((await on(tab, bar)) === null, 'play: Draw on puts the bar away');
  await on(tab, () => window.pad.send({ do: 'new_figure', name: 'Mine' }));
  const names = () => JSON.parse(window.pad.pad.book()).sheets.map((s) => s.head.name);
  const had = (await on(tab, parts)).length;
  await wait(700);
  await tab.open(address);
  await ready(tab);
  await until(tab, bar, (b) => b?.keys[0] === 'Build it again', 'play: what was left is there, at rest');
  check((await on(tab, names)).includes('Mine') && (await on(tab, parts)).length === had, 'play: with what was drawn on it');

  // From the start again, to the end without waiting for the beat.
  await on(tab, press, 'Build it again');
  await wait(500);
  check((await on(tab, names)).includes('Mine'), 'play: one press takes no drawing away');
  await on(tab, press, 'Replace this drawing');
  await until(tab, parts, (p) => p.length > 0, 'play: it starts afresh');
  check(!(await on(tab, names)).includes('Mine'), 'play: on an empty drawing');
  await on(tab, press, 'Pause');
  // A few seconds at a time: a slow machine may play for longer than one question to the browser may last.
  const some = async () => {
    const from = performance.now();
    const next = [...document.querySelectorAll('#play button')].find((b) => b.textContent === 'Next step');
    const more = () => !next.hidden && !/no longer/.test(document.querySelector('#play .said').textContent);
    while (more() && performance.now() - from < 5000) {
      next.click();
      await new Promise((r) => requestAnimationFrame(r));
    }
    return { more: more(), ms: performance.now() - from };
  };
  let took = 0;
  for (let part = { more: true }, at = -1; part.more; took += part.ms) {
    const now = await on(tab, step);
    if (now === at) throw new Error(`play: it stands still at step ${at}`);
    at = now;
    part = await on(tab, some);
  }
  const end = await on(tab, bar);
  check(end.title === 'Concrete house is built', `play: to the end: ${JSON.stringify(end)}`);
  console.log(`the house is played in ${Math.round(took)} ms without its pauses`);
  const want = await on(tab, async () => {
    const file = new Uint8Array(await (await fetch(new URL('./concrete-house.mies', document.baseURI))).arrayBuffer());
    return JSON.parse((await window.pad.chrome.file.mies.read(file)).book).parts.map((p) => p.def?.name ?? p.name);
  });
  const made = await on(tab, parts);
  check(JSON.stringify(made) === JSON.stringify(want), `play: it is the house: ${made.length} of ${want.length} parts`);
  check((await on(tab, halves)) === HALVES, `play: the house above its sheet at the end: ${await on(tab, halves)}`);
  const framed = await on(tab, () => {
    const { pad, windows } = window.pad;
    const [left, low, right, high] = JSON.parse(pad.book()).sheets.find((s) => s.head.meta.id === pad.chrome().sheet).head.rect;
    const [a, b, c, d, e, f] = pad.view();
    const [x, y, w, h] = windows.worked.box;
    const at = [[left, low], [right, high]].map((p) => [a * p[0] + c * p[1] + e, b * p[0] + d * p[1] + f]);
    return { all: at.every(([px, py]) => px >= x && px <= x + w && py >= y && py <= y + h), at, box: [x, y, w, h] };
  });
  check(framed.all, `play: all of the sheet is in sight at the end: ${JSON.stringify(framed)}`);
  await wait(300);
  await shot(tab, 'end');

  // On a phone the house has the window to itself, and the bar stays inside it.
  const phone = await browser.tab();
  await phone.size(390, 780);
  await phone.open(`${url()}&book=concrete-house&build`);
  await ready(phone);
  await until(phone, bar, (b) => b?.keys[0] === 'Build it again', 'play: the house of the other visit, at rest');
  await on(phone, press, 'Build it again');
  await on(phone, press, 'Replace this drawing');
  await until(phone, bar, (b) => /The columns/.test(b.title), 'play: it plays on a phone');
  await until(phone, parts, (p) => p.length > 1, 'play: and its solids stand there');
  check((await on(phone, halves)) === 'Home 0,0,390,780', `play: the house alone on a phone: ${await on(phone, halves)}`);
  const inside = await on(phone, () => {
    const r = document.getElementById('play').getBoundingClientRect();
    return r.left >= 0 && r.right <= innerWidth && r.bottom <= innerHeight;
  });
  check(inside, 'play: the bar is inside the window');
  await wait(600);
  await shot(phone, 'phone');
} finally {
  await close();
}
