// The keys that fit what is chosen (T7, V246): the wheel opens them where it was pressed, in 2D and in 3D, two fingers
// on glass do too, and the space bar takes the last command again.

import { writeFileSync } from 'node:fs';
import { check } from './common.mjs';
import { hands, on, ready, rested, served, solid, until, wait } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
/** The window as it reads, a row by a row; null while it is away. */
const reads = () => {
  const el = document.getElementById('fits');
  if (!el.checkVisibility()) return null;
  return [el.querySelector('.title').textContent, ...[...el.querySelectorAll('.word:not(:disabled)')].map((b) => b.ariaLabel), ...[...el.querySelectorAll('.fit')].map((b) => [...b.querySelectorAll('span,kbd')].map((x) => x.textContent).join(' ')), ...[...el.querySelectorAll('.own .tile')].map((b) => b.title)].join(', ');
};
const tool = () => window.pad.pad.chrome().tool;
const chosen = () => window.pad.pad.chrome().status.selected;
const things = () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Second floor').items.filter((i) => !i.meta.deleted).length;
const last = () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Second floor').items.at(-1).meta.id;
const place = (at) => {
  const [a, b, c, d, e, f] = window.pad.pad.view();
  const { left, top } = document.getElementById('pad').getBoundingClientRect();
  return [left + a * at[0] + c * at[1] + e, top + b * at[0] + d * at[1] + f];
};
const row = (id) => {
  const r = document.querySelector(`#fits [data-run="${id}"]`).getBoundingClientRect();
  return [r.left + r.width / 2, r.top + r.height / 2];
};

