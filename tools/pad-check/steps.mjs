// A program that draws leaves the window as the person has it: twenty steps, a drawing and a kept view among them, and no view in sight
// changes. Each step is one line in the AI window, and a press opens what it made.

import { check } from './common.mjs';
import { drawn, on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
/** One step of a program, on the sheet it works on, as `ludwig draft open` passes it on. */
const step = (id, args, sheet) => {
  const ask = (q) => JSON.parse(window.pad.answer(JSON.stringify(q)));
  const { session, revision, sheet: open } = ask({ ask: 'read', on: sheet ?? null });
  const at = { session, revision, sheet: sheet ?? open };
  const made = ask({ ask: 'propose', at, request: { checks: [], id, args } });
  if (made.refused) return made;
  return { ...ask({ ask: 'commit', at, proposal: made.record.proposal }), record: made.record };
};
const sheets = () => window.pad.pad.chrome().sheets.map((s) => [s.name, s.id]);
const sight = () => {
  const { pad, windows } = window.pad;
  const { current, in_space, sheet, modes } = pad.chrome();
  return JSON.stringify({ shape: windows.now.shape, parts: windows.parts.map((p) => windows.name(p)), view: [...pad.view()], current, in_space, sheet, mode: modes.find((m) => m.on)?.id });
};
const lines = () => [...document.querySelectorAll('#agent .log .step')].filter((e) => e.checkVisibility()).map((e) => ({ text: e.innerText.trim(), high: e.getBoundingClientRect().height, wide: e.scrollWidth > e.clientWidth }));
try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  await on(tab, () => {
    window.pad.send({ do: 'new_figure', name: 'Ground floor' });
    window.pad.send({ do: 'ai', open: true, tab: 'mcp', ask: 'never' });
  });
  const plan = Object.fromEntries(await on(tab, sheets))['Ground floor'];
  for (const set of ['alone', 'beside 3D']) {
    if (set === 'beside 3D') await on(tab, () => window.pad.windows.asked({ show: [window.pad.pad.chrome().sheet, 'Perspective'] }));
    // What the person did themselves reaches the windows with the next frame.
    await drawn(tab);
    const before = await on(tab, sight);
    const n = (await on(tab, lines)).length;
    const does = async (id, args, sheet) => {
      const got = await on(tab, step, id, args, sheet);
      check(got.revision > 0, `${set}: ${id}: ${JSON.stringify(got).slice(0, 300)}`);
      return got.record;
    };
    for (let i = 0; i < 6; i++) {
      const { made } = await does('rectangle', { corners: [[i * 2000, 0], [i * 2000 + 300, 300]] }, plan);
      await does('extrude', { outline: made[0].id, depth: 2500, name: `Post ${set} ${i}` }, plan);
    }
    await does('new_figure', { name: `Upper floor ${set}` }, plan);
    const upper = Object.fromEntries(await on(tab, sheets))[`Upper floor ${set}`];
    for (let i = 0; i < 6; i++) await does('line', { refs: [[0, i * 500], [4000, i * 500]] }, upper);
    await does('view', { kept: `From the garden ${set}`, stand: { middle: [3000, 0, 1200], turn: 240, tilt: 10, height: 9000, perspective: true } }, plan);
    await drawn(tab);
    check((await on(tab, sight)) === before, `${set}: no view in sight changes: ${before} is ${await on(tab, sight)}`);
    const got = await until(tab, lines, (l) => l.length > n || l.length >= 6, `${set}: the steps are in the talk`);
    check(got.every((l) => l.high < 30 && !l.text.includes('\n')), `${set}: each is one line: ${JSON.stringify(got)}`);
  }
  await on(tab, () => document.querySelector('#agent .log .step:nth-last-child(2) summary').click());
  const open = (await on(tab, lines)).at(-2);
  check(/\n.*Makes 1 item/s.test(open.text), `a press opens it: ${JSON.stringify(open)}`);
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(`${process.env.SHOT}-steps.png`, Buffer.from(await tab.shot(), 'base64'));
  // A colour that the view in sight does not show, as its look is white, is told by the view's name.
  const white = { kept: 'In white', stand: { middle: [3000, 0, 1200], turn: 240, tilt: 10, height: 9000, perspective: true }, dress: { style: 'white' } };
  await on(tab, step, 'view', white, plan);
  await on(tab, (sheet) => window.pad.windows.asked({ show: [sheet, 'In white'] }), plan);
  await until(tab, () => window.pad.windows.worn(), (v) => v.length === 1 && v[0].name === 'In white' && v[0].dress?.style === 'white', 'the white view is in sight');
  const { made } = (await on(tab, step, 'rectangle', { corners: [[0, 3000], [300, 3300]] }, plan)).record;
  const post = (await on(tab, step, 'extrude', { outline: made[0].id, depth: 2500, name: 'Red post' }, plan)).record.parts[0].id;
  const painted = await on(tab, step, 'describe', { parts: [post], colour: '#cc2200' }, plan);
  check(painted.record?.hints?.some((h) => h.says.startsWith('In white does not show this colour')), `it is told: ${JSON.stringify(painted).slice(0, 400)}`);
  // One press goes along, and the next drawing it works on comes into sight.
  const away = () => ({ at: document.querySelector('#agent-at').hidden ? null : document.querySelector('#agent-at').textContent, sheet: window.pad.pad.chrome().sheet });
  const upper = Object.fromEntries(await on(tab, sheets))['Upper floor alone'];
  await on(tab, step, 'line', { refs: [[0, 9000], [4000, 9000]] }, upper);
  await until(tab, away, (a) => a.at === 'The agent is on Upper floor alone' && a.sheet === plan, 'the window says where the program is');
  await on(tab, () => document.querySelector('#agent-at').click());
  await until(tab, away, (a) => a.at === null && a.sheet === upper, 'and a press goes there');
} finally {
  await close();
}
