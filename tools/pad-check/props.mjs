// The properties window on a drawing (G6b): its key comes over the AI window's with a choice, one press opens it, and what
// it sets goes to all that is chosen as one step.

import { writeFileSync } from 'node:fs';
import { check } from './common.mjs';
import { on, ready, served, until, wait } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
/** The look of each thing drawn: all that Match gives and the window sets. */
const looks = () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Ground floor').items
  .filter((i) => !i.meta.deleted).map(({ medium, size, dash, colour, layer, own }) => JSON.stringify({ medium, size, dash, colour, layer, own }));
/** Each row as it reads: its label and what it says, a pressed key by its title. */
const rows = () => {
  const el = document.getElementById('properties');
  if (!el.checkVisibility()) return null;
  const say = (row) => {
    const f = row.querySelector('input,select,output');
    if (f) return f.matches('select') ? f.selectedOptions[0].textContent : f.value || f.placeholder;
    return row.querySelector('[aria-pressed=true]')?.title ?? '…';
  };
  const list = [...el.querySelectorAll('.field, .row:not(.actions)')].map((r) => `${r.querySelector('span').textContent}: ${say(r)}`);
  return [el.querySelector('.f-head span').textContent, ...list].join(' | ');
};
const box = (id) => {
  const { left, top, right, bottom } = document.getElementById(id).getBoundingClientRect();
  return { left, top, right, bottom };
};
/** Takes a value from the list of a row, as a press on it does. */
const pressed = (label, text) => {
  document.querySelector(`#properties input[aria-label="${label}"]`).focus();
  [...document.querySelectorAll('#properties .list li')].find((li) => li.textContent === text).click();
};
const shot = async (tab, name) => {
  if (!process.env[name]) return;
  await until(tab, () => document.getElementById('properties').getAnimations({ subtree: true }).length, (n) => n === 0, 'props: it comes to rest for its picture');
  writeFileSync(process.env[name], Buffer.from(await tab.shot(), 'base64'));
};

