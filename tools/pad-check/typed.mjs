// A small pavilion made with real keys in the command line alone (V398): plan, solids with their heights, bars, a stair,
// changes in 3D, a floor plan, a section, a page and the export. Every step has to be taken, and every solid to pass.

import { writeFileSync } from 'node:fs';
import { check } from './common.mjs';
import { on, ready, served, until, wait } from './page.mjs';

const WALK = [
  ['design', ['rec 0,0 6000,4000', '', 'dim 0,0 6000,0 3000,-600', ''], { items: 2 }],
  ['design', ['extrude', '2700', '3000,0', '', 'box 0,0 6000 4000 -200', '', 'box 2000,-100 900 400 2100', '', 'subtract', '0,2000,1000', '2450,-100', ''], { parts: 3 }],
  ['design', ['box 4000,-100,900 1200 400 1200', '', 'subtract', '0,2000,1000', '4500,-100', ''], { parts: 4 }],
  ['3d', ['bar', 'radius 50', '0,-1500,0 0,-1500,2700', '', 'copy', '0,-1500', '', '0,-1500', '3000,-1500', '6000,-1500', ''], { parts: 7 }],
  ['3d', ['bar 0,-1500,2700 6000,-1500,2700', '', 'move', '1500,-1500,2700', '', '0,0', '0,0,50', 'stair', '8000,0', '8000,4000', ''], { parts: 9 }],
  ['3d', ['rotate', '8000,2000', '', '8000,0', '90', 'zoom fit', 'undo', 'redo'], { parts: 9 }],
  ['design', ['floor plan', '1000', 'section', '3000,-3000', '3000,6000', '5000,2000'], { sheets: 3 }],
  ['design', ['new sheet', 'place view', '200,150', ''], { sheets: 4 }],
];
/** What the line says where it took nothing of what was typed. */
const LOST = /nothing to pick|Not a coordinate|No command|Start a command|typed in|works flat|above zero/;

const { url, browser, close } = await served();
try {
  const tab = await browser.tab();
  await tab.size(1400, 850);
  await tab.open(url());
  await ready(tab);
  await on(tab, () => window.pad.send({ do: 'line', open: true }));
  const now = () => {
    const [c, b] = [window.pad.pad.chrome(), JSON.parse(window.pad.pad.book())];
    const live = (list) => (list ?? []).filter((x) => !x.deleted && !x.meta?.deleted).length;
    const said = c.line.said.at(-1);
    return { said: said?.typed ? '' : (said?.text ?? ''), items: b.sheets.reduce((n, s) => n + live(s.items), 0), parts: live(b.parts), sheets: live(b.sheets) };
  };
  const type = async (text) => {
    for (const c of text) await tab.key(c);
    await tab.key('Enter');
    await wait(40);
  };
  for (const [i, [mode, texts, makes]] of WALK.entries()) {
    await on(tab, (mode) => window.pad.send({ do: 'mode', mode }), mode);
    await wait(150);
    for (const text of texts) {
      await type(text);
      const { said } = await on(tab, now);
      check(!LOST.test(said), `typed: step ${i + 1}, “${text}”: ${said}`);
    }
    const is = await on(tab, now);
    for (const [what, n] of Object.entries(makes)) check(is[what] === n, `typed: step ${i + 1} leaves ${n} ${what}: ${JSON.stringify(is)}`);
    if (process.env.SHOT) writeFileSync(`${process.env.SHOT}-${i + 1}.png`, Buffer.from(await tab.shot(), 'base64'));
    for (let k = 0; k < 3; k++) await tab.key('Escape');
  }
  await on(tab, () => window.pad.send({ do: 'mode', mode: '3d' }));
  await until(tab, () => document.body.innerText, (s) => /all passed/.test(s), 'typed: every solid passes, the wall with its door and window too');
  const open = (id) => document.getElementById(id)?.classList.contains('on');
  await type('layers');
  await until(tab, open, (s) => s, 'typed: the layers’ window opens by its name', 'layers');
  await type('export');
  await until(tab, () => document.querySelector('.formats button')?.textContent ?? '', (s) => s, 'typed: Export shows the formats');
} finally {
  await close();
}
