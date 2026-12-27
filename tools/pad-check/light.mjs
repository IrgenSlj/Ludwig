// Neon and LEDs in a real browser (PLAN A3): a tube drawn by hand, a shape lit by a tap, lamps apart, the drawer of colours,
// and what is painted on the paper and on a dark one.

import { writeFileSync } from 'node:fs';
import { check } from './common.mjs';
import { on, ready, served, until, wait } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const lights = () => JSON.parse(window.pad.pad.book()).sheets.flatMap((s) => s.items ?? []).filter((i) => !i.meta.deleted).map((i) => i.light ?? 'out').join(' ');
const hint = () => document.querySelector('#hint span').textContent;
const spot = (label) => {
  const r = [...document.querySelectorAll('button')].find((e) => e.checkVisibility() && (e.getAttribute('aria-label')?.startsWith(label) || e.textContent === label))?.getBoundingClientRect();
  return r && [r.x + r.width / 2, r.y + r.height / 2];
};
const colours = () => [...document.querySelectorAll('.swatch[data-value]')].filter((e) => e.checkVisibility()).map((e) => e.getAttribute('aria-label'));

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
  await until(tab, () => window.pad.pad.chrome().groups.some((g) => g.entries.some((e) => e.id === 'neon')), Boolean, 'the lights are in Sketch');
  if (process.env.DARK) await on(tab, () => window.pad.send({ do: 'look', sheet: window.pad.pad.chrome().sheets[0].id, paper: 'blueprint' }));
  await on(tab, send, { do: 'pick', tool: 'neon' });
  await until(tab, hint, (t) => t.startsWith('Draw a tube'), 'what to do');
  await tab.drag([180, 420], [230, 260], [300, 240], [330, 330], [270, 420], [330, 460], [430, 380], [500, 250], [560, 300], [540, 420], [620, 440]);
  await until(tab, lights, (l) => l === 'neon', 'a tube drawn by hand');
  await until(tab, () => window.pad.pad.chrome().controls.join(), (c) => c === 'glow', 'its colour is its one value');
  await wait(60);
  await tab.click(...await on(tab, spot, 'Colour of the light'));
  const names = await until(tab, colours, (l) => l.length >= 10, 'the drawer opens');
  check(names?.includes('Turquoise') && names.includes('Warm white'), `its colours by name: ${names}`);
  await tab.click(...await on(tab, spot, 'Blue'));
  await on(tab, send, { do: 'pick', tool: 'circle' });
  await tab.click(850, 320);
  await tab.click(950, 320);
  await on(tab, send, { do: 'pick', tool: 'neon' });
  await tab.click(950, 320);
  await until(tab, lights, (l) => l === 'neon neon', 'a circle lit by a tap');
  await on(tab, send, { do: 'style', glow: 'warm_white' });
  await on(tab, send, { do: 'pick', tool: 'leds' });
  await tab.drag([200, 600], [420, 570], [640, 610], [980, 580]);
  await until(tab, lights, (l) => l === 'neon neon strip', 'a strip');
  await on(tab, send, { do: 'cycle' });
  await until(tab, () => document.getElementById('tool-mode').getAttribute('aria-pressed'), (v) => v === 'true', 'lamps apart');
  await on(tab, send, { do: 'style', glow: 'green' });
  await tab.drag([200, 700], [420, 760], [640, 700], [980, 760]);
  await until(tab, lights, (l) => l === 'neon neon strip lamps', 'lamps on a wire');
  if (process.env.SHOT) {
    await wait(300);
    writeFileSync(process.env.SHOT, Buffer.from(await tab.shot(), 'base64'));
  }
  await tab.click(200, 700);
  await until(tab, lights, (l) => l === 'neon neon strip out', 'a second tap puts it out');
  await on(tab, send, { do: 'undo' });
  await until(tab, lights, (l) => l === 'neon neon strip lamps', 'and undo lights it again');
  const stopped = await on(tab, () => window.faults);
  check(!stopped.length, `the pad stopped: ${stopped}`);
} finally {
  await close();
}
