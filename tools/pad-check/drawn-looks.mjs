// One list of looks for every view (4.12, V448, V452): a drawing made from the solids has them under its own lines, in the look its view
// key gives it. Here on Top, on an elevation and on a section: by hand, as it is drawn along and zoomed, in an agent's picture, and the next day.

import { writeFileSync } from 'node:fs';
import { check } from './common.mjs';
import { on, ready, served, until, wait } from './page.mjs';

const { url, browser, close } = await served();
const call = (id, args) => {
  const { pad } = window.pad;
  window.pad.chrome.on.fx(pad.commit(pad.call({ id, args }))); // as the page does it for an agent
};
/** The view in hand goes to one that every project has, by its id. */
const shows = (name) => {
  const { windows } = window.pad;
  windows.showStanding(windows.worked, { view: windows.s.views.find((v) => v.stands && v.id === name) });
  return windows.name(windows.worked);
};
const row = () => [...document.querySelectorAll('#views [aria-label=Look] button')].map((b) => b.textContent + (b.ariaPressed === 'true' ? '*' : '')).join();
const menu = (tab) => on(tab, () => {
  if (document.querySelector('#views.on')) return;
  document.body.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true }));
  document.querySelector('.view-key').click();
});
const look = async (tab, name) => {
  await menu(tab);
  await on(tab, (name) => [...document.querySelectorAll('#views [aria-label=Look] button')].find((b) => b.textContent === name).click(), name);
};
/** The colours that the drawing in hand has at points of its own plane, and whether its dark lines are there at others. */
const at = (points) => {
  const { pad, painter } = window.pad;
  painter.setView(pad.view()), painter.again(), painter.frame();
  const [a, b, c, d, e, f] = pad.view();
  const k = painter.dpr;
  return points.map(([x, y]) => [...painter.g.getImageData(Math.round(k * (a * x + c * y + e)), Math.round(k * (b * x + d * y + f)), 1, 1).data].slice(0, 3));
};
const coloured = ([r, g, b]) => Math.max(r, g, b) - Math.min(r, g, b) > 20;
/** Keeps the picture of the drawing, or says how many of its px are another colour than in the kept one. Each is plotted on a canvas of its own:
 * one that is read from often is painted a little otherwise by the browser. */
const other = async (keeps) => {
  for (let i = 0; i < 2; i++) await new Promise(requestAnimationFrame); // the page paints in the frame after a change
  const { pad, painter } = window.pad;
  painter.setView(pad.view());
  const canvas = document.createElement('canvas');
  painter.plot(canvas);
  const { data } = canvas.getContext('2d').getImageData(0, 0, canvas.width, canvas.height);
  if (keeps) return void (window.kept = data);
  return data.reduce((n, v, i) => n + (v !== window.kept[i]), 0);
};
const painted = () => [...window.pad.windows.beneath.places.values()].map((p) => Boolean(p.seen && !p.wants));
const shot = async (tab, name) => process.env.SHOT && writeFileSync(`${process.env.SHOT}-${name}.png`, Buffer.from(await tab.shot(), 'base64'));
/** So many mm inside and outside an edge: at the least scale here more than a line is wide. */
const NEAR = 60;

