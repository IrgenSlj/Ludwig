// The part that is picked in 3D and what is known of it (PLAN K2e): its name, what it is and a property, typed beside it, each
// one step that undo takes back.

import { check } from './common.mjs';
import { on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
const part = () => {
  const { name, role, props } = JSON.parse(window.pad.pad.book()).parts[0];
  return JSON.stringify({ name, role, props });
};
const panel = () => {
  const el = document.getElementById('part-about');
  return el?.checkVisibility() ? [...el.querySelectorAll('input,select')].map((f) => f.value).join('|') : null;
};
/** Types in the field of that label, and leaves it by Enter. */
const type = (label, text) => {
  const field = [...document.querySelectorAll('#part-about label.field')].find((l) => l.textContent.startsWith(label));
  const input = field.querySelector('input');
  input.focus();
  input.value = text;
  input.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
};
const role = (value) => {
  const pick = document.querySelector('#part-about select');
  pick.value = value;
  pick.dispatchEvent(new Event('change', { bubbles: true }));
};

try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.open(url('ludwig'));
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Ground floor' });
  await on(tab, call, 'rectangle', { corners: [[0, 0], [4000, 200]] });
  const wall = await on(tab, () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Ground floor').items[0].meta.id);
  await on(tab, call, 'extrude', { outline: wall, depth: 2700, holes: [], name: 'Wall' });
  await on(tab, send, { do: 'mode', mode: '3d' });
  await until(tab, () => document.getElementById('solid-facts').innerText, (t) => t.includes('2.16 m³'), 'about: the wall stands');
  check((await on(tab, panel)) === null, 'about: nothing is picked, so nothing is asked');
  const at = await on(tab, () => {
    const { solids } = window.pad;
    solids.x.solid_look(solids.eye.n);
    for (let y = 100; y < 700; y += 10) for (let x = 100; x < 1100; x += 10) if (solids.x.solid_pick(x, y) && solids.json(solids.x.solid_pick(x, y))) return [x, y];
    return null;
  });
  await tab.click(...at);
  await until(tab, panel, (t) => t === 'Wall||', 'about: the picked part is there to describe');
  await on(tab, role, 'wall');
  await until(tab, panel, (t) => t === 'Wall|wall|', 'about: it is a wall');
  await on(tab, type, 'Add', 'Fire rating: EI 30');
  await until(tab, panel, (t) => t === 'Wall|wall|EI 30|', 'about: a property is added');
  await on(tab, type, 'Add', 'U: 0.18');
  await until(tab, panel, (t) => t === 'Wall|wall|EI 30|0.18|', 'about: and a number');
  await on(tab, type, 'Name', 'North wall');
  await until(tab, part, (t) => t === '{"name":"North wall","role":"wall","props":{"Fire rating":"EI 30","U":0.18}}', 'about: the book has it all');
  await until(tab, () => document.getElementById('solid-facts').innerText, (t) => t.includes('North wall, wall, in one place') && t.includes('North wall, place 1'), 'about: the facts say it');
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(process.env.SHOT, Buffer.from(await tab.shot(), 'base64'));
  await on(tab, type, 'U', '');
  await until(tab, panel, (t) => t === 'North wall|wall|EI 30|', 'about: an emptied one is taken away');
  await on(tab, send, { do: 'undo' });
  await until(tab, panel, (t) => t === 'North wall|wall|EI 30|0.18|', 'about: one undo brings it back');
  await on(tab, send, { do: 'mode', mode: 'design' });
  await until(tab, panel, (t) => t === null, 'about: the drawing has no such panel');
} finally {
  await close();
}
