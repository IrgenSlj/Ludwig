// A door taken out of a wall in the page (PLAN K2c): two picks in 2D, one solid in 3D that follows both drawings, and one
// undo gives each its own again.

import { check } from './common.mjs';
import { on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
/** What a pick of each part would say, all of them together: with none picked the view itself says one line. */
const facts = () => {
  const all = document.createElement('div');
  all.innerHTML = window.pad.solids.rows.map((r) => window.pad.solids.row(r)).join(' ');
  return all.textContent;
};
const hint = () => document.querySelector('#hint span').textContent;
const place = (x, y) => {
  const m = window.pad.pad.view();
  const r = document.getElementById('pad').getBoundingClientRect();
  return [r.left + m[0] * x + m[2] * y + m[4], r.top + m[1] * x + m[3] * y + m[5]];
};

try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.open(url('ludwig'));
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Ground floor' });
  await on(tab, call, 'rectangle', { corners: [[0, 0], [4000, 200]] });
  await on(tab, call, 'rectangle', { corners: [[1000, -50], [1900, 250]] });
  const [plan, wall, door] = await on(tab, () => {
    const figure = JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Ground floor');
    return [figure.head.meta.id, ...figure.items.map((i) => i.meta.id)];
  });
  await on(tab, call, 'extrude', { outline: wall, depth: 2700, holes: [], name: 'Wall' });
  await on(tab, call, 'extrude', { outline: door, depth: 2100, name: 'Door' });
  await on(tab, send, { do: 'home' });

  await on(tab, send, { do: 'pick', tool: 'subtract' });
  await until(tab, hint, (t) => t.includes('the part to change'), 'combine: the hint asks for the wall');
  await tab.click(...(await on(tab, place, 3000, 200)));
  await until(tab, hint, (t) => t.includes('take out of it'), 'combine: then for the door');
  await tab.click(...(await on(tab, place, 1450, 250)));

  await on(tab, send, { do: 'mode', mode: '3d' });
  // 4 × 0.2 × 2.7 m less 0.9 × 0.2 × 2.1 m.
  const cut = await until(tab, facts, (t) => t.includes('1.782 m³'), 'combine: the door is out of the wall');
  check(cut === undefined || /Cut by Door/.test(await on(tab, facts)), 'combine: the wall says what cuts it');
  check(!/Door in one place/.test(await on(tab, facts)), 'combine: the door is seen in the wall alone');
  if (process.env.SHOT) {
    (await import('node:fs')).writeFileSync(process.env.SHOT, Buffer.from(await tab.shot(), 'base64'));
  }

  await on(tab, send, { do: 'row', id: 'move_edge', sheet: plan, args: { edges: [{ item: door, span: 1 }], by: 100 } });
  await until(tab, facts, (t) => t.includes('1.74 m³'), 'combine: a wider door takes more out');
  await on(tab, send, { do: 'undo' });
  await on(tab, send, { do: 'undo' });
  await until(tab, facts, (t) => t.includes('2.16 m³') && t.includes('Door in one place'), 'combine: undone, each is a solid of its own');

  // The same in 3D, by a face of each: the tool in hand on the drawing is there again on the way back.
  await on(tab, send, { do: 'mode', mode: 'design' });
  await on(tab, send, { do: 'pick', tool: 'polyline' });
  await on(tab, send, { do: 'mode', mode: '3d' });
  await on(tab, send, { do: 'pick', tool: 'subtract' });
  await until(tab, () => document.getElementById('hint').checkVisibility({ visibilityProperty: true }), Boolean, 'combine: 3D says what to pick');
  await until(tab, () => Boolean(window.pad.solids.eye), Boolean, 'combine: 3D is drawn');
  /** A point of the 3D view where that part is under the pointer. */
  const seen = (name) => {
    const { solids } = window.pad;
    solids.x.solid_look(solids.eye.n);
    for (let y = 100; y < 700; y += 10) {
      for (let x = 100; x < 1100; x += 10) if (solids.json(solids.x.solid_pick(x, y))?.name === name) return [x, y];
    }
    return null;
  };
  await tab.click(...(await on(tab, seen, 'Wall')));
  await until(tab, hint, (t) => t.includes('take out of it'), 'combine: the wall is picked by a face');
  await tab.click(...(await on(tab, seen, 'Door')));
  await until(tab, facts, (t) => t.includes('1.782 m³') && t.includes('Cut by Door'), 'combine: and the door out of it');
  await on(tab, (key) => dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true })), 'Escape');
  await on(tab, send, { do: 'mode', mode: 'design' });
  check((await on(tab, () => window.pad.pad.chrome().tool)) === 'polyline', 'combine: the tool of the drawing is there again');

  // A line across the wall makes two of it (K2f): the side that is picked keeps the name.
  await on(tab, call, 'line', { refs: [[2500, -500], [2500, 700]] });
  await on(tab, send, { do: 'pick', tool: 'split' });
  await tab.click(...(await on(tab, place, 3500, 200)));
  await until(tab, hint, (t) => t.includes('straight line'), 'combine: split asks for the line');
  await tab.click(...(await on(tab, place, 2500, 500)));
  await on(tab, send, { do: 'mode', mode: '3d' });
  // 1.5 × 0.2 × 2.7 m, and what is left of 1.782 m³.
  await until(tab, facts, (t) => t.includes('0.81 m³') && t.includes('Wall 2') && t.includes('0.972 m³'), 'combine: two halves, the door in one');
  check(!(await on(tab, () => document.getElementById('hint').checkVisibility({ visibilityProperty: true }))), 'combine: 3D has no key for split, so no hint');
  // One of them is deleted by a pick of its face, with its key's letter; an undo brings it back.
  await on(tab, (key) => dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true })), 'e');
  await until(tab, hint, (t) => t.includes('solid to delete'), 'combine: E in 3D asks for the solid');
  await tab.click(...(await on(tab, seen, 'Wall 2')));
  await until(tab, facts, (t) => !t.includes('Wall 2') && t.includes('0.81 m³'), 'combine: one pick deletes it, and no other');
  await on(tab, send, { do: 'undo' });
  await until(tab, facts, (t) => t.includes('Wall 2'), 'combine: an undo brings it back');
  await on(tab, (key) => dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true })), 'Escape');
  if (process.env.SPLIT) {
    (await import('node:fs')).writeFileSync(process.env.SPLIT, Buffer.from(await tab.shot(), 'base64'));
  }

  // A slot through a round column (S3b): its round side is drawn with the cut in it.
  await on(tab, send, { do: 'mode', mode: 'design' });
  await on(tab, send, { do: 'new_figure', name: 'Column' });
  await on(tab, call, 'circle', { center: [0, 0], radius: 500 });
  await on(tab, call, 'rectangle', { corners: [[-600, -300], [600, 300]] });
  const [column, slot] = await on(tab, () => {
    const figure = JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Column');
    return figure.items.map((i) => i.meta.id);
  });
  await on(tab, call, 'extrude', { outline: column, depth: 3000, name: 'Column' });
  await on(tab, call, 'extrude', { outline: slot, depth: 1000, name: 'Slot' });
  await on(tab, send, { do: 'home' });
  await on(tab, send, { do: 'pick', tool: 'subtract' });
  await tab.click(...(await on(tab, place, 0, 500)));
  await tab.click(...(await on(tab, place, 600, 0)));
  await on(tab, send, { do: 'mode', mode: '3d' });
  // π × 0.5² × 3 m less the slot: 4 × (the area under a quarter arc up to 0.3 m) × 1 m.
  await until(tab, facts, (t) => t.includes('1.79') && t.includes('Cut by Slot'), 'combine: a slot through a round column');
  if (process.env.ROUND) {
    (await import('node:fs')).writeFileSync(process.env.ROUND, Buffer.from(await tab.shot(), 'base64'));
  }
} finally {
  await close();
}
