// The command line in the page (V150): its key and window, real keys typed into it and beside it, and what it leaves alone.

import { writeFileSync } from 'node:fs';
import { check } from './common.mjs';
import { on, ready, served, until, wait } from './page.mjs';

const [ALT, CTRL] = [1, 2];
const { url, browser, close } = await served();
try {
  const tab = await browser.tab();
  const shot = async (name) => process.env.SHOT && writeFileSync(`${process.env.SHOT}-${name}.png`, Buffer.from(await tab.shot(), 'base64'));
  const type = async (text) => {
    for (const c of text) await tab.key(c);
  };
  const box = (q) => on(tab, (q) => {
    const r = document.querySelector(q).getBoundingClientRect();
    return { left: r.left, top: r.top, right: r.right, bottom: r.bottom, wide: r.width };
  }, q);
  const tool = () => window.pad.pad.chrome().tool;
  const last = () => document.querySelector('#line .log p:last-child')?.textContent ?? '';
  const field = () => document.querySelector('#line input').value;
  const open = () => document.getElementById('line').classList.contains('on');

  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  await until(tab, () => !document.getElementById('line-key').hidden, (s) => s, 'line: 2D has its key');
  const k = await box('#line-key');
  check(k.right === 1187 && k.bottom === 787, `line: the key is at the bottom right: ${JSON.stringify(k)}`);
  check(!(await on(tab, open)), 'line: it is closed at first');

  await tab.click((k.left + k.right) / 2, (k.top + k.bottom) / 2);
  await until(tab, open, (s) => s, 'line: its key opens it');
  check(await on(tab, () => document.activeElement === document.querySelector('#line input')), 'line: and one can type at once');

  // While letters are typed the commands they may become stand in the window; a press on one starts it.
  const offers = () => [...document.querySelectorAll('#line .options button')].map((b) => b.textContent);
  await type('spline');
  await until(tab, offers, (s) => s.includes('Smooth curve SPL'), 'line: an everyday word offers the command it means');
  await shot('offers');
  await tab.key('Escape');
  await until(tab, offers, (s) => !s.length, 'line: Esc clears the word and what it offered');
  await type('rec');
  // The whole list, for after the first letter it stands in two rows, and a press aimed at the upper one misses (2026-12-24).
  await until(tab, offers, (s) => s.join() === 'Rectangle REC', 'line: letters offer the commands that begin so');
  const first = await box('#line .options button');
  await tab.click((first.left + first.right) / 2, (first.top + first.bottom) / 2);
  await until(tab, tool, (s) => s === 'rectangle', 'line: a press on an offer starts it');
  check((await on(tab, field)) === '', 'line: and the letters are gone');
  await tab.key('Escape');
  await until(tab, tool, (s) => s === 'select', 'line: Esc puts it down');
  await tab.click((k.left + k.right) / 2, (k.top + k.bottom) / 2);
  await until(tab, open, (s) => !s, 'line: its key closes it');
  await tab.click((k.left + k.right) / 2, (k.top + k.bottom) / 2);
  await until(tab, open, (s) => s, 'line: and opens it');

  // Tab and the arrows go through the commands offered, and the line keeps the keyboard (V322). It threw one out of the word.
  const taken = () => document.querySelector('#line .options .taken')?.textContent;
  const here = () => document.activeElement === document.querySelector('#line input');
  await type('mo');
  await until(tab, taken, (s) => s === 'Move M', 'line: Enter would take Move');
  await tab.key('Tab');
  check((await on(tab, taken)) === 'Move edge EDG' && (await on(tab, here)) && (await on(tab, field)) === 'mo', 'line: Tab goes to the next one offered, and stays in the line');
  await tab.key('Tab');
  check((await on(tab, taken)) === 'Move M', 'line: and from the last to the first');
  await tab.key('ArrowDown');
  await tab.key('Enter');
  await until(tab, tool, (s) => s === 'move_edge', 'line: an arrow goes there too, and Enter takes it');
  await tab.key('Escape');
  await until(tab, tool, (s) => s === 'select', 'line: Esc puts it down again');

  // After a number Tab goes on to the second one: the angle of a length, the other side of a box.
  for (const [word, number, sign] of [['l ', '3m', '3m<'], ['rec ', '4m', '@4m,']]) {
    await type(word);
    await type('0,0 ');
    await type(number);
    await tab.key('Tab');
    check((await on(tab, field)) === sign, `line: Tab after ${number} of ${word}: ${await on(tab, field)}`);
    for (let i = 0; i < 3; i++) await tab.key('Escape');
    await until(tab, tool, (s) => s === 'select', 'line: and Esc leaves it');
  }

  // Several lines pasted are typed one after the other: an empty one is Enter alone, and two columns of a table are places.
  const items = () => JSON.parse(window.pad.pad.book()).sheets.reduce((n, s) => n + s.items.length, 0);
  const paste = (text) => {
    const [at, data] = [document.querySelector('#line input'), new DataTransfer()];
    data.setData('text', text);
    at.dispatchEvent(new ClipboardEvent('paste', { clipboardData: data, bubbles: true, cancelable: true }));
    return window.pad.pad.chrome().tool;
  };
  const none = await on(tab, items);
  const ended = await on(tab, paste, 'polyline\r\n0,0\r\n3m,0\r\n3000\t2000\r\n\r\ncircle 1000,1000 30cm\n\n');
  const said = await on(tab, () => window.pad.pad.chrome().line.said.filter((l) => l.typed).slice(-7).map((l) => l.text).join(' '));
  check(ended === 'select' && (await on(tab, items)) === none + 2, `line: a polyline and a circle are pasted: ${ended}, ${none} then ${await on(tab, items)}`);
  check(said === 'polyline 0,0 3m,0 3000,2000 circle 1000,1000 30cm', `line: and stand in the log as typed: ${said}`);
  for (let i = 0; i < 9 && (await on(tab, items)) > none; i++) await on(tab, () => window.pad.send({ do: 'undo' }));

  // The window answers a key at once: it is where it stays in the next picture, and does not roll out and back at each letter.
  await on(tab, () => {
    const el = document.getElementById('line');
    let [was, since] = [el.offsetHeight, 0];
    window.moved = [];
    window.addEventListener('keydown', () => { since = performance.now(); }, true);
    const look = () => {
      if (el.offsetHeight !== was) window.moved.push([Math.round(performance.now() - since), (was = el.offsetHeight)]);
      window.looking = requestAnimationFrame(look);
    };
    look();
  });
  for (const c of 'line') {
    await tab.key(c);
    await wait(120);
  }
  const moved = await on(tab, () => (cancelAnimationFrame(window.looking), window.moved));
  check(moved.length <= 2 && moved.every(([, high], i) => !i || high > moved[i - 1][1]), `line: four letters move its window: ${JSON.stringify(moved)}`);
  await tab.key('Escape');

  // Shut, it opens for a number typed for the command in hand, and goes with that command.
  await tab.click((k.left + k.right) / 2, (k.top + k.bottom) / 2);
  await until(tab, open, (s) => !s, 'line: shut again');
  await on(tab, () => document.activeElement.blur());
  await on(tab, () => window.pad.send({ do: 'run', id: 'rectangle' }));
  await until(tab, () => !!window.pad.chrome.line.lends, (s) => s, 'line: the command in hand waits for a number');
  await type('@4');
  await until(tab, field, (s) => s === '@4', 'line: a number typed on the sheet opens it for the command in hand');
  await tab.key('Escape');
  await tab.key('Escape');
  await until(tab, open, (s) => !s, 'line: and it goes with the command');
  await tab.click((k.left + k.right) / 2, (k.top + k.bottom) / 2);
  await until(tab, open, (s) => s, 'line: its key opens it still');

  // By its short name and the space bar; then the hand draws, and Enter on the sheet ends it and starts it again.
  await type('l ');
  await until(tab, tool, (s) => s === 'line', 'line: a short name and a space start the command');
  check((await on(tab, field)) === '', 'line: the field is empty again');
  await tab.click(500, 300);
  await wait(500); // each a tap of its own
  await tab.click(800, 300);
  await wait(500);
  check(await on(tab, open), 'line: a press on the sheet leaves it open');
  await shot('drawing');
  await tab.key('Enter');
  await until(tab, tool, (s) => s === 'select', 'line: Enter ends the command');
  check(await on(tab, () => window.pad.pad.chrome().can_undo), 'line: what the hand drew is kept');
  await tab.key('Enter');
  await until(tab, tool, (s) => s === 'line', 'line: and starts it again');
  await tab.key('Enter');
  await until(tab, tool, (s) => s === 'select', 'line: and ends it');

  // Letters typed on the sheet go to the line; Esc clears a word before it means anything else.
  await tab.click(600, 600);
  await wait(500);
  await type('ci');
  await until(tab, field, (s) => s === 'ci', 'line: letters typed on the sheet go to it');
  await tab.key('Escape');
  await until(tab, field, (s) => s === '', 'line: Esc clears the word');
  await type('circel');
  await tab.key('Enter');
  await until(tab, last, (s) => s.startsWith('No command “circel”') && s.includes('Circle'), 'line: a wrong word says what is near');
  check((await on(tab, tool)) === 'select', 'line: and starts nothing');
  await shot('wrong');
  await tab.key('z', CTRL);
  await until(tab, () => window.pad.pad.chrome().can_undo, (s) => !s, 'line: undo works from the empty field');

  // Backspace, held to clear a word, stops there: what is selected stays.
  await type('l ');
  await until(tab, tool, (s) => s === 'line', 'line: the command starts');
  for (const x of [500, 800]) {
    await tab.click(x, 300);
    await wait(500);
  }
  await tab.key('Enter');
  await until(tab, tool, (s) => s === 'select', 'line: the command ends');
  await tab.click(650, 300);
  await until(tab, () => window.pad.pad.chrome().status.selected, (n) => n === 1, 'line: one is selected');
  await type('xy');
  for (let i = 0; i < 4; i++) await tab.key('Backspace');
  check((await on(tab, () => window.pad.pad.chrome().status.selected)) === 1, 'line: Backspace in the field deletes no item');
  await tab.key('Delete');
  await until(tab, () => window.pad.pad.chrome().status.selected, (n) => n === 0, 'line: Delete with nothing typed does');

  // Folded by the press on the sheet; its sign keeps it open.
  const frame = () => document.querySelector('#line').className;
  await until(tab, frame, (c) => !/open/.test(c), 'line: a press on the sheet folds it to its line');
  await tab.click(...(await on(tab, () => { const r = document.querySelector('#line .f-sign').getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })));
  await until(tab, frame, (c) => /open kept/.test(c), 'line: a press on its name keeps it open');

  // With a tool in hand the window says what it wants and what can be set of it: by its letters, a number, a press or Tab.
  const wants = () => document.querySelector('#line .wants').textContent;
  const chosen = () => document.querySelector('#line .options [aria-pressed=true]')?.textContent;
  const radius = () => [...document.querySelectorAll('#line .options button')].find((b) => b.textContent.startsWith('Radius'))?.textContent;
  const prompt = () => document.querySelector('#line .now').textContent;
  const option = (name) => {
    const r = [...document.querySelectorAll('#line .options button')].find((b) => b.textContent.startsWith(name)).getBoundingClientRect();
    return [r.x + r.width / 2, r.y + r.height / 2];
  };
  await type('ci ');
  await until(tab, wants, (s) => s === 'Pick a centre, then a point on the circle', 'line: it says what the circle wants');
  check((await on(tab, chosen)) === 'Centre and radius', 'line: and which way it goes');
  check((await on(tab, () => document.querySelector('#line .options u').textContent)) === 'C', 'line: the letter that is enough is underlined');
  check(!(await on(tab, () => document.getElementById('hint').classList.contains('on'))), 'line: it is not said twice');
  const letters = () => {
    const [u, b] = [document.querySelector('#line .options u'), document.querySelector('#line .options button')].map((e) => e.getBoundingClientRect());
    const rest = document.createRange();
    rest.selectNodeContents(document.querySelector('#line .options u').nextSibling);
    return [rest.getBoundingClientRect().left - u.right, b.height];
  };
  const [gap] = await on(tab, letters);
  check(Math.abs(gap) < 1, `line: the underlined letter stands in its word: ${gap}`);
  await shot('options');
  await type('d ');
  await until(tab, chosen, (s) => s === 'Diameter', 'line: a letter sets it');
  await until(tab, wants, (s) => s === 'Pick both ends of a diameter', 'line: and the words follow');
  await tab.click(...(await on(tab, option, 'Two tangents')));
  await until(tab, chosen, (s) => s === 'Two tangents and radius', 'line: a press sets it');
  await type('r20 ');
  await until(tab, radius, (s) => s === 'Radius 20 mm', 'line: a letter with a number sets the number');
  await shot('number');
  await tab.click(...(await on(tab, option, 'Radius')));
  await until(tab, prompt, (s) => s === 'Radius', 'line: a press on the number asks for it');
  await type('35 ');
  await until(tab, radius, (s) => s === 'Radius 35 mm', 'line: and takes it');
  await tab.key('Tab');
  await until(tab, chosen, (s) => s === 'All three tangents', 'line: Tab goes to the next way');
  await tab.key('Escape');
  await until(tab, tool, (s) => s === 'select', 'line: Esc puts the tool down');
  await until(tab, () => document.querySelectorAll('#line .options button').length, (n) => n === 0, 'line: and its options go');
  await type('ci ');
  await until(tab, chosen, (s) => s === 'All three tangents', 'line: it starts as it was left');
  await type('c ');
  await until(tab, chosen, (s) => s === 'Centre and radius', 'line: the same letter is now its way');
  await tab.key('Escape');
  await until(tab, tool, (s) => s === 'select', 'line: Esc puts it down');

  // Places and lengths, typed with the space bar; the empty field says how. The hand and the line take turns in one line.
  const hint = () => document.querySelector('#line input').placeholder;
  const spans = () => {
    const drawn = JSON.parse(window.pad.pad.book()).sheets.flatMap((s) => s.items).at(-1).body;
    return [drawn.start, ...drawn.spans.map((s) => s.to)];
  };
  await until(tab, hint, (s) => s === 'Enter repeats Circle', 'line: at rest it says what Enter starts again');
  await type('pl ');
  await until(tab, hint, (s) => s === 'Length, or a coordinate', 'line: a command that starts takes a place or a length');
  await type('500, 200 ');
  await until(tab, hint, (s) => s === 'Length, @500,200 or 3000<45', 'line: then a length too');
  await shot('places');
  await type('@300,0 ');
  await type('100<90 ');
  await type('@');
  await tab.key('Enter');
  await until(tab, last, (s) => s === 'Polyline: that is the place it is at', 'line: the last place again is told');
  await type('sideways ');
  await until(tab, last, (s) => s.startsWith('No command “sideways”'), 'line: a wrong word leaves the line in progress');
  await type('500,200 ');
  const made = await until(tab, spans, (s) => s.length === 4, 'line: typing its first place closes it');
  check(JSON.stringify(made) === '[[500,200],[800,200],[800,300],[500,200]]', `line: it is what was typed: ${JSON.stringify(made)}`);
  await tab.click(500, 300);
  await wait(500);
  await tab.mouse('mouseMoved', 800, 300);
  await type('250 ');
  await tab.key('Enter');
  const [from, to] = await until(tab, spans, (s) => s.length === 2, 'line: a length after a click goes to the pointer');
  check(to[0] === from[0] + 250 && to[1] === from[1], `line: as far as was typed: ${JSON.stringify([from, to])}`);
  // Many keyboards type @ with Alt: the sheet hands it on as any character.
  await on(tab, () => document.activeElement.blur());
  await tab.key('@', ALT);
  check(await on(tab, () => document.activeElement === document.querySelector('#line input')), 'line: @ typed with Alt goes to it');
  await tab.key('Escape');
  await until(tab, tool, (s) => s === 'select', 'line: Esc puts it down');

  // As a terminal (V191): the arrows bring back what was typed, to be changed, and then what was being typed.
  const zoom = () => window.pad.pad.chrome().zoom;
  await type('ha');
  for (const [key, text] of [['ArrowUp', '250'], ['ArrowUp', '500,200'], ['ArrowDown', '250'], ['ArrowDown', 'ha'], ['ArrowDown', 'ha']]) {
    await tab.key(key);
    await until(tab, field, (s) => s === text, `line: ${key} brings ${text}`);
  }
  await tab.key('Escape');
  // An empty Enter does the last command again, one that is done at once too.
  let was = await on(tab, zoom);
  await type('zoomin');
  for (const what of ['a command done at once', 'and an empty Enter does it again']) {
    await tab.key('Enter');
    const now = await until(tab, zoom, (n) => n > was, `line: ${what}`);
    was = now;
  }
  await tab.key('ArrowUp');
  await tab.key('Backspace');
  await tab.key('Backspace');
  await type('out ');
  await until(tab, zoom, (n) => n < was, 'line: a line brought back is changed and sent');
  // The log keeps more than the pad tells at a time, and stays where it is read while the drawing goes on.
  const log_ = () => {
    const el = document.querySelector('#line .log');
    return { lines: el.childElementCount, top: Math.round(el.scrollTop), left: Math.round(el.scrollHeight - el.scrollTop - el.clientHeight) };
  };
  for (let i = 0; i < 4; i++) {
    await on(tab, (i) => { for (let k = 0; k < 20; k++) window.pad.send({ do: 'typed', text: `qq${i}x${k}` }); }, i);
    await until(tab, last, (s) => s === `No command “qq${i}x19”.`, 'line: each is answered');
  }
  const long = await until(tab, log_, (l) => l.left < 4, 'line: it shows its last line');
  check(long.lines > 160, `line: a long log is kept: ${JSON.stringify(long)}`);
  await tab.key('PageUp');
  const read = await until(tab, log_, (l) => l.left > 20, 'line: a page key turns it back');
  await tab.click(600, 420);
  await on(tab, () => window.pad.send({ do: 'typed', text: 'qqq' }));
  await until(tab, last, (s) => s === 'No command “qqq”.', 'line: something new is said');
  check((await on(tab, log_)).top === read.top, `line: what is read stays in sight: ${JSON.stringify([read, await on(tab, log_)])}`);
  await type('fit ');
  await until(tab, log_, (l) => l.left < 4, 'line: a line typed shows the end again');
  await tab.key('Escape');

  // In 3D the zoom is the view's own, which the page runs.
  await on(tab, () => window.pad.send({ do: 'mode', mode: '3d' }));
  // Drawn once, that is: its first picture sets the view, so a zoom before it is lost.
  await until(tab, () => (window.pad.solids.stale ? 0 : (window.pad.solids.stands()?.height ?? 0)), (n) => n > 0, 'line: 3D is open');
  const before = await on(tab, () => window.pad.solids.stands().height);
  await type('zoomin ');
  await until(tab, () => window.pad.solids.stands().height, (n) => n < before, 'line: 3D comes closer');
  await shot('solid');
  const turn = () => window.pad.solids.stands().turn;
  const stood = await on(tab, turn);
  await type('orbit ');
  await until(tab, () => window.pad.pad.chrome().line.asks, (s) => s === 'Orbit', 'line: Orbit asks how far');
  await type('30 ');
  await until(tab, turn, (n) => Math.abs((stood - n + 360) % 360 - 30) < 1e-9, 'line: and turns the solids by it');
  // Sizes alone make a solid, one by one with Enter, in 3D and in 2D (V398).
  const solids = () => JSON.parse(window.pad.pad.book()).parts?.length ?? 0;
  const wanted = () => window.pad.pad.chrome().talk.wants;
  for (const mode of ['3d', 'design']) {
    await on(tab, (mode) => window.pad.send({ do: 'mode', mode }), mode);
    const count = await on(tab, solids);
    await type('box');
    await tab.key('Enter');
    await until(tab, tool, (s) => s === 'box', `line: Box is in hand in ${mode}`);
    for (const [size, next] of [['3000', 'Pick the opposite corner'], ['2000', 'Type the height'], ['900', 'Pick a corner of the box']]) {
      await type(size);
      await tab.key('Enter');
      await until(tab, wanted, (s) => s.startsWith(next), `line: after ${size} in ${mode} it says what comes next`);
    }
    await until(tab, solids, (n) => n === count + 1, `line: three sizes make a box in ${mode}`);
    await shot(`box-${mode}`);
    await tab.key('Enter');
    await until(tab, tool, (s) => s === 'select', 'line: Enter puts it down');
    await on(tab, () => window.pad.send({ do: 'undo' }));
  }
  // A page by its name; it opens, and the drawing with it.
  await on(tab, () => window.pad.send({ do: 'mode', mode: 'design' }));
  await type('newsheet ');
  const named = () => { const c = window.pad.pad.chrome(); return c.sheets.find((s) => s.id === c.sheet).name; };
  await until(tab, named, (s) => /^Sheet \d+$/.test(s), 'line: New sheet makes one');
  await on(tab, () => window.pad.send({ do: 'undo' }));

  // It is there at the next visit; closed, one key acts at once again.
  await tab.open(url());
  await ready(tab);
  await until(tab, open, (s) => s, 'line: it is as it was left');
  await tab.click(600, 420);
  await tab.key('ArrowUp');
  await until(tab, field, (s) => s === 'newsheet', 'line: and knows what was typed before, also from the sheet');
  await tab.key('Escape');
  const short = () => window.pad.pad.chrome().keys.filter((b) => b.chord.length === 1).length;
  await on(tab, () => window.pad.send({ do: 'mode', mode: 'design' }));
  check((await on(tab, short)) === 0, 'line: while it is open no single letter is a key');
  await tab.click((k.left + k.right) / 2, (k.top + k.bottom) / 2);
  await until(tab, open, (s) => !s, 'line: its key closes it');
  check((await on(tab, short)) > 0, 'line: and the keys are back');

  // A phone: beside its key, under the other keys, inside the window. Sketch has it folded until its key is pressed (V273).
  await tab.size(390, 844);
  await tab.open(url());
  await ready(tab);
  await on(tab, () => window.pad.send({ do: 'mode', mode: 'sketch' }));
  await until(tab, open, (s) => !s, 'line: in Sketch it is closed');
  check(await on(tab, () => document.getElementById('line-key').checkVisibility()), 'line: and has its key');
  await on(tab, () => window.pad.send({ do: 'line', open: true }));
  await until(tab, open, (s) => s, 'line: Sketch opens it');
  await wait(1500);
  const [w, key, rail] = [await box('#line'), await box('#line-key'), await box('#foot')];
  check(w.right <= key.left && w.bottom === key.bottom && w.left === 10 && w.wide > 280 && (w.bottom - w.top > 44 || rail.bottom <= w.top), `line: it fits a phone: ${JSON.stringify([w, key, rail])}`);
  await shot('phone');
  await on(tab, () => window.pad.send({ do: 'mode', mode: 'design' }));
  await on(tab, () => window.pad.send({ do: 'line', open: true }));
  await until(tab, open, (s) => s, 'line: 2D opens it on a phone');
  await on(tab, () => window.pad.send({ do: 'pick', tool: 'circle' }));
  await on(tab, () => window.pad.send({ do: 'typed', text: 'two tangents' }));
  await until(tab, chosen, (s) => s === 'Two tangents and radius', 'line: a phone has the options too');
  await wait(400); // it grows
  const parts = () => ['#line', '#line .log', '#line .wants', '#line .options', '#line .f-foot'].map((q) => {
    const r = document.querySelector(q).getBoundingClientRect();
    return [Math.round(r.top), Math.round(r.bottom)];
  });
  const [all, log, ...rest] = await on(tab, parts);
  check(rest.every(([top, bottom]) => top >= all[0] && bottom <= all[1]) && log[1] - log[0] >= 18, `line: with much to say it grows, and keeps the last answer in sight: ${JSON.stringify([all, log, rest])}`);
  await shot('phone-options');
} finally {
  await close();
}