try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.still();
  await tab.open(url());
  await ready(tab);
  // A box of 4 by 3 m, 2.5 m high, and a smaller one that stands before it.
  await on(tab, call, 'box', { corners: [[0, 0], [4000, 3000]], height: 2500 });
  await on(tab, call, 'box', { corners: [[5000, -2000], [6000, -1000]], height: 1200 });

  const coat = () => JSON.parse(window.pad.pad.book()).parts.filter((p) => !p.meta.deleted).map((p) => p.meta.id);
  for (const part of await on(tab, coat)) await on(tab, call, 'describe', { part, role: 'wall' });
  await tab.key('Escape');

  // Each view: the box's middle, its edges from where it is seen, and a place where nothing is.
  for (const [name, [w, h]] of [['top', [4000, 3000]], ['front', [4000, 2500]], ['right', [3000, 2500]], ['section_front', [4000, 2500]]]) {
    const shown = await on(tab, shows, name);
    const seen = () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.meta.id === window.pad.pad.chrome().sheet).items.filter((i) => /^(seen|cut)\//.test(i.meta.id) && !i.meta.deleted).length;
    await until(tab, seen, (n) => n >= { top: 8, front: 8, right: 4, section_front: 1 }[name], `drawn-looks: ${shown} has its lines`);
    await on(tab, () => window.pad.windows.zoomEach('zoom_all'));
    await menu(tab);
    const first = await on(tab, row);
    check(first === (name === 'top' ? 'Paper,White,See-through,Lines*,By element' : 'Paper,White,See-through,Lines,By element*'), `drawn-looks: ${shown} has the one list: ${first}`);
    if (name !== 'top') await look(tab, 'Lines');
    await until(tab, at, ([[edge]]) => edge < 160, `drawn-looks: the lines of ${shown} are on the screen`, [[0, h / 2]]);
    await on(tab, other, true);
    await look(tab, 'By element');
    await until(tab, painted, (all) => all.length && all.every(Boolean), `drawn-looks: the solids lie under ${shown}`);
    await until(tab, () => document.querySelectorAll('#views [aria-label=Colours] button').length, (n) => n > 1, `drawn-looks: what ${shown} can be coloured by`);
    const inside = [[w / 2, h / 2], [NEAR, h / 2], [w - NEAR, h / 2], [w / 2, h - NEAR]];
    const beyond = [[-NEAR, h / 2], [w / 2, h + NEAR]];
    const [there, none] = [await on(tab, at, inside), await on(tab, at, beyond)];
    await shot(tab, shown.replaceAll(' ', '-'));
    // What a section cuts is white, as its drawing has it.
    check(there.every(name === 'section_front' ? (c) => !coloured(c) : coloured), `drawn-looks: ${shown}, the box where its lines are: ${JSON.stringify(there)}`);
    check(!none.some(coloured), `drawn-looks: ${shown}, and nothing round it: ${JSON.stringify(none)}`);
    // Every look is another picture of it, and Lines is the drawing as it was.
    const off = [];
    for (const one of ['Paper', 'White', 'See-through', 'Lines']) {
      await look(tab, one);
      await until(tab, painted, (all) => all.every(Boolean), `drawn-looks: ${shown} in ${one}`);
      off.push(await on(tab, other));
    }
    check(off.slice(0, 3).every((n) => n > 1000) && off[3] === 0, `drawn-looks: ${shown}, px that each look changes: ${off}`);
    await look(tab, 'By element');
  }

  // As it is drawn along, and come nearer, the solids stay under the lines and no part is bare.
  await on(tab, shows, 'front');
  await wait(300);
  await on(tab, () => window.pad.windows.keys.close());
  const inside = () => {
    const { pad, painter } = window.pad;
    const [a, b, c, d, e, f] = pad.view();
    return [Math.round(a * 2000 + c * 1250 + e), Math.round(b * 2000 + d * 1250 + f), painter.canvas.clientWidth];
  };
  for (const [what, moves] of [['drawn along', [[-420, 30, 0]]], ['nearer', [[0, -240, 1]]], ['and away', [[0, 700, 1]]]]) {
    for (const [dx, dy, ctrl] of moves) await on(tab, ([dx, dy, ctrl]) => {
      const canvas = window.pad.painter.canvas;
      canvas.dispatchEvent(new WheelEvent('wheel', { deltaX: dx, deltaY: dy, ctrlKey: Boolean(ctrl), clientX: 600, clientY: 400, bubbles: true, cancelable: true }));
    }, [dx, dy, ctrl]);
    const now = await on(tab, at, [[2000, 1250], [NEAR * 2, 1250], [4000 - NEAR * 2, 1250]]);
    check(now.every((c) => coloured(c) || c.every((n) => n === 0)), `drawn-looks: ${what} at once: ${JSON.stringify([now, await on(tab, inside)])}`);
    await until(tab, painted, (all) => all.at(-1), `drawn-looks: ${what}, and sharp after a rest`);
  }

  // The model changes: the picture follows by itself.
  await on(tab, () => window.pad.windows.zoomEach('zoom_all'));
  await on(tab, call, 'box', { corners: [[-3000, 0], [-1000, 1000]], height: 2000 });
  await on(tab, call, 'describe', { part: (await on(tab, coat)).at(-1), role: 'wall' });
  await until(tab, at, ([c]) => coloured(c), 'drawn-looks: a new box comes under its lines', [[-2000, 500]]);

  // So does its shade on the ground, which is kept as long as the model is the same.
  await on(tab, shows, 'top');
  await on(tab, () => window.pad.windows.zoomEach('zoom_all'));
  await until(tab, painted, (all) => all.at(-1), 'drawn-looks: Top again');
  const [[light]] = await on(tab, at, [[-2000, 1200]]);
  await on(tab, call, 'box', { corners: [[-3000, 1400], [-1000, 2400]], height: 3000 });
  await until(tab, at, ([[now]]) => now < light - 8, `drawn-looks: the ground between two boxes is darker than beside one, ${light}`, [[-2000, 1200]]);

  // An agent's picture of the drawing is as the person has it.
  const sheet = await on(tab, () => window.pad.pad.chrome().sheet);
  const hues = await on(tab, async (sheet) => {
    const { picture, refused } = await window.pad.windows.picture(sheet, [400, 300]);
    if (refused) return refused;
    const image = await createImageBitmap(await (await fetch(`data:image/jpeg;base64,${picture}`)).blob());
    const g = Object.assign(document.createElement('canvas'), { width: 400, height: 300 }).getContext('2d');
    g.drawImage(image, 0, 0);
    const { data } = g.getImageData(0, 0, 400, 300);
    let n = 0;
    for (let i = 0; i < data.length; i += 4) n += Math.max(data[i], data[i + 1], data[i + 2]) - Math.min(data[i], data[i + 1], data[i + 2]) > 20;
    return n / 120000;
  }, sheet);
  check(hues > 0.1, `drawn-looks: an agent sees the look: ${JSON.stringify(hues)}`);

  // A program sets it by a call, in the views it names, and in all where it names none.
  const styles = () => window.pad.windows.now.parts.map((p) => p.dress?.style).join();
  const asks = (asked) => JSON.parse(window.pad.answer(JSON.stringify({ ask: 'views', ...asked })));
  await on(tab, asks, { shape: 'beside', show: [sheet, 'Axonometric'], look: 'see-through' });
  await until(tab, styles, (t) => t === 'see-through,see-through', 'drawn-looks: a call gives a drawing and 3D one look');
  await until(tab, () => { const { canvas } = window.pad.solids; return canvas.width / canvas.clientWidth / devicePixelRatio; }, (n) => Math.abs(n - 1) < 0.01, 'drawn-looks: 3D has its size again after pictures');
  await on(tab, asks, { show: [sheet], look: 'element' });
  await until(tab, styles, (t) => t === 'element', 'drawn-looks: and the drawing it names another');

  // And so does the line, in the view in hand.
  for (const [text, style] of [['look white', 'white'], ['look by element', 'element']]) {
    await on(tab, (text) => window.pad.send({ do: 'typed', text }), text);
    await until(tab, () => window.pad.windows.worked.dress?.style, (now) => now === style, `drawn-looks: typed, ${text}`);
  }

  // The window keeps it.
  await wait(600);
  await tab.open(url());
  await ready(tab);
  await until(tab, () => window.pad.windows.worked?.dress?.style, (s) => s === 'element', 'drawn-looks: a reload has the look');
  await until(tab, at, ([c]) => coloured(c), 'drawn-looks: and the solids come', [[2000, 1250]]);
} finally {
  await close();
}