try {
  const tab = await browser.tab();
  const shot = async (name) => process.env[name] && writeFileSync(process.env[name], Buffer.from(await tab.shot(), 'base64'));
  const press = async ([x, y], button, buttons, modifiers = 0) => {
    await tab.mouse('mouseMoved', x, y);
    await tab.mouse('mousePressed', x, y, { button, buttons, modifiers, clickCount: 1 });
    await tab.mouse('mouseReleased', x, y, { button, modifiers, clickCount: 1 });
  };
  const right = (at) => press(at, 'right', 2);
  const wheel = (at) => press(at, 'middle', 4);
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Second floor' });
  await hands(tab, 'design');
  await on(tab, call, 'line', { refs: [[0, 0], [0, 2000]] });
  await on(tab, call, 'line', { refs: [[0, 2000], [3000, 2000]] });
  await on(tab, call, 'line', { refs: [[4000, 0], [4000, 2000]] });
  await on(tab, send, { do: 'pick', tool: 'move' });
  await on(tab, send, { do: 'cancel' });
  await on(tab, send, { do: 'pick', tool: 'select' });
  await on(tab, send, { do: 'run', id: 'zoom_fit' });
  // `free` is left of all of it, as the window opens to the right of where it was asked for and would lie over it.
  const [up, over, apart, free] = [await on(tab, place, [0, 1000]), await on(tab, place, [1500, 2000]), await on(tab, place, [4000, 1000]), await on(tab, place, [-800, 2900])];

  // Pressed twice between two pictures of a busy page, the wheel shows all and its window stays away.
  await on(tab, () => {
    const sheet = document.body.appendChild(document.createElement('canvas')); // like a drawing, with no other listener
    for (const detail of [1, 2]) {
      sheet.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, pointerType: 'mouse', button: 1, buttons: 4 }));
      sheet.dispatchEvent(new PointerEvent('auxclick', { bubbles: true, pointerType: 'mouse', button: 1, detail }));
    }
    sheet.remove();
  });
  check((await on(tab, () => window.pad.pad.chrome().fits ?? null)) === null, 'fits: the wheel pressed twice at once opens no window');

  // With nothing chosen a right click is the last command again, over a thing as well (V418); the next one leaves it.
  for (const at of [free, up]) {
    await right(at);
    await until(tab, tool, (t) => t === 'move', 'fits: a right click takes the last command');
    check((await on(tab, reads)) === null && (await on(tab, chosen)) === 0, 'fits: with no window, and nothing chosen');
    await right(at);
    await until(tab, tool, (t) => t === 'select', 'fits: and the next one leaves it');
  }
  // With something chosen it takes it on that, beside it and over it, and opens no window (V438).
  for (const at of [free, over, up]) {
    await press(over, 'left', 1);
    await until(tab, chosen, (n) => n === 1, 'fits: one is chosen');
    await right(at);
    await until(tab, tool, (t) => t === 'move', 'fits: with something chosen a right click takes the last command');
    check((await on(tab, reads)) === null && (await on(tab, chosen)) === 1, 'fits: on what is chosen, with no window');
    await tab.key('Escape');
    await tab.key('Escape');
  }
  await press(up, 'left', 1);
  await wheel(up);
  await until(tab, reads, (t) => t?.startsWith('1 chosen') && t.includes('Move Space'), 'fits: the wheel has the keys for what is chosen, the last command on top');
  await press(free, 'left', 1);
  await until(tab, reads, (t) => t === null, 'fits: a press beside them puts them away');
  await wait(400);
  check((await on(tab, chosen)) === 1, 'fits: and does nothing more');

  // All three lie on one layer: from the one that is chosen the key takes all of them.
  await wheel(up);
  await until(tab, reads, Boolean, 'fits: they come for the one');
  await tab.click(...(await on(tab, row, 'same_type')));
  await until(tab, chosen, (n) => n === 3, 'fits: all of the same type are chosen by one key');
  await press(up, 'left', 1);
  await until(tab, chosen, (n) => n === 1, 'fits: one again');
  await press(over, 'left', 1, 8);
  await until(tab, chosen, (n) => n === 2, 'fits: two are chosen');
  await press(apart, 'left', 1, 8);
  await until(tab, chosen, (n) => n === 3, 'fits: all three are chosen');
  await wheel(free);
  await until(tab, reads, (t) => t?.startsWith('3 chosen') && t.includes('Group') && t.includes('Delete') && !t.includes('Ungroup'), 'fits: beside everything the choice stays');
  await shot('SHOT');
  // What hides and locks is on top of all, four keys wide; what chooses all alike is over the foot; beside Change stand the windows (V621).
  const laid = await on(tab, () => {
    const el = document.getElementById('fits');
    const at = (css) => [...el.querySelectorAll(css)].map((b) => b.getBoundingClientRect());
    const ids = (css) => [...el.querySelectorAll(css)].map((b) => b.dataset.run ?? b.dataset.own).join(' ');
    const [top, last, same, foot] = ['.top button', '.fit', '[aria-label=Same] button', '.own button'].map(at);
    const row = (all) => all.every((r) => Math.abs(r.top + r.height / 2 - all[0].top - all[0].height / 2) < 1);
    return {
      ids: [ids('.top button'), ids('[aria-label=Same] button'), ids('.own button')],
      rows: row(top.slice(0, 4)) && row(top.slice(4)) && top[0].left === top[4].left && row(same) && row(foot),
      order: top.at(-1).bottom <= last[0].top && last.at(-1).bottom <= same[0].top && same[0].bottom <= foot[0].top,
      inside: [...top, ...same, ...foot].every((r) => r.right <= el.getBoundingClientRect().right - 4 && r.width >= 28),
      cut: [...el.querySelectorAll('.word')].filter((b) => b.scrollWidth > b.clientWidth).map((b) => b.textContent),
      high: Math.round(el.getBoundingClientRect().height),
    };
  });
  const [first, alike, foot] = laid.ids;
  check(first === 'hide swap_hidden lock swap_locked hide_others show_all lock_others unlock_all', `fits: what hides and locks on top: ${first}`);
  check(alike === 'same_layer same_type same_material' && foot === 'choose delete properties change', `fits: what chooses all alike, and the foot: ${alike}; ${foot}`);
  check(laid.rows && laid.order && laid.inside && !laid.cut.length && laid.high < 480, `fits: in rows, in this order, with room for their words, and compact: ${JSON.stringify(laid)}`);
  await tab.click(...(await on(tab, row, 'group')));
  await until(tab, reads, (t) => t === null, 'fits: a key pressed puts them away');
  await wheel(apart);
  await until(tab, reads, (t) => t?.startsWith('3 chosen') && t.includes('Ungroup'), 'fits: and it grouped them');
  await tab.key('ArrowUp');
  await until(tab, () => [...document.querySelectorAll('#fits .fit')].indexOf(document.activeElement) - document.querySelectorAll('#fits .fit').length, (n) => n === -1, 'fits: the arrows go round');
  await tab.key('Escape');
  await until(tab, reads, (t) => t === null, 'fits: Escape puts them away');
  check((await on(tab, chosen)) === 3, 'fits: with what is chosen kept');

  // The space bar, after a key of the rail had the focus.
  await tab.key(' ');
  await until(tab, tool, (t) => t === 'move', 'fits: the space bar takes the last command again');
  await tab.key('Escape');
  await tab.key('Escape');
  await tab.click(...over);
  // Its windows are a key away, and by Ctrl 1 without it (V289).
  const about = () => document.getElementById('properties').checkVisibility();
  await wheel(over);
  await until(tab, reads, (t) => t?.includes('Choose by (Ctrl 2), Delete') && t.endsWith('Properties (Ctrl 1)'), 'fits: Properties and Choose by, with their shortcuts');
  await tab.click(...(await on(tab, row, 'properties')));
  await until(tab, about, Boolean, 'fits: Properties opens');
  await tab.key('1', 2);
  await until(tab, about, (s) => !s, 'fits: and Ctrl 1 puts it away');
  await wheel(over);
  await until(tab, reads, Boolean, 'fits: they come again');
  await tab.click(...(await on(tab, row, 'delete')));
  await until(tab, things, (n) => n === 0, 'fits: Delete takes the group away');

  // The wheel clicked: the usual commands and the latest ones, whatever is chosen; dragged it moves the sheet, twice it shows all (V393).
  const tiles = () => (document.getElementById('fits').checkVisibility() ? [...document.querySelectorAll('#fits .tile')].map((b) => b.dataset.run).join(' ') : '');
  const shown = () => document.getElementById('fits').checkVisibility();
  const view = () => window.pad.pad.view().join();
  await press(free, 'middle', 4);
  await until(tab, tiles, (t) => t.startsWith('line rectangle circle'), 'fits: the wheel brings the usual commands');
  await shot('SHOTW');
  const corner = await on(tab, () => ((r) => [r.left, r.top, r.right, r.bottom])(document.getElementById('fits').getBoundingClientRect()));
  check(free[0] < corner[0] || free[0] > corner[2] || free[1] < corner[1] || free[1] > corner[3], 'fits: beside the pointer, not under it');
  await tab.click(...(await on(tab, () => ((r) => [r.left + r.width / 2, r.top + r.height / 2])(document.querySelector('#fits [data-run="rectangle"]').getBoundingClientRect()))));
  await until(tab, tool, (t) => t === 'rectangle', 'fits: a picture of a command takes it');
  check(!(await on(tab, shown)), 'fits: and the window goes');
  const was = await on(tab, view);
  await tab.mouse('mousePressed', ...free, { button: 'middle', buttons: 4, clickCount: 1 });
  await tab.mouse('mouseMoved', free[0] + 60, free[1] + 40, { button: 'middle', buttons: 4 });
  await tab.mouse('mouseReleased', free[0] + 60, free[1] + 40, { button: 'middle', clickCount: 1 });
  await wait(100);
  check(!(await on(tab, shown)) && (await on(tab, view)) !== was, 'fits: the wheel dragged moves the sheet and opens nothing');
  await tab.key('Escape');
  await tab.key('Escape');

  // By Change a picture goes out of it and a row comes in; Usual ones brings back what was there (2.16).
  const hit = async (css) => tab.click(...(await on(tab, (css) => ((r) => [r.left + r.width / 2, r.top + r.height / 2])(document.querySelector(css).getBoundingClientRect()), css)));
  await press(free, 'middle', 4);
  const usual = await until(tab, tiles, (t) => t.startsWith('line rectangle'), 'fits: the usual ones');
  await hit('#fits [data-own=change]');
  await until(tab, () => document.querySelector('#fits [data-own=change]')?.getAttribute('aria-pressed'), (t) => t === 'true', 'fits: it can be changed');
  await hit('#fits [data-run=rectangle]');
  await until(tab, tiles, (t) => t.startsWith('line circle'), 'fits: a picture pressed goes out');
  await shot('SHOTC');
  await hit('#fits .fit[data-run=rectangle]');
  await until(tab, tiles, (t) => t.endsWith('rectangle'), 'fits: a row pressed comes in');
  await hit('#fits [data-own=usual]');
  await until(tab, tiles, (t) => t === usual, 'fits: and the usual ones come back');
  await tab.key('Escape');
  // While a line looks for its place the window has the snaps; one is for that place alone.
  await on(tab, send, { do: 'run', id: 'line' });
  await press(free, 'middle', 4);
  await until(tab, () => document.querySelectorAll('#fits .snap').length, (n) => n === 10, 'fits: the snaps while a line is drawn');
  await shot('SHOTS');
  await hit('#fits [data-snap=middle]');
  await until(tab, () => window.pad.pad.chrome().talk.wants, (t) => t.includes('Middle'), 'fits: a snap for the next place');
  await until(tab, shown, (s) => !s, 'fits: the window goes');
  check((await on(tab, tool)) === 'line', 'fits: the line waits');
  await tab.key('Escape');
  await tab.key('Escape');
  await tab.key('Escape');

  // In 3D, over a solid.
  await on(tab, call, 'rectangle', { corners: [[0, 0], [2000, 2000]] });
  await on(tab, call, 'extrude', { outline: await on(tab, last), depth: 1000, holes: [], name: 'Block' });
  await hands(tab, '3d');
  const px = await until(tab, solid, Boolean, 'fits: a solid is in sight');
  await press([px[0] + 1, px[1] + 1], 'middle', 4);
  await until(tab, tiles, (t) => t.startsWith('box cylinder'), 'fits: the wheel in 3D brings the solids');
  await tab.key('Escape');
  await press(px, 'left', 1);
  await wheel(px);
  await until(tab, reads, (t) => t?.startsWith('1 chosen') && t.includes('Delete'), 'fits: in 3D the wheel has the keys for a chosen solid');
  await shot('SHOT3');
  await tab.key('Escape');
  await until(tab, reads, (t) => t === null, 'fits: Escape in 3D');

  // Two fingers on a phone, on a view and on the sheet: at most half the screen, inside it.
  await tab.handheld(390, 844);
  const two = async ([x, y]) => {
    await tab.touch('touchStart', [x - 40, y], [x + 40, y]);
    await tab.touch('touchEnd');
  };
  const small = () => {
    const r = document.getElementById('fits').getBoundingClientRect();
    return r.left >= 0 && r.right <= innerWidth && r.top >= 0 && r.bottom <= innerHeight && r.height <= innerHeight / 2;
  };
  // The screen is a phone's a moment before the view in it is: 300 ms were too short on a slow machine (2027-01-01).
  await until(tab, () => window.pad.solids.eye.el.getBoundingClientRect().width, (w) => w === 390, 'fits: the view is as wide as the phone');
  await two(await until(tab, solid, Boolean, 'fits: the solid is on the phone'));
  await until(tab, reads, (t) => t?.startsWith('1 chosen'), 'fits: two fingers on a solid');
  check(await on(tab, small), 'fits: small on a phone in 3D');
  await on(tab, send, { do: 'aside' });
  await hands(tab, 'design');
  await on(tab, send, { do: 'run', id: 'zoom_fit' });
  await two(await rested(tab, place, [0, 1000]));
  await until(tab, reads, (t) => t?.startsWith('1 chosen') && t.includes('Delete'), 'fits: two fingers on a line');
  check(await on(tab, small), 'fits: small on a phone');
  await shot('SHOTP');
} finally {
  await close();
}