try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Ground floor' });
  await on(tab, send, { do: 'mode', mode: 'design' });
  await on(tab, call, 'line', { refs: [[0, 0], [3000, 0]] });
  await on(tab, call, 'line', { refs: [[0, 1000], [3000, 1000]] });
  await on(tab, send, { do: 'pick', tool: 'select' });
  await on(tab, send, { do: 'run', id: 'zoom_fit' });
  await until(tab, () => document.getElementById('props-key').disabled, (is) => is, 'props: its key is grey while nothing is chosen');

  const at = await on(tab, () => {
    const { a, b, c, d, e, f } = new DOMMatrix(window.pad.pad.view());
    return [[1500, 0], [1500, 1000]].map(([x, y]) => [a * x + c * y + e, b * x + d * y + f]);
  });
  await tab.click(...at[0]);
  await until(tab, () => document.getElementById('props-key').disabled, (off) => off === false, 'props: the key comes with a choice');
  check((await on(tab, rows)) === null, 'props: the window waits for its key');
  const [key, ai] = [await on(tab, box, 'props-key'), await on(tab, box, 'ai-key')];
  check(key.bottom < ai.top && Math.abs(key.left - ai.left) < 1, `props: its key stands over the AI window's: ${JSON.stringify([key, ai])}`);
  await tab.click((key.left + key.right) / 2, (key.top + key.bottom) / 2);
  await until(tab, rows, (t) => /^1 line \| Layer: No layer \| Colour: [^|…]+ \| Line: Solid \| Thickness: 0\.\d+ \| Length: 3000 \| Points: As the view$/.test(t), 'props: one line, told');
  await shot(tab, 'SHOT');
  // Whether it shows its points: the window says it of this line, the menu of the view of all that is picked there (V442).
  const points = () => window.pad.pad.chrome().points;
  await on(tab, pressed, 'Points', 'Never');
  await until(tab, points, (p) => p.picked === 'never' && p.drawing, 'props: this line shows none, its view still does');
  await on(tab, pressed, 'Points', 'As the view');
  await until(tab, points, (p) => p.picked === 'view', 'props: and is as its view again');
  await on(tab, () => document.querySelector('.view-key').click());
  const inMenu = () => document.querySelector('#views [aria-label=Picked] button')?.ariaPressed;
  await until(tab, inMenu, (is) => is === 'true', 'props: the menu of the view says that it shows points');
  await shot(tab, 'SHOT_MENU');
  for (const is of ['false', 'true']) {
    await on(tab, () => document.querySelector('#views [aria-label=Picked] button').click());
    await until(tab, inMenu, (now) => now === is, `props: a press there turns it to ${is}`);
  }
  await tab.key('Escape');
  await until(tab, rows, (t) => t?.startsWith('1 line'), 'props: the line stays picked');

  // The thickness is typed, or taken from the list that typing shortens.
  const enter = () => document.querySelector('#properties input[aria-label=Thickness]').focus();
  const offered = () => [...document.querySelectorAll('#properties .list li')].map((li) => li.textContent).join();
  await on(tab, enter);
  await until(tab, offered, (t) => t.startsWith('0.09,0.13,0.18,0.25,0.30') && t.endsWith('2.00'), 'props: what there is to choose from');
  await shot(tab, 'SHOT_LIST');
  await tab.type('0.7');
  await until(tab, offered, (t) => t === '0.70', 'props: typing shortens the list');
  await tab.key('ArrowDown');
  await tab.key('Enter');
  await until(tab, rows, (t) => t.includes('Thickness: 0.70'), 'props: the arrows and Enter take one');
  check((await on(tab, offered)) === '', 'props: and the list is gone');
  await on(tab, enter);
  await tab.type('0,42');
  await tab.key('Enter');
  await until(tab, rows, (t) => t.includes('Thickness: 0.42'), 'props: any other is typed');
  await on(tab, enter);
  await tab.type('9');
  await tab.key('Enter');
  const why = () => document.querySelector('#properties .wrong + [role=alert]')?.textContent;
  await until(tab, why, (t) => t?.includes('0.07 mm to 2.11 mm'), 'props: one that no pen draws is refused, with why');
  await on(tab, enter);
  await until(tab, offered, (t) => t.includes('0.35'), 'props: the list is there again');
  await wait(300); // it slides open
  await shot(tab, 'SHOT_AGAIN');
  await tab.click(...(await on(tab, () => {
    const r = [...document.querySelectorAll('#properties .list li')].find((li) => li.textContent === '0.35').getBoundingClientRect();
    return [r.x + r.width / 2, r.y + r.height / 2];
  })));
  await until(tab, rows, (t) => t.includes('Thickness: 0.35'), 'props: a press takes one');
  // Names shorten their list too, whatever their case, and Enter takes the only one left (DS5).
  const into = async (label, text) => {
    await on(tab, (label) => document.querySelector(`#properties input[aria-label="${label}"]`).focus(), label);
    await tab.type(text);
  };
  await into('Colour', 'tea');
  await until(tab, offered, (t) => t === 'Teal', 'props: a colour is found by its name');
  await tab.key('Enter');
  await until(tab, rows, (t) => t.includes('Colour: Teal'), 'props: Enter takes the only one left');
  await into('Colour', '#A84A2C');
  await tab.key('Enter');
  await until(tab, rows, (t) => /Colour: #a84a2c/i.test(t), 'props: another colour is typed');
  await into('Colour', 'mud');
  await tab.key('Enter');
  await until(tab, why, (t) => t?.startsWith('Not a colour.'), 'props: one that is none is refused, with why');
  await into('Colour', 'e');
  await wait(300);
  await shot(tab, 'SHOT_COLOURS');
  await tab.key('Escape');
  await on(tab, pressed, 'Colour', 'Instrument’s own');
  await until(tab, rows, (t) => t.includes('Colour: Instrument’s own'), 'props: and its own again');
  check(await on(tab, () => Boolean([...document.querySelectorAll('#properties .field')].find((f) => f.textContent.startsWith('Length'))?.querySelector('svg'))), 'props: what follows from the rest has a lock');
  // A broken line's own lengths, in mm: tied, one takes the other along (V240).
  await on(tab, pressed, 'Line', 'Dashed');
  const lengths = () => [...document.querySelectorAll('#properties .lengths input[type=text]')].map((i) => i.value).join();
  const write = async (name, text) => {
    await on(tab, (name) => {
      const input = document.querySelector(`#properties input[aria-label="Length of a ${name}, mm"]`);
      input.focus();
      input.select();
    }, name);
    await tab.type(text);
    await tab.key('Enter');
  };
  await until(tab, lengths, (t) => t === '2.1,1.4', 'props: a dashed line tells how long its line and gap are');
  await write('line', '4,2');
  await until(tab, lengths, (t) => t === '4.2,2.8', 'props: tied, the gap grows with the line');
  await on(tab, () => document.querySelector('#properties .tie input').click());
  await write('gap', '1.4');
  await until(tab, lengths, (t) => t === '4.2,1.4', 'props: not tied, one changes alone');
  await shot(tab, 'SHOT_LENGTHS');
  await write('gap', '0.2');
  await until(tab, () => document.querySelector('#properties .wrong.lengths + [role=alert]')?.textContent, (t) => t?.includes('longer than the line is wide'), 'props: a gap that would close is refused, with why');
  await on(tab, pressed, 'Line', 'Solid');
  await until(tab, lengths, (t) => t === '', 'props: a solid line has none');
  // Both, by a window over them from the right.
  await on(tab, send, { do: 'cancel' });
  const both = () => tab.drag([at[1][0] + 50, at[1][1] - 40], [at[0][0] - 50, at[0][1] + 40]);
  await both();
  await until(tab, rows, (t) => t?.startsWith('2 lines') && t.includes('Thickness: Several') && t.includes('Length, all: 6000'), 'props: both, and what differs says so');
  const were = await on(tab, looks);
  await on(tab, pressed, 'Line', 'Dashed');
  await until(tab, rows, (t) => t.includes('Line: Dashed'), 'props: both are dashed');
  await shot(tab, 'SHOT_TWO');
  await on(tab, send, { do: 'undo' });
  await until(tab, looks, (now) => now.join() === were.join(), 'props: one undo takes both back');

  await both(); // undo lets the choice go
  // With the AI window open too, one stands over the other, and on a narrow screen as well.
  await on(tab, send, { do: 'ai', open: true });
  const apart = async (what) => {
    // The window is drawn a frame after it is asked for, and slides to its place.
    const two = () => [...['properties', 'agent'].map((id) => document.getElementById(id).getBoundingClientRect().toJSON()), innerHeight];
    await until(tab, two, ([top, low, page]) => low.height > 0 && top.bottom <= low.top && low.bottom <= page, `props: ${what}`);
  };
  await apart('it stands over the AI window');
  await shot(tab, 'SHOT_AI');
  await on(tab, send, { do: 'ai', open: false });
  await tab.size(390, 780);
  await until(tab, rows, (t) => t?.startsWith('2 lines'), 'props: on a narrow screen it is there');
  // Its width slides over from the wide one: it is measured where it comes to rest.
  await until(tab, () => document.getElementById('properties').getAnimations({ subtree: true }).length, (n) => n === 0, 'props: it comes to rest');
  const [narrow, line] = [await on(tab, box, 'properties'), await on(tab, box, 'line')];
  check(narrow.left >= 0 && narrow.right <= 390, `props: inside a narrow screen: ${JSON.stringify(narrow)}`);
  check(line.bottom === 0 || narrow.bottom <= line.top, `props: over the line: ${JSON.stringify([narrow, line])}`);
  await shot(tab, 'SHOT_NARROW');

  await tab.size(1200, 800);
  await on(tab, send, { do: 'cancel' });
  await until(tab, rows, (t) => t === null, 'props: with nothing chosen it goes');
  await tab.click(...at[0]);
  await until(tab, rows, (t) => t?.startsWith('1 line'), 'props: and comes back with the next choice');
  const two = await on(tab, looks);
  check(two[0] !== two[1], `props: before Match the two look different: ${two[0]}`);
  const cross = () => document.documentElement.style.getPropertyValue('--drawing').includes('crosshair');
  check(!(await on(tab, cross)), 'props: an arrow selects');
  await on(tab, () => [...document.querySelectorAll('#properties .actions button')].find((b) => b.textContent === 'Match').click());
  await tab.click(...at[1]);
  await until(tab, looks, ([a, b]) => a === b && b === two[1], 'props: Match takes the look of the next thing clicked');
  await until(tab, rows, (t) => t.startsWith('1 line'), 'props: and what was chosen stays chosen');

  // Of several kinds one is shown and changed alone, and the window goes on with it (DS5).
  await on(tab, send, { do: 'cancel' });
  await on(tab, send, { do: 'pick', tool: 'select' });
  await on(tab, call, 'circle', { center: [1500, 500], radius: 200 });
  await both();
  const kinds = () => [...document.querySelectorAll('#properties .kinds button')].map((b) => b.innerText.replace(/\s+/, ' ') + (b.ariaPressed === 'true' ? '*' : '')).join();
  await until(tab, kinds, (t) => t === 'All 3*,Lines 2,Circle 1', 'props: the kinds stand on top with how many there are');
  await shot(tab, 'SHOT_KINDS');
  await on(tab, () => [...document.querySelectorAll('#properties .kinds button')].at(-1).click());
  await until(tab, kinds, (t) => t === 'All 3,Lines 2,Circle 1*', 'props: one is pressed');
  await until(tab, rows, (t) => t.startsWith('1 of 3'), 'props: and told alone');
  await shot(tab, 'SHOT_KIND');
  const before = await on(tab, looks);
  await on(tab, pressed, 'Line', 'Dotted');
  await until(tab, looks, (now) => now.join() !== before.join(), 'props: a change goes to it');
  const changed = (await on(tab, looks)).map((look, i) => look !== before[i]);
  check(changed.join() === 'false,false,true', `props: and to nothing else: ${changed}`);
  check((await on(tab, kinds)) === 'All 3,Lines 2,Circle 1*', 'props: the same kind stays pressed');
  await on(tab, () => document.querySelector('#properties .kinds button').click());
  await until(tab, rows, (t) => t.startsWith('3 things'), 'props: All goes back');
  const waits = () => document.getElementById('properties').innerText.replace(/\s+/g, ' ').trim();
  const press = (text) => [...document.querySelectorAll('#properties .actions button')].find((b) => b.textContent === text).click();
  await on(tab, press, 'Match');
  await until(tab, waits, (t) => t.includes('Pick the thing to copy from. Layer, colour, line and thickness go to all 3.') && t.includes('Match Cancel'), 'props: Match in hand says what comes next');
  check(await on(tab, cross), 'props: and the pointer is the cross with its sign');
  await shot(tab, 'SHOT_MATCH');
  await on(tab, press, 'Cancel');
  await until(tab, waits, (t) => !t.includes('Pick'), 'props: Cancel lets go of it');
  await until(tab, rows, (t) => t.startsWith('3 things'), 'props: and not of what is chosen');

  // Wide, its rows stand in two columns; put somewhere by hand, it stays with nothing chosen and says so.
  const corner = await on(tab, box, 'properties');
  await tab.drag([corner.left + 2, corner.top + 60], [corner.left - 260, corner.top + 60]);
  const halves = () => [...document.querySelectorAll('#properties .half')].map((half) => half.getBoundingClientRect().left);
  await until(tab, halves, ([a, b]) => b > a + 100, 'props: wide, it has two columns');
  await shot(tab, 'SHOT_WIDE');
  const head = await on(tab, box, 'properties');
  await tab.drag([head.left + 200, head.top + 16], [head.left + 60, head.top - 60]);
  await on(tab, send, { do: 'cancel' });
  await until(tab, waits, (t) => t.includes('Nothing is selected. Pick a part to see it here.'), 'props: empty, it says so');
  check(!(await on(tab, () => document.getElementById('props-key').disabled)), 'props: its key can close it');
  await shot(tab, 'SHOT_EMPTY');
} finally {
  await close();
}
