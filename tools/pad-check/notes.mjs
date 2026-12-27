// Words that wrap, and one instrument at a time, in a real browser (SC4): a sticky note becomes a square of whole words, with
// the cursor where it was; the ruler's key lays it and puts it away; the template comes whole into view.

import { writeFileSync } from 'node:fs';
import { check } from './common.mjs';
import { on, ready, served, until, wait } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const words = () => document.getElementById('note').value;
const laid = () => window.pad.pad.chrome().desk.join();
const shot = async (tab, name) => {
  if (process.env.SHOT) writeFileSync(`${process.env.SHOT}-${name}.png`, Buffer.from(await tab.shot(), 'base64'));
};

try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  await on(tab, () => window.pad.send({ do: 'mode', mode: 'sketch' }));
  await on(tab, () => {
    window.faults = [];
    addEventListener('error', (e) => window.faults.push(e.message));
  });
  await on(tab, send, { do: 'pick', tool: 'sticky' });
  await tab.click(300, 250);
  await until(tab, () => document.activeElement === document.getElementById('note'), Boolean, 'notes: the field is open');
  const said = 'Ask the carpenter whether the oak boards can be had in twelve metres before we draw the long wall again';
  for (const word of said.split(' ')) await tab.type(`${word} `);
  const lines = (await on(tab, words)).split('\n');
  check(lines.length > 3 && lines.join(' ').trimEnd() === said, `notes: whole words on several lines: ${JSON.stringify(lines)}`);
  const box = await on(tab, () => {
    const r = document.getElementById('note').getBoundingClientRect(), px = parseFloat(getComputedStyle(document.getElementById('note')).fontSize);
    return [r.width / px, r.height / px];
  });
  check(box[0] < 14, `notes: about a square, not a strip: ${box} em`);
  // As wide in the field as it is measured for the paper under it.
  const wide = await on(tab, () => {
    const e = document.getElementById('note'), s = getComputedStyle(e), g = document.createElement('canvas').getContext('2d');
    const line = e.value.split('\n')[0], px = parseFloat(s.fontSize);
    g.font = `${px}px ${s.fontFamily}`;
    const shown = g.measureText(line).width / px + line.length * (parseFloat(s.letterSpacing) || 0) / px;
    g.font = `100px ${s.fontFamily}`;
    return [shown, g.measureText(line).width / 100];
  });
  check(Math.abs(wide[0] - wide[1]) < 0.1, `notes: the letters stay on their paper: ${wide} em`);
  // A word put into the first line breaks that line only, and the cursor stays behind it.
  await on(tab, () => document.getElementById('note').setSelectionRange(4, 4));
  await tab.type('old ');
  const at = await on(tab, () => { const e = document.getElementById('note'); return [e.value.slice(0, e.selectionStart), e.value.replaceAll('\n', ' ')]; });
  check(at[0] === 'Ask old ' && at[1].trimEnd() === said.replace('Ask ', 'Ask old '), `notes: a word in the middle: ${JSON.stringify(at)}`);
  await shot(tab, 'sticky');
  await tab.click(900, 650);
  await until(tab, () => window.pad.pad.chrome().status.editing ?? null, (e) => e === null, 'notes: a click beside it keeps it');

  await on(tab, send, { do: 'pick', tool: 'pen' });
  await tab.key('R', 8);
  await until(tab, laid, (s) => s === 'rule', 'notes: the ruler\'s key lays it');
  await on(tab, send, { do: 'pick', tool: 'template' });
  await until(tab, laid, (s) => s === 'template', 'notes: the template takes its place');
  await wait(200);
  await shot(tab, 'template');
  await on(tab, send, { do: 'pick', tool: 'template' });
  await until(tab, laid, (s) => s === '', 'notes: and goes with its own key');
  await tab.key('R', 8);
  await until(tab, laid, (s) => s === 'rule', 'notes: the ruler again');
  await tab.key('R', 8);
  await until(tab, laid, (s) => s === '', 'notes: and away');

  // A quick turn of the compass: few points of the pointer, one round arc.
  await on(tab, send, { do: 'pick', tool: 'compass' });
  await tab.drag([700, 450], [860, 450]);
  await tab.drag([860, 450], [700, 290], [540, 450]);
  await wait(200);
  await shot(tab, 'compass');
  const faults = await on(tab, () => window.faults);
  check(!faults.length, `notes: the page says no error: ${faults}`);
} finally {
  await close();
}
