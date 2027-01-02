// Soft light comes from above (4.13): on Paper and in White what lies flat is lightest, then the sides, and what looks down is darkest; a corner
// that sees less of the sky is darker than the open. In White all is grey, its glass too. On Paper the outline is wider than an edge within it.

import { check } from './common.mjs';
import { hands, on, ready, served, until } from './page.mjs';
import { shaded } from './shade.mjs';

const { url, browser, close } = await served();
const call = (id, args) => {
  const { pad } = window.pad;
  window.pad.chrome.on.fx(pad.commit(pad.call({ id, args }))); // as the page does it for an agent
};
const last = () => JSON.parse(window.pad.pad.book()).parts.at(-1).meta.id;
/** The colours at points of the model, and how much ink a line has that is crossed there, px, in a picture of the look from where the eye stands. */
const seen = async (style, points, edges, more) => {
  const { picture } = await import('./picture3d.js');
  const { solids } = window.pad;
  solids.wears(solids.eye, { style, ...more });
  const [w, h] = solids.eye.box.slice(2);
  const g = picture(solids, { view: solids.eye }, w, h).getContext('2d');
  const m = solids.brush.seen(solids.eye);
  const at = (p) => {
    const [x, y, , k] = [0, 1, 2, 3].map((row) => m[row] * p[0] + m[4 + row] * p[1] + m[8 + row] * p[2] + m[12 + row]);
    return [Math.round(((x / k + 1) / 2) * w), Math.round(((1 - y / k) / 2) * h)];
  };
  const px = (x, y) => [...g.getImageData(x, y, 1, 1).data].slice(0, 3);
  const ink = (p) => {
    const [x, y] = at(p);
    const column = Array.from({ length: 13 }, (_, i) => px(x, y - 6 + i)[1]);
    const [above, below] = [column[0], column[12]];
    return column.reduce((sum, v, i) => sum + Math.max(0, (i < 6 ? above : below) - v) / 200, 0);
  };
  return { ...Object.fromEntries(Object.entries(points).map(([name, p]) => [name, px(...at(p))])), lines: edges.map(ink) };
};
const light = (rgb) => rgb.reduce((a, b) => a + b) / 3;
const grey = (rgb) => Math.max(...rgb) - Math.min(...rgb);

try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.still();
  await tab.open(url());
  await ready(tab);
  for (const [corners, height, material] of [[[[0, 0], [6000, 4000]], 800, 'LW-CONCRETE'], [[[6000, 0], [7000, 4000]], 4000, 'LW-CONCRETE'], [[[0, -3000], [6000, -2950]], 1500, 'LW-GLASS']]) {
    await on(tab, call, 'box', { corners, height });
    await on(tab, call, 'describe', { part: await on(tab, last), material });
    await tab.key('Escape');
  }
  await hands(tab, '3d');
  await until(tab, () => !window.pad.solids.stale && window.pad.solids.rows.filter((r) => r.places?.length).length, (n) => n === 3, 'from-above: all stand in 3D');
  await shaded(tab);
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(process.env.SHOT, Buffer.from(await tab.shot(), 'base64'));
  const points = { top: [1500, 2000, 800], corner: [5900, 2000, 800], front: [3000, 0, 400], left: [0, 2000, 400], glass: [3000, -3000, 700] };
  const edges = [[2000, 0, 800], [2000, 4000, 800]]; // within, between two faces that are seen, and where the model ends
  for (const style of ['paper', 'white']) {
    const { lines: [within, outline], ...of } = await on(tab, seen, style, points, edges);
    const [top, corner, front, left] = [of.top, of.corner, of.front, of.left].map(light);
    check(top > front + 8 && front > left + 2, `from-above: in ${style} the top is lightest, and two sides are told apart: ${[top, front, left]}`);
    check(corner < top - 12, `from-above: in ${style} a corner is darker than the open: ${[corner, top]}`);
    if (style === 'paper') check(outline > 1.4 * within, `from-above: the outline is wider than an edge within: ${[outline, within]}`);
    else {
      check(top > 250, `from-above: plaster is white: ${of.top}`);
      check(Object.values(of).every((rgb) => grey(rgb) <= 3), `from-above: and all of it grey, its glass too: ${JSON.stringify(of)}`);
      check(Math.abs(outline - within) < 0.35, `from-above: with thin edges alone: ${[outline, within]}`);
    }
  }
  // The widths that a view has of its own (4.13): an outline alone, the edges within alone, and no lines at all.
  for (const [lines, says] of [[[4, 0], ([within, outline]) => within < 0.3 && outline > 2], [[0, 4], ([within, outline]) => within > 2 && outline > 2], [[0, 0], ([within, outline]) => within < 0.3 && outline < 0.3]]) {
    const { lines: ink } = await on(tab, seen, 'white', points, edges, { lines });
    check(says(ink), `from-above: the lines are ${lines} px wide, round and within: ${ink}`);
  }
  // By hand, in the view's menu: a slider each, kept with the view, and another look begins with its own.
  const dress = () => JSON.stringify(window.pad.solids.eye.dress);
  await on(tab, () => {
    const { solids } = window.pad;
    solids.dress(solids.eye, { style: 'white' });
    document.querySelector('.view-key').click();
    document.querySelector('#views [title^="How wide the lines"]').click();
    const slider = document.querySelector('#views [aria-label="How wide the outline is"]');
    slider.value = '3';
    slider.dispatchEvent(new Event('change', { bubbles: true }));
  });
  check((await on(tab, dress)) === '{"style":"white","lines":[3,0.5]}', `from-above: the slider says how wide the outline is: ${await on(tab, dress)}`);
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(`${process.env.SHOT}-menu.png`, Buffer.from(await tab.shot(), 'base64'));
  await on(tab, () => [...document.querySelectorAll('#views .pictured')].find((b) => b.textContent === 'Paper').click());
  check(!(await on(tab, dress)).includes('lines'), `from-above: another look has its own widths: ${await on(tab, dress)}`);
  await on(tab, () => document.querySelector('.view-key').click());
  const none = await on(tab, seen, 'paper', { top: points.top, corner: points.corner }, [], { shadows: [0, 0] });
  check(light(none.corner) === light(none.top), `from-above: with shadows at 0 a corner has none: ${JSON.stringify(none)}`);
  // What looks down is darkest: the first block from below.
  await on(tab, () => window.pad.solids.keys.orbit(0, -60));
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(`${process.env.SHOT}-below.png`, Buffer.from(await tab.shot(), 'base64'));
  const below = await on(tab, seen, 'paper', { under: [3000, 2000, 0], front: [3000, 0, 400] }, []);
  check(light(below.under) < light(below.front) - 25, `from-above: what looks down is darkest: ${JSON.stringify(below)}`);
} finally {
  await close();
}
