// The laser in a real browser (PLAN A6): its three jobs on shapes that are there, by a tap each, and a line drawn under the head.

import { writeFileSync } from 'node:fs';
import { check } from './common.mjs';
import { on, ready, served, until, wait } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const burns = () => JSON.parse(window.pad.pad.book()).sheets.flatMap((s) => s.items ?? []).filter((i) => !i.meta.deleted && i.burn).map((i) => i.burn).sort().join(' ');
const mode = () => document.getElementById('tool-mode').textContent;
const spot = (label) => {
  const r = [...document.querySelectorAll('button')].find((e) => e.checkVisibility() && e.textContent === label)?.getBoundingClientRect();
  return r && [r.x + r.width / 2, r.y + r.height / 2];
};

try {
  const tab = await browser.tab();
  await tab.size(1200, 900);
  await tab.open(url('pad'));
  await ready(tab);
  await on(tab, () => {
    window.faults = [];
    addEventListener('error', (e) => window.faults.push(e.message));
    window.pad.send({ do: 'display', display: { ...window.pad.pad.chrome().display, rest: { idle_s: 0, group_s: 0, plain_s: 0 } } });
  });
  await wait(60);
  await tab.click(...await on(tab, spot, 'Art'));
  await until(tab, () => window.pad.pad.chrome().groups.some((g) => g.entries.some((e) => e.id === 'laser')), Boolean, 'the laser is in Art');
  if (process.env.DARK) await on(tab, () => window.pad.send({ do: 'look', sheet: window.pad.pad.chrome().sheets[0].id, paper: 'blueprint' }));
  await on(tab, send, { do: 'pick', tool: 'circle' });
  await tab.click(450, 300), await tab.click(580, 300);
  await tab.click(450, 300), await tab.click(500, 300);
  await on(tab, send, { do: 'pick', tool: 'rectangle' });
  await tab.click(680, 200), await tab.click(980, 420);
  await on(tab, send, { do: 'pick', tool: 'laser' });
  await until(tab, mode, (t) => t === 'Cut', 'the cut comes first');
  await tab.click(580, 300);
  await until(tab, burns, (b) => b === 'cut', 'a tap cuts the ring');
  await on(tab, send, { do: 'cycle' });
  await until(tab, mode, (t) => t === 'Score', 'then the score');
  await tab.click(680, 300);
  await until(tab, burns, (b) => b === 'cut score', 'a tap scores the frame');
  await on(tab, send, { do: 'cycle' });
  await until(tab, mode, (t) => t === 'Engrave', 'then the engraving');
  await tab.click(530, 300);
  await tab.click(800, 300);
  await until(tab, burns, (b) => b === 'cut engrave engrave score', 'and in a closed shape it engraves the area');
  await on(tab, send, { do: 'cycle' });
  const left = { button: 'left', clickCount: 1 };
  await tab.mouse('mouseMoved', 350, 600), await tab.mouse('mousePressed', 350, 600, { ...left, buttons: 1 });
  for (const [x, y] of [[420, 660], [500, 600], [580, 540], [660, 600], [740, 660]]) await tab.mouse('mouseMoved', x, y, { button: 'left', buttons: 1 });
  await wait(200);
  if (process.env.SHOT) writeFileSync(process.env.SHOT, Buffer.from(await tab.shot(), 'base64'));
  await tab.mouse('mouseReleased', 740, 660, left);
  await until(tab, burns, (b) => b === 'cut cut engrave engrave score', 'a line drawn is cut');
  // The same sheet for the machine: the cuts, half a beam aside, and the other jobs before them.
  const file = await on(tab, async () => {
    const saved = new Promise((ok) => (HTMLAnchorElement.prototype.click = function () { ok([this.download, this.href]); }));
    const button = [...document.querySelectorAll('#file button')].find((b) => b.textContent === 'Export for laser');
    button.parentElement.querySelector('input').value = '0.3';
    button.click();
    const [name, href] = await saved;
    return `${name} ${await (await fetch(href)).text()}`;
  });
  const at = ['Engrave', 'Score', 'Cut'].map((layer) => file.lastIndexOf(`\n8\n${layer}\n`));
  check(file.startsWith('laser.dxf 0\nSECTION') && at[0] > 0 && at[0] < at[1] && at[1] < at[2], `Export for laser: ${at} ${file.slice(0, 40)}`);
  const stopped = await on(tab, () => window.faults);
  check(!stopped.length, `the pad stopped: ${stopped}`);
} finally {
  await close();
}
