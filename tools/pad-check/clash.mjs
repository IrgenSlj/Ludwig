// What the picked part clashes with and what stands nearest to it (PLAN K5a), said under the parts in 3D, and said anew when
// its drawing changes.

import { check } from './common.mjs';
import { on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
const facts = () => document.getElementById('solid-facts').innerText;
const last = () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Ground floor').items.at(-1).meta.id;

try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.open(url('ludwig'));
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Ground floor' });
  const block = async (name, corners) => {
    await on(tab, call, 'rectangle', { corners });
    await on(tab, call, 'extrude', { outline: await on(tab, last), depth: 2700, holes: [], name });
  };
  await block('Wall', [[0, 0], [4000, 200]]);
  await block('Column', [[1000, 100], [1300, 400]]);
  await block('Bench', [[0, 500], [400, 900]]);
  await on(tab, send, { do: 'mode', mode: '3d' });
  await until(tab, facts, (t) => t.includes('Bench'), 'clash: the parts stand');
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
  await tab.click(...at);
  await until(tab, facts, (t) => t.includes('Clashes with Column: 0.081 m³ in both') && t.includes('Nearest: Bench, 300 mm away'), 'clash: the wall says both');
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(process.env.SHOT, Buffer.from(await tab.shot(), 'base64'));
  // The same parts leave as one file for other programs (K5c).
  const file = await on(tab, async () => {
    const saved = new Promise((ok) => (HTMLAnchorElement.prototype.click = function () { ok([this.download, this.href]); }));
    [...document.querySelectorAll('#file button')].find((b) => b.textContent === 'Export STEP').click();
    const [name, href] = await saved;
    return `${name} ${await (await fetch(href)).text()}`;
  });
  const times = (what) => file.split(what).length - 1;
  check(file.startsWith('solids.step ISO-10303-21;') && file.endsWith('END-ISO-10303-21;\n'), `Export STEP saves the solids: ${file.slice(0, 60)}`);
  check(times('=MANIFOLD_SOLID_BREP(') === 3 && times("=PRODUCT('Column',") === 1, 'every part is in the file by its name');
  await on(tab, send, { do: 'undo' });
  await on(tab, send, { do: 'undo' });
  await until(tab, facts, (t) => t.includes('Clashes with Column') && !t.includes('Bench'), 'clash: without the bench there is no nearest part');
} finally {
  await close();
}
