// One selection and one zoom for all views of the window (V437): what is picked in one with a real click is blue in every view that has
// it, and a right click on a zoom key goes in all of them. A right click on a view takes the last command there too (V438). A line
// drawn on the ground stands on the front too, and is picked, dragged and deleted there as the line that it is (2.36, V413).

import { check } from './common.mjs';
import { drawn, on, ready, served, solid, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
const sheet = (name) => window.pad.chrome.state?.sheets.find((s) => s.name === name)?.id;
/** Whether each drawing in sight, the one in hand first and the others as they lie in the window, has the colour of picking on it. */
const blue = () => {
  const { windows } = window.pad;
  const lit = (canvas) => {
    const px = canvas.getContext('2d').getImageData(0, 0, canvas.width, canvas.height).data;
    let n = 0;
    for (let i = 0; i < px.length; i += 4) if (px[i + 3] > 200 && Math.abs(px[i] - 0x32) < 12 && Math.abs(px[i + 1] - 0x66) < 12 && Math.abs(px[i + 2] - 0xc4) < 12) n++;
    return n > 20;
  };
  const hand = document.getElementById('pad'); // out of sight while 3D is worked in
  const others = windows.panes.filter((p) => p.part).sort((a, b) => windows.parts.indexOf(a.part) - windows.parts.indexOf(b.part));
  return [...(windows.worked ? [hand] : []), ...others.map((p) => p.canvas)].map(lit).join();
};
/** How large each drawing in sight shows a mm, and what lies under a place of 3D. */
const near = () => {
  const { pad, windows, solids } = window.pad;
  const eye = solids.x && (solids.x.solid_look(solids.eye.n), solids.json(solids.x.solid_sight(200, 200, 0, 0)).through);
  return JSON.stringify([...(windows.worked ? [pad.view()[0]] : []), ...windows.panes.flatMap((p, at) => (p.part ? [pad.paneView(at)[0]] : [])), eye]);
};
const changed = (from, to) => JSON.parse(from).map((v, i) => JSON.stringify(v) !== JSON.stringify(JSON.parse(to)[i])).join();
const middle = (selector) => {
  const r = document.querySelector(selector).getBoundingClientRect();
  return [r.x + r.width / 2, r.y + r.height / 2];
};
const place = (at) => {
  const [a, b, c, d, e, f] = window.pad.pad.view();
  return [a * at[0] + c * at[1] + e, b * at[0] + d * at[1] + f];
};

try {
  const tab = await browser.tab();
  const shot = async (name) => process.env.SHOT && (await import('node:fs')).writeFileSync(`${process.env.SHOT}-${name}.png`, Buffer.from(await tab.shot(), 'base64'));
  const right = async (at) => {
    await tab.mouse('mouseMoved', ...at);
    await tab.mouse('mousePressed', ...at, { button: 'right', buttons: 2, clickCount: 1 });
    await tab.mouse('mouseReleased', ...at, { button: 'right', clickCount: 1 });
  };
  await tab.still();
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Ground' });
  await on(tab, call, 'rectangle', { corners: [[0, 0], [4000, 3000]] });
  await on(tab, () => {
    const { pad } = window.pad;
    const { items } = JSON.parse(pad.book()).sheets.find((s) => s.head.name === 'Ground');
    pad.commit(pad.call({ id: 'extrude', args: { outline: items[0].meta.id, depth: 2500, holes: [], name: 'House' } }));
  });
  await on(tab, call, 'line', { refs: [[-1000, -1500], [5000, -1500]] });
  await on(tab, () => window.pad.pad.commit(window.pad.pad.call({ id: 'view', args: { standing: 'front' } })));
  await until(tab, sheet, Boolean, 'every view: there is a front', 'Front');
  // The ground, the front, the ground once more, and 3D.
  await on(tab, () => window.pad.windows.shape('four'));
  await on(tab, ([ground, front]) => {
    const { windows } = window.pad;
    windows.show(windows.parts[0], { sheet: ground });
    windows.show(windows.parts[1], { sheet: front });
    windows.show(windows.parts[2], { sheet: ground });
    windows.show(windows.parts[3], { place: 4 });
    windows.work(0);
  }, [await on(tab, sheet, 'Ground'), await on(tab, sheet, 'Front')]);
  await on(tab, send, { do: 'pick', tool: 'select' });
  await until(tab, () => window.pad.solids.rows?.length, (n) => n === 1, 'every view: 3D has the house');
  await drawn(tab);
  check((await on(tab, blue)) === 'false,false,false', 'every view: nothing is picked, and nothing is blue');

  // At the right of the scale bar, which lies over the line since the views begin at the window's edge.
  await tab.click(...(await on(tab, place, [4000, -1500])));
  await until(tab, blue, (t) => t === 'true,true,true', 'every view: a line picked on the ground is blue in both views of it and on the front');
  await shot('line');
  await tab.key('Escape');
  await until(tab, blue, (t) => t === 'false,false,false', 'every view: let go in one, let go in all');
  await tab.click(...(await until(tab, solid, Boolean, 'every view: the house is in sight in 3D')));
  await until(tab, () => window.pad.solids.lit.length, (n) => n === 1, 'every view: a click in 3D picks the house');
  await until(tab, blue, (t) => t === 'true,true,true', 'every view: which is blue on the front and on the ground');
  await shot('house');
  await tab.key('Escape');

  // The zoom key and those of its column.
  const all = async (what, press) => {
    const was = await on(tab, near);
    await press();
    await until(tab, near, (now) => changed(was, now) === [true, true, true, true].join(), `every view: ${what}`);
    await drawn(tab);
  };
  const zoom = '#foot .key:last-child';
  await tab.click(...(await on(tab, middle, zoom)));
  await until(tab, () => Boolean(document.querySelector('[aria-label="Closer (=)"]')?.checkVisibility()), Boolean, 'every view: the zoom key opens its column');
  const on_key = (name) => async () => right(await on(tab, middle, `[aria-label="${name}"]`));
  await all('a right click on Closer comes closer in all', on_key('Closer (=)'));
  await all('once more', on_key('Closer (=)'));
  await all('Previous goes back in all', on_key('Previous (ZP)'));
  await all('and on the zoom key itself all of them show what there is', async () => right(await on(tab, middle, zoom)));
  const was = await on(tab, near);
  await tab.click(...(await on(tab, middle, '[aria-label="Closer (=)"]')));
  await drawn(tab);
  check((await on(tab, near)) !== was && changed(was, await on(tab, near)).split('true').length === 2, 'every view: the left button is for one view alone');
  await shot('zoom');

  // The line of the ground, by the hand on the front: 1000 mm to the right, off the drawing, and back by Undo.
  const line = () => {
    const ground = JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Ground');
    const { place, body, meta } = ground.items.at(-1);
    return `${ground.items.filter((i) => !i.meta.deleted).length} ${meta.deleted ? 'gone' : Math.round((place?.t?.[0] ?? 0) + body.start[0])}`;
  };
  const was_at = await on(tab, line);
  await on(tab, () => window.pad.windows.work(1));
  await drawn(tab);
  await tab.click(...(await on(tab, place, [4700, 0])));
  await until(tab, blue, (t) => t === 'true,true,true', 'every view: the line picked on the front is blue on the ground');
  await shot('front');
  await tab.drag(await on(tab, place, [4700, 0]), await on(tab, place, [5700, 0]));
  const moved = await until(tab, line, (t) => t !== was_at, 'every view: dragged on the front, it lies elsewhere on the ground');
  check(was_at.startsWith('2 ') && moved.startsWith('2 '), `every view: it is one line: ${was_at}, ${moved}`);
  await until(tab, () => window.pad.pad.chrome().tool, (t) => t === 'select', 'every view: and Select is in hand again');
  await until(tab, blue, (t) => t === 'true,true,true', 'every view: what was dragged stays picked');
  await tab.key('Delete');
  await until(tab, line, (t) => t.startsWith('1 '), 'every view: deleted on the front, it is gone from the ground');
  await on(tab, send, { do: 'undo' });
  await on(tab, send, { do: 'undo' });
  await until(tab, line, (t) => t === was_at, 'every view: two steps back it is as it was');
} finally {
  await close();
}
