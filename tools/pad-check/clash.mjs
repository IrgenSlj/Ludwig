// What the picked part clashes with and what stands nearest to it (K5a), said under the parts in 3D, and said anew when
// its drawing changes.

import { check } from './common.mjs';
import { handed, hands, on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
const facts = () => document.getElementById('solid-facts').textContent.replace(/\s+/g, ' ').trim();
const last = () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Ground floor').items.at(-1).meta.id;

try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Ground floor' });
  const block = async (name, corners) => {
    await on(tab, call, 'rectangle', { corners });
    await on(tab, call, 'extrude', { outline: await on(tab, last), depth: 2700, holes: [], name });
  };
  await block('Wall', [[0, 0], [4000, 200]]);
  await block('Column', [[1000, 100], [1300, 400]]);
  await block('Bench', [[0, 500], [400, 900]]);
  await hands(tab, '3d');
  await until(tab, facts, (t) => t.trim() === '3 parts · all passed · pick one to read it', 'clash: the parts stand, and one line says so');
  check(!/Clashes|Nearest/.test(await on(tab, facts)), 'clash: nothing is picked, so nothing is said');
  const at = await on(tab, () => {
    const { solids } = window.pad;
    solids.x.solid_look(solids.eye.n);
    for (let y = 100; y < 700; y += 10) {
      for (let x = 100; x < 1100; x += 10) {
        const len = solids.x.solid_pick(x, y);
        if (len && solids.json(len).name === 'Wall') return [x, y];
      }
    }
    return null;
  });
  // The pick is told first; its neighbours are measured once, when the hand rests (2.13).
  await on(tab, () => {
    const { solids } = window.pad;
    const { x } = solids;
    window.asked = [];
    const solid_beside = (...of) => (window.asked.push(document.getElementById('solid-facts').textContent.includes('Wall')), x.solid_beside(...of));
    solids.x = { ...x, solid_beside };
  });
  await tab.click(...at);
  await until(tab, facts, (t) => t.includes('Clashes with Column: 0.081 m³ in both') && t.includes('Nearest: Bench, 300 mm away'), 'clash: the wall says both');
  const asked = await on(tab, () => (window.pad.solids.tell(), window.pad.solids.tell(), window.asked));
  check(asked.length === 1 && asked[0], `clash: the pick is told before its neighbours are measured, and they are measured once: ${asked}`);
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(process.env.SHOT, Buffer.from(await tab.shot(), 'base64'));
  // The same parts leave as one file for other programs (K5c).
  const file = await handed(tab, 'STEP');
  const times = (what) => file.split(what).length - 1;
  check(file.startsWith('sketch.step ISO-10303-21;') && file.endsWith('END-ISO-10303-21;\n'), `Export STEP saves the solids: ${file.slice(0, 60)}`);
  check(times('=MANIFOLD_SOLID_BREP(') === 3 && times("=PRODUCT('Column',") === 1, 'every part is in the file by its name');
  await on(tab, send, { do: 'undo' });
  await on(tab, send, { do: 'undo' });
  await until(tab, facts, (t) => t.includes('Clashes with Column') && !t.includes('Bench'), 'clash: without the bench there is no nearest part');
  // More parts than have room under the model: one line with none picked, the picked one alone, and a fault is never hidden.
  const id = (name) => JSON.parse(window.pad.pad.book()).parts.findLast((p) => p.name === name).meta.id;
  // A call made past the page is seen by it at the next step it takes itself.
  const seen = async () => (await on(tab, send, { do: 'undo' }), await on(tab, send, { do: 'redo' }));
  await block('Bench', [[0, 500], [400, 900]]);
  await block('Table', [[1000, 1500], [1800, 2300]]);
  await seen();
  await until(tab, facts, (t) => t.includes('Wall in one place') && !/Table|Column in|Bench in/.test(t), 'clash: of four parts the picked one alone is told');
  await tab.click(1190, 790);
  await until(tab, facts, (t) => t.trim() === '4 parts · all passed · pick one to read it', 'clash: with none picked one line counts the parts');
  await block('Stool', [[3000, 1500], [3400, 1900]]);
  await on(tab, call, 'subtract', { part: await on(tab, id, 'Table'), with: [await on(tab, id, 'Bench')] });
  await seen();
  const fault = await until(tab, facts, (t) => t === '! 4 parts · 1 did not pass · press to see them', 'clash: a part with a fault is told').then(async () => {
    await on(tab, () => document.querySelector('#solid-facts button').click());
    return until(tab, facts, (t) => t.includes('Cut by Bench, which does not touch it'), 'clash: and a press on it shows why');
  });
  check(!/Wall|Column/.test(fault), `clash: and no part without one: ${fault}`);
  // A program beside the hand hears the same with its look (3.22).
  const heard = await on(tab, () => JSON.parse(window.pad.answer(JSON.stringify({ ask: 'read' }))).faults);
  check(JSON.stringify(heard) === JSON.stringify([{ part: await on(tab, id, 'Table'), why: 'it shows, but without Bench, which does not touch it' }]), `clash: a program is told of it: ${JSON.stringify(heard)}`);
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(process.env.SHOT, Buffer.from(await tab.shot(), 'base64'));
  // A size is said in whole mm, and to a tenth where it is not whole.
  await block('Slab', [[5000, 0], [5333.3333, 100]]);
  await block('Shim', [[5333.36, 0], [5400, 100]]);
  await seen();
  await on(tab, (part) => window.pad.solids.sight.send({ do: 'parts', parts: [{ part }], more: false }), await on(tab, id, 'Slab'));
  await until(tab, facts, (t) => t.includes('333.3 × 100 × 2700 mm'), 'clash: a size is told to a tenth of a mm');
  const by = await on(tab, () => {
    const { solids } = window.pad;
    const at = solids.rows.findIndex((r) => r.name === 'Slab');
    return solids.beside({ part: solids.rows[at].id, place: 0 });
  });
  check(/Nearest: Shim, less than 0\.1 mm away/.test(by), `clash: and what is nearer than that is not said to touch: ${by}`);
} finally {
  await close();
}
