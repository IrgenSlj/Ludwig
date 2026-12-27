// Screen print in a real browser (PLAN A5): the squeegee pulled across two shapes that overlap, in two inks; where they meet
// the inks multiply on the canvas; and a tone in dots along the pull.

import { writeFileSync } from 'node:fs';
import { check } from './common.mjs';
import { on, ready, served, until, wait } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const prints = () => JSON.parse(window.pad.pad.book()).sheets.flatMap((s) => s.items ?? []).filter((i) => !i.meta.deleted && i.body.screen).map((i) => i.body.screen.length).join(' ');
const spot = (label) => {
  const r = [...document.querySelectorAll('button')].find((e) => e.checkVisibility() && e.textContent === label)?.getBoundingClientRect();
  return r && [r.x + r.width / 2, r.y + r.height / 2];
};
/** The mean colour of a square of the picture, 0 to 1 a channel. */
const tone = async (png, x, y, r) => {
  const bitmap = await createImageBitmap(await (await fetch(`data:image/png;base64,${png}`)).blob());
  const k = bitmap.width / innerWidth, g = new OffscreenCanvas(bitmap.width, bitmap.height).getContext('2d');
  g.drawImage(bitmap, 0, 0);
  const { data } = g.getImageData((x - r) * k, (y - r) * k, 2 * r * k, 2 * r * k), sum = [0, 0, 0];
  for (let i = 0; i < data.length; i += 4) for (let c = 0; c < 3; c++) sum[c] += data[i + c];
  return sum.map((v) => v / (data.length / 4) / 255);
};

try {
  const tab = await browser.tab();
  await tab.size(1200, 900);
  await tab.open(url());
  await ready(tab);
  await on(tab, () => {
    window.faults = [];
    addEventListener('error', (e) => window.faults.push(e.message));
    window.pad.send({ do: 'display', display: { ...window.pad.pad.chrome().display, rest: { idle_s: 0, group_s: 0, plain_s: 0 } } });
  });
  await wait(60);
  await tab.click(...await on(tab, spot, 'Sketch'));
  await until(tab, () => window.pad.pad.chrome().groups.some((g) => g.entries.some((e) => e.id === 'screen_print')), Boolean, 'the screen is in Sketch');
  if (process.env.DARK) await on(tab, () => window.pad.send({ do: 'look', sheet: window.pad.pad.chrome().sheets[0].id, paper: 'blueprint' }));
  await on(tab, send, { do: 'pick', tool: 'circle' });
  await tab.click(450, 300), await tab.click(600, 300);
  await tab.click(650, 300), await tab.click(800, 300);
  await tab.click(550, 640), await tab.click(720, 640);
  await on(tab, send, { do: 'pick', tool: 'screen_print' });
  await until(tab, () => document.querySelector('#hint span').textContent, (t) => t.startsWith('Pull the squeegee'), 'what to do');
  await on(tab, send, { do: 'style', colour: '#f0c23f' });
  await tab.drag([350, 220], [350, 300], [350, 420]);
  await until(tab, prints, (p) => p === '0', 'a pull prints a film');
  await on(tab, send, { do: 'style', colour: '#2f62ab' });
  await tab.drag([760, 220], [760, 300], [760, 420]);
  await until(tab, prints, (p) => p === '0 0', 'and one over it');
  await on(tab, send, { do: 'cycle' });
  await until(tab, () => document.getElementById('tool-mode').textContent + document.getElementById('tool-mode').getAttribute('aria-pressed'), (v) => v === 'In dots: yestrue', 'in dots');
  await on(tab, send, { do: 'style', colour: '#c9432f' });
  // Half way the ink lies behind the squeegee and the paper before it is bare.
  const left = { button: 'left', clickCount: 1 };
  await tab.mouse('mouseMoved', 400, 640), await tab.mouse('mousePressed', 400, 640, { ...left, buttons: 1 });
  for (const x of [450, 500, 560]) await tab.mouse('mouseMoved', x, 640, { button: 'left', buttons: 1 });
  await wait(200);
  const half = await tab.shot();
  if (process.env.SHOT) writeFileSync(`${process.env.SHOT}.half.png`, Buffer.from(half, 'base64'));
  if (!process.env.DARK) {
    const [laid, bare] = [await on(tab, tone, half, 480, 640, 20), await on(tab, tone, half, 640, 640, 20)];
    check(laid[2] < bare[2] - 0.2, `the squeegee lays the ink as it goes: ${laid[2].toFixed(2)} behind, ${bare[2].toFixed(2)} before`);
  }
  await tab.mouse('mouseMoved', 700, 640, { button: 'left', buttons: 1 }), await tab.mouse('mouseReleased', 700, 640, left);
  await until(tab, prints, (p) => p === '0 0 2', 'a tone');
  await tab.mouse('mouseMoved', 1100, 100);
  await wait(300);
  const png = await tab.shot();
  if (process.env.SHOT) writeFileSync(process.env.SHOT, Buffer.from(png, 'base64'));
  if (!process.env.DARK) {
    const at = (x, y, r = 8) => on(tab, tone, png, x, y, r);
    const [paper, yellow, blue, both] = [await at(1050, 640), await at(380, 300), await at(730, 300), await at(550, 300)];
    const want = yellow.map((v, c) => v * blue[c] / paper[c]);
    check(both.every((v, c) => Math.abs(v - want[c]) < 0.04), `the inks multiply: ${both.map((v) => v.toFixed(2))}, not ${want.map((v) => v.toFixed(2))}`);
    const [full, faint] = [await at(420, 640, 20), await at(690, 640, 20)];
    check(full[2] < faint[2] - 0.2, `the tone runs out along the pull: ${full[2].toFixed(2)} to ${faint[2].toFixed(2)}`);
  }
  const stopped = await on(tab, () => window.faults);
  check(!stopped.length, `the pad stopped: ${stopped}`);
} finally {
  await close();
}
