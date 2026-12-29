// The part that is picked in 3D and what is known of it (K2e), in the properties window (G6b): its name, what it is and a
// property, each one step that undo takes back.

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
/** What its rows say, without those that nobody has said anything in, and without how deep it is. */
const panel = () => {
  const el = document.getElementById('properties');
  return el?.checkVisibility() ? [...el.querySelectorAll('input')].filter((f) => !f.closest('label')?.textContent.startsWith('Depth')).map((f) => f.value).filter((t) => t && !/^(Not said|As drawn|By its foot.*|No: .*|As the view)$/.test(t)).join('|') : null;
};
/** Types in the field of that label, and leaves it by Enter. */
const type = (label, text) => {
  const field = [...document.querySelectorAll('#properties label.field')].find((l) => l.textContent.startsWith(label));
  const input = field.querySelector('input');
  input.focus();
  input.value = text;
  input.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
};
/** Presses a value in the list of that row. */
const pressed = (label, text) => {
  document.querySelector(`#properties input[aria-label="${label}"]`).focus();
  [...document.querySelectorAll('#properties .list li')].find((li) => li.textContent === text).click();
};

try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Ground floor' });
  await on(tab, call, 'rectangle', { corners: [[0, 0], [4000, 200]] });
  const wall = await on(tab, () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Ground floor').items[0].meta.id);
  await on(tab, call, 'extrude', { outline: wall, depth: 2700, holes: [], name: 'Wall' });
  await on(tab, send, { do: 'mode', mode: '3d' });
  await until(tab, () => document.getElementById('solid-facts').textContent.replace(/\s+/g, ' ').trim(), (t) => t === '1 part · passed', 'about: the wall stands');
  check((await on(tab, panel)) === null, 'about: nothing is picked, so nothing is asked');
  const at = await on(tab, () => {
    const { solids } = window.pad;
    solids.x.solid_look(solids.eye.n);
    for (let y = 100; y < 700; y += 10) for (let x = 100; x < 1100; x += 10) if (solids.x.solid_pick(x, y) && solids.json(solids.x.solid_pick(x, y))) return [x, y];
    return null;
  });
  await tab.click(...at);
  await until(tab, () => document.getElementById('props-key').disabled, (off) => off === false, 'about: the key comes with the choice');
  check((await on(tab, panel)) === null, 'about: the window waits for its key');
  await on(tab, () => document.getElementById('props-key').click());
  await until(tab, panel, (t) => t === 'Wall', 'about: the picked part is there to describe');
  const told = () => JSON.parse(window.pad.pad.answer('{"ask":"read","known":null,"on":null}').text).hand.solid ?? null;
  check((await on(tab, told))?.place === 0, 'about: a program beside the person is told what they picked');
  await on(tab, pressed, 'Is a', 'Wall');
  await until(tab, panel, (t) => t === 'Wall|Wall', 'about: it is a wall');
  await on(tab, type, 'Add', 'Fire rating: EI 30');
  await until(tab, panel, (t) => t === 'Wall|Wall|EI 30', 'about: a property is added');
  await on(tab, type, 'Add', 'U: 0.18 W/m2K');
  await until(tab, panel, (t) => t === 'Wall|Wall|EI 30|0.18 W/m²K', 'about: and a number that knows what it measures');
  await on(tab, type, 'Name', 'North wall');
  await until(tab, part, (t) => t === '{"name":"North wall","role":"wall","props":{"Fire rating":"EI 30","U":{"value":0.18,"unit":"W/m²K"}}}', 'about: the book has it all');
  await until(tab, () => document.getElementById('solid-facts').textContent.replace(/\s+/g, ' ').trim(), (t) => t.includes('North wall, wall, in one place') && t.includes('North wall, place 1'), 'about: the facts say it');
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(process.env.SHOT, Buffer.from(await tab.shot(), 'base64'));
  const labels = () => [...document.querySelectorAll('#properties label.field span')].map((s) => s.textContent).join();
  await on(tab, type, 'U', '');
  await until(tab, labels, (t) => t.endsWith('Fire rating,Add'), 'about: with its field');
  await until(tab, panel, (t) => t === 'North wall|Wall|EI 30', 'about: an emptied one is taken away');
  await on(tab, send, { do: 'undo' });
  await until(tab, panel, (t) => t === 'North wall|Wall|EI 30|0.18 W/m²K', 'about: one undo brings it back');

  // Its own colour, by hand (LOOK1): 3D paints it, and the first of the list gives it back to the view.
  const red = () => {
    const { solids } = window.pad;
    const { gl } = solids;
    solids.draw();
    const [w, h] = [gl.drawingBufferWidth, gl.drawingBufferHeight];
    const px = new Uint8Array(w * h * 4);
    gl.readPixels(0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, px);
    let n = 0;
    for (let i = 0; i < px.length; i += 4) if (px[i + 3] === 255 && px[i] > 2 * px[i + 1] && px[i] > 60) n++;
    return n / (w * h);
  };
  const own = () => JSON.parse(window.pad.pad.book()).parts[0].colour ?? null;
  check((await on(tab, red)) < 0.001, 'about: as the view paints it, the wall is not red');
  await on(tab, type, 'Colour', '#c02020');
  await until(tab, own, (c) => c === '#c02020', 'about: the wall has a colour of its own');
  await until(tab, red, (n) => n > 0.01, 'about: and 3D paints it so');
  if (process.env.SHOT_RED) (await import('node:fs')).writeFileSync(process.env.SHOT_RED, Buffer.from(await tab.shot(), 'base64'));
  await on(tab, pressed, 'Colour', 'As the view');
  await until(tab, own, (c) => c === null, 'about: chosen from the list, it has none');
  await until(tab, red, (n) => n < 0.001, 'about: and is as the view paints it');

  // How deep it is, by hand (1.7): the solid stands to the new height, and a depth that is none is refused where it was typed.
  const depth = () => JSON.parse(window.pad.pad.book()).parts[0].depth;
  await on(tab, type, 'Depth', '3000');
  await until(tab, depth, (n) => n === 3000, 'about: a wall is made higher');
  await until(tab, () => window.pad.solids.picked, (p) => p === null, 'about: its solid is made anew, and the face that was picked is no more');
  await on(tab, () => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(() => r(true)))));
  check((await on(tab, panel)) === 'North wall|Wall|EI 30|0.18 W/m²K', 'about: the wall itself stays picked, and its window open');
  await on(tab, type, 'Depth', '0');
  await until(tab, () => document.querySelector('#properties [role=alert]')?.textContent ?? '', (t) => t.includes('above zero'), 'about: no depth is refused, with the reason');
  check((await on(tab, depth)) === 3000, 'about: and changes nothing');
  await on(tab, send, { do: 'undo' });
  await until(tab, depth, (n) => n === 2700, 'about: one undo takes it back');

  // Two posts of one record: one of them gets a number and a material of its own, and stands on the level under its foot.
  const row = (id, args) => window.pad.send({ do: 'row', id, sheet: window.pad.pad.chrome().sheet, args });
  await on(tab, row, 'level', { name: 'First', level: 2700 });
  await on(tab, row, 'extrude', { outline: wall, depth: 300, holes: [], name: 'Post', origins: [[0, 0, 0], [0, 0, 2700]] });
  await until(tab, () => window.pad.solids.rows.length, (n) => n === 2, 'about: the posts stand');
  await on(tab, () => {
    const post = window.pad.solids.rows.find((r) => r.name === 'Post');
    window.pad.send({ do: 'part', part: post.id, place: 1 });
  });
  await until(tab, panel, (t) => t === 'Post', 'about: another part, of which nothing is said');
  await on(tab, () => [...document.querySelectorAll('#properties button')].find((b) => b.textContent === 'This one').click());
  await on(tab, type, 'Number', 'P-02');
  await until(tab, panel, (t) => t === 'P-02', 'about: one place has a number');
  const usual = () => [...document.querySelectorAll('#properties label.field')].find((l) => l.firstChild.textContent === 'Level').querySelector('input').value;
  await until(tab, usual, (t) => t === 'By its foot: First', 'about: its foot tells its level');
  const kept = () => JSON.stringify(JSON.parse(window.pad.pad.book()).parts[1].places.map((p) => p.number ?? null));
  await until(tab, kept, (t) => t === '[null,"P-02"]', 'about: the book has it of that one alone');
  if (process.env.SHOT_ONE) (await import('node:fs')).writeFileSync(process.env.SHOT_ONE, Buffer.from(await tab.shot(), 'base64'));

  await on(tab, send, { do: 'mode', mode: 'design' });
  await until(tab, panel, (t) => t === null, 'about: the drawing has no such panel');
} finally {
  await close();
}
