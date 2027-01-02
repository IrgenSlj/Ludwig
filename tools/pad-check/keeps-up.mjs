// Four views in sight follow a part of a house that is dragged on one of them, and none of them makes the hand wait (2.36).

import { check } from './common.mjs';
import { concrete, drawn, on, painted, ready, served, until } from './page.mjs';

/** Ms from the hand that lets go to the frame in which all four views have the part at its new place, on a computer whose graphics card paints.
 * The fine shade on the ground comes with the next one. */
const SOON = 50;
/** And from a movement of the hand to the picture of it, in the middle of the way. */
const AT_ONCE = 16;

export let handReport;
const { url, browser, close } = await served(concrete);
const sheet = (name) => window.pad.pad.chrome().sheets.find((s) => s.name === name)?.id;
const tool = () => window.pad.pad.chrome().tool;
/** How much is picked: a solid, or a line of it. */
const picked = () => {
  const { status, solids } = window.pad.pad.chrome();
  return (status?.selected ?? 0) + (solids?.length ?? 0);
};
/** Where the lines of the screen on the roof begin on the front and on the left, in mm. */
const screen = () => {
  const { parts, sheets } = JSON.parse(window.pad.pad.book());
  const { id } = parts.find((p) => p.name === 'Roof screen').meta;
  const begins = (name) => {
    const lines = sheets.find((s) => s.head.name === name).items.filter((i) => !i.meta.deleted && i.meta.id.startsWith(`seen/${id}/`));
    return Math.round(Math.min(...lines.flatMap(({ body }) => [body.start[0], body.spans[0].to[0]])));
  };
  return [begins('Front'), begins('Left')].join();
};
/** Times each event of the hand up to the end of the frame that shows it. */
const timed = () => {
  let from = 0;
  window.took = { pointermove: [], pointerup: [] };
  const seen = ({ type }) => {
    from ||= performance.now();
    requestAnimationFrame(() => {
      const end = new MessageChannel();
      end.port1.onmessage = () => {
        if (from) window.took[type].push(performance.now() - from);
        window.behind ||= window.pad.solids.stale; // 3D has not read the book that the others show
        from = 0;
      };
      end.port2.postMessage(0);
    });
  };
  for (const type of Object.keys(window.took)) window.addEventListener(type, seen, { capture: true });
};
const middle = (of) => of.toSorted((a, b) => a - b)[of.length >> 1];

try {
  const tab = await browser.tab();
  const shot = async (name) => process.env.SHOT && (await import('node:fs')).writeFileSync(`${process.env.SHOT}-${name}.png`, Buffer.from(await tab.shot(), 'base64'));
  await tab.still();
  await tab.size(1600, 1000);
  await tab.open(`${url()}&book=concrete-house`);
  await ready(tab);
  await until(tab, () => document.getElementById('solid-facts').textContent, (f) => /all passed/.test(f), 'keeps up: the house stands');
  for (const standing of ['front', 'left']) await on(tab, (standing) => window.pad.pad.commit(window.pad.pad.call({ id: 'view', args: { standing } })), standing);
  const sheets = [];
  for (const name of ['Roof garden', 'Front', 'Left']) sheets.push(await until(tab, sheet, Boolean, `keeps up: there is a drawing ${name}`, name));
  await on(tab, (sheets) => {
    const { windows } = window.pad;
    windows.shape('four');
    sheets.forEach((sheet, i) => windows.show(windows.parts[i], { sheet }));
    windows.show(windows.parts[3], { place: 0 });
    windows.work(1);
  }, sheets);
  if ((await on(tab, tool)) !== 'select') await on(tab, () => window.pad.send({ do: 'pick', tool: 'select' }));
  await drawn(tab);
  await on(tab, timed);
  // The screen on the roof, by its upper edge on the front: six times, each taken back.
  const edge = () => {
    const { pad } = window.pad;
    const { parts, sheets } = JSON.parse(pad.book());
    const { id } = parts.find((p) => p.name === 'Roof screen').meta;
    const lines = sheets.find((s) => s.head.name === 'Front').items.filter((i) => !i.meta.deleted && i.meta.id.startsWith(`seen/${id}/`));
    const ends = lines.map(({ body }) => [body.start, body.spans[0].to]).filter(([a, b]) => a[1] === b[1]).sort(([a], [b]) => b[1] - a[1])[0];
    const [a, b, c, d, e, f] = pad.view();
    const [x, y] = [(ends[0][0] + ends[1][0]) / 2, ends[0][1]];
    const { left, top } = document.getElementById('pad').getBoundingClientRect();
    return [left + a * x + c * y + e, top + b * x + d * y + f];
  };
  const best = { pointermove: Infinity, pointerup: Infinity };
  for (let i = 0; i < 6; i++) {
    const [[x, y], was] = [await on(tab, edge), await on(tab, screen)];
    await tab.click(x, y);
    await until(tab, picked, (n) => n === 1, 'keeps up: the screen is picked');
    if (!i) await shot('picked');
    await on(tab, () => Object.values(window.took).forEach((of) => (of.length = 0)));
    const hand = { button: 'left', clickCount: 1 };
    await tab.mouse('mousePressed', x, y, { ...hand, buttons: 1 });
    for (let j = 1; j <= 12; j++) {
      await tab.mouse('mouseMoved', x + 5 * j, y, { ...hand, buttons: 1 });
      await drawn(tab);
    }
    if (!i) await shot('half');
    await tab.mouse('mouseReleased', x + 60, y, hand);
    await until(tab, screen, (at) => at !== was, 'keeps up: the screen has gone along');
    await drawn(tab);
    const took = await on(tab, () => window.took);
    for (const type of Object.keys(best)) best[type] = Math.min(best[type], middle(took[type]));
    await until(tab, tool, (t) => t === 'select', 'keeps up: and Select is in hand again');
    if (i === 5) await shot('after');
    await on(tab, () => window.pad.send({ do: 'undo' }));
    await until(tab, screen, (at) => at === was, 'keeps up: Undo brings it back');
    await tab.click(x, y + 200);
    await until(tab, picked, (n) => n === 0, 'keeps up: a click beside it lets go');
  }
  check(!(await on(tab, () => window.behind)), 'keeps up: 3D goes along in the same frame');
  const card = await painted(tab);
  handReport = { moved_ms: best.pointermove, let_go_ms: best.pointerup, card };
  const said = `${best.pointermove.toFixed(1)} ms for a movement, ${best.pointerup.toFixed(1)} ms when the hand lets go`;
  if (process.env.SHOWN) console.log(`keeps up: ${said}, ${card ? 'with' : 'without'} a graphics card`);
  check(!card || (best.pointermove < AT_ONCE && best.pointerup < SOON), `keeps up: ${said}`);
} finally {
  await close();
}
