// The looks of 3D (VC2, FH4): chosen in the view's list, painted, kept with the window and with a kept view; and what stands
// behind glass is seen in each of them.

import { check } from './common.mjs';
import { hands, on, ready, served, until, wait } from './page.mjs';
import { shaded } from './shade.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
const last = () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Room').items.at(-1).meta.id;
/** The keys of one row of the view's list, the ones that are on with a star. */
const row = (label) =>
  [...document.querySelectorAll(`#views [aria-label="${label}"] button:not(.does)`)].map((b) => b.textContent + (b.ariaPressed === 'true' ? '*' : '')).join();
const middle = (selector, text) => {
  const b = [...document.querySelectorAll(selector)].find((b) => !text || b.textContent === text)?.getBoundingClientRect();
  return b && [b.x + b.width / 2, b.y + b.height / 2];
};
const press = async (tab, selector, text) => tab.click(...(await until(tab, middle, Boolean, `looks: ${selector} ${text ?? ''} is there`, selector, text)));
const list = async (tab) => (await on(tab, () => document.getElementById('views').classList.contains('on'))) || press(tab, '.view-key');
const facts = () => document.getElementById('solid-facts').textContent.replace(/\s+/g, ' ').trim();
/** What is painted: how much of the view is wholly covered, half covered, and has a colour in place of a grey. */
const painted = () => {
  const { solids } = window.pad;
  const { gl } = solids;
  solids.draw();
  const [w, h] = [gl.drawingBufferWidth, gl.drawingBufferHeight];
  const px = new Uint8Array(w * h * 4);
  gl.readPixels(0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, px);
  let [all, half, hue, sum] = [0, 0, 0, 0];
  for (let i = 0; i < px.length; i += 4) {
    if (px[i + 3] === 255) all++;
    else if (px[i + 3]) half++;
    if (px[i + 3] === 255 && Math.max(px[i], px[i + 1], px[i + 2]) - Math.min(px[i], px[i + 1], px[i + 2]) > 35) hue++;
    sum = (sum * 31 + px[i] + px[i + 1] * 3 + px[i + 3]) % 1000003;
  }
  return { all: all / (w * h), half: half / (w * h), hue: hue / (w * h), sum, error: gl.getError() };
};

try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.still(); // two pictures are compared, and a view on its way is another picture
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Room' });
  for (const [name, material, corners] of [['Wall', 'LW-CONCRETE', [[0, 2000], [4000, 2300]]], ['Pane', 'LW-GLASS', [[0, 0], [4000, 20]]]]) {
    await on(tab, call, 'rectangle', { corners });
    await on(tab, call, 'extrude', { outline: await on(tab, last), depth: 2700, holes: [], name });
    const id = await on(tab, () => JSON.parse(window.pad.pad.book()).parts.at(-1).meta.id);
    await on(tab, call, 'describe', { part: id, role: name === 'Wall' ? 'wall' : 'window', material });
  }
  await hands(tab, '3d');
  await until(tab, facts, (t) => t.trim() === '2 parts · all passed · pick one to read it', 'looks: both stand, and one line says so');
  await list(tab);
  check((await on(tab, row, 'Look')) === 'Paper*,White,See-through,Lines,By element', `looks: a project opens as paper: ${await on(tab, row, 'Look')}`);
  await shaded(tab); // or a slow machine adds to the shade between two pictures
  const paper = await on(tab, painted);
  check(paper.error === 0 && paper.all > 0.02 && paper.half > 0.02, `looks: the wall is solid, and one sees through the pane: ${JSON.stringify(paper)}`);

  // A look that is only pointed at shows on the solids, and goes with the pointer.
  await tab.mouse('mouseMoved', ...(await on(tab, middle, '#views [aria-label=Look] button', 'Lines')));
  await until(tab, () => window.pad.solids.eye.dress?.style, (s) => s === 'lines', 'looks: a look pointed at shows');
  check((await on(tab, row, 'Look')).startsWith('Paper*'), 'looks: and is not chosen');
  await tab.mouse('mouseMoved', 300, 700);
  await until(tab, painted, (p) => p.sum === paper.sum, 'looks: and goes with the pointer');

  const seen = new Set([paper.sum]);
  for (const look of ['White', 'See-through', 'Lines', 'By element']) {
    await press(tab, '#views [aria-label=Look] button', look);
    await until(tab, () => document.querySelector('#views [aria-label=Look] [aria-pressed=true]').textContent, (t) => t === look, `looks: ${look} is chosen`);
    const now = await on(tab, painted);
    if (process.env.SHOT) (await import('node:fs')).writeFileSync(`${process.env.SHOT}-${look.replace(' ', '-')}.png`, Buffer.from(await tab.shot(), 'base64'));
    check(now.error === 0 && !seen.has(now.sum), `looks: ${look} is a picture of its own: ${JSON.stringify(now)}`);
    if (look === 'See-through' || look === 'Lines') check(now.all < 0.5 * paper.all, `looks: in ${look} no face covers what is behind it: ${now.all}`);
    seen.add(now.sum);
  }

  // By element: its colours go by any fact, and the key says which is which. What is of glass has none.
  check((await on(tab, row, 'Colours')).startsWith('Kind*,Material,Layer,Level'), `looks: by kind first: ${await on(tab, row, 'Colours')}`);
  check((await on(tab, facts)).startsWith('wall'), `looks: the key: ${await on(tab, facts)}`);
  const cramped = () => [...document.querySelectorAll('#solid-facts.card span:has(>i)')].filter((e) => e.scrollWidth > e.clientWidth + 1).map((e) => e.textContent);
  check((await on(tab, cramped)).length === 0, `looks: each name in the key has room, none lies over the next: ${await on(tab, cramped)}`);
  const { hue } = await on(tab, painted);
  check(paper.hue < 0.001 && hue > 0.02, `looks: the wall has a colour: ${hue}`);
  // The name of the one chosen covers no other name, whichever it is.
  const covers = () => {
    const out = [];
    for (const row of document.querySelectorAll('#views .over .keys')) {
      const all = [...row.querySelectorAll('.pictured')];
      const was = all.map((b) => b.ariaPressed);
      const words = (b) => {
        const text = document.createRange();
        text.selectNodeContents(b.querySelector('.of'));
        return text.getBoundingClientRect();
      };
      for (const [i, one] of all.entries()) {
        all.forEach((b) => (b.ariaPressed = String(b === one)));
        const name = one.querySelector('.of');
        const [pill, own] = [name.getBoundingClientRect(), words(one)];
        if (own.left < pill.left || own.right > pill.right) out.push(`${name.textContent} is wider than its ground`);
        for (const b of [all[i - 1], all[i + 1]]) if (b && words(b).right > pill.left && words(b).left < pill.right) out.push(`${name.textContent} covers ${b.textContent}`);
      }
      all.forEach((b, i) => (b.ariaPressed = was[i]));
    }
    return out.join('; ');
  };
  await list(tab);
  // In this computer's own letters, and in the widest that a computer has for its keys.
  for (const letters of ['', 'Verdana, "DejaVu Sans"']) {
    await on(tab, (letters) => (document.body.style.fontFamily = letters), letters);
    const covered = await on(tab, covers);
    check(covered === '', `looks: a chosen name covers no other, in ${letters || 'the usual letters'}: ${covered}`);
    const past = await on(tab, () => {
      const [row, menu] = ['#views .over .keys', '#views'].map((q) => document.querySelector(q).getBoundingClientRect());
      return [...document.querySelectorAll('#views .over .pictured')].filter((b) => b.getBoundingClientRect().right > menu.right).map((b) => b.textContent).join() || (row.right > menu.right ? 'the row' : '');
    });
    check(past === '', `looks: nor stands past the menu, in ${letters || 'the usual letters'}: ${past}`);
  }
  await on(tab, () => (document.body.style.fontFamily = ''));
  await press(tab, '#views [aria-label=Colours] button', 'Material');
  await until(tab, facts, (t) => /^\S*[Cc]oncrete/.test(t), 'looks: then by material');

  // The rows are built anew after a release, but not under a press that has begun by then: that one would be lost.
  const quick = () => {
    const at = (name) => [...document.querySelectorAll('#views [aria-label=Colours] button')].find((b) => b.textContent === name);
    const does = (el, kind) => el.dispatchEvent(new PointerEvent(kind, { bubbles: true }));
    const next = at('Layer');
    does(at('Material'), 'pointerdown'), does(at('Material'), 'pointerup'), does(next, 'pointerdown');
    return new Promise((r) => setTimeout(() => (r(next.isConnected), does(window, 'pointerup')), 60));
  };
  check(await on(tab, quick), 'looks: a press that comes right after another keeps its key');

  // A kept view keeps its look, and a look of another kind is no longer the kept view.
  await press(tab, '#views .keep');
  await tab.type('Coloured');
  await on(tab, () => document.activeElement.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true })));
  await until(tab, () => JSON.stringify(JSON.parse(window.pad.pad.book()).eyes?.[0]?.dress), (d) => d === '{"style":"element","by":"material"}', 'looks: it is kept with the view');
  await press(tab, '#views [aria-label=Look] button', 'White');
  await until(tab, () => document.querySelector('.view-key').textContent, (t) => t !== 'Coloured', 'looks: dressed otherwise it is not the kept view');
  await until(tab, () => Boolean(document.querySelector('#views [aria-label=Colours]')), (is) => !is, 'looks: the row of colours goes with the look');
  // While the pointer rests on a look the view goes to a kept one: when the pointer leaves, that one's look stays.
  await tab.mouse('mouseMoved', ...(await on(tab, middle, '#views [aria-label=Look] button', 'Lines')));
  await until(tab, () => window.pad.solids.eye.dress?.style, (s) => s === 'lines', 'looks: pointed at again');
  await on(tab, () => void window.pad.solids.go(window.pad.solids.eye, 'Coloured'));
  await until(tab, () => window.pad.solids.eye.dress.style, (s) => s === 'element', 'looks: the kept look comes while another is pointed at');
  await tab.mouse('mouseMoved', 300, 700);
  await wait(100);
  check((await on(tab, () => window.pad.solids.eye.dress.style)) === 'element', 'looks: and the pointer takes nothing of it away');
  await press(tab, '#views [aria-label=Look] button', 'White');
  await press(tab, '#views [aria-label=Kept] button', 'Coloured');
  await until(tab, () => window.pad.solids.eye.dress.style, (s) => s === 'element', 'looks: which comes back as it was kept');
  await press(tab, '#views [aria-label=From] button', 'Front');
  await press(tab, '#views [aria-label=Look] button', 'Lines');
  await until(tab, () => Boolean(document.querySelector('#views [aria-label=Colours]')), (is) => !is, 'looks: the row of colours goes with the look');
  // What is drawn on the plan stands on the ground among the solids, in every look, and the window keeps it.
  await on(tab, call, 'line', { refs: [[-3000, -2000], [7000, 5000]] });
  await until(tab, () => window.pad.solids.stale, (stale) => !stale, 'looks: 3D follows the line');
  const plain = await on(tab, painted);
  await press(tab, '#views .foot button', 'Drawings');
  const drawn = await on(tab, painted);
  check(drawn.error === 0 && drawn.sum !== plain.sum && drawn.half + drawn.all > plain.half + plain.all, `looks: the figures are seen: ${JSON.stringify([plain, drawn])}`);
  await until(tab, () => document.querySelector('#views .foot [aria-label="Show the drawings"]').ariaPressed, (on) => on === 'true', 'looks: the key of the figures is on');
  check((await on(tab, row, 'Look')).endsWith('Lines*,By element'), `looks: beside the look: ${await on(tab, row, 'Look')}`);
  await wait(600);
  await tab.open(url());
  await ready(tab);
  await until(tab, () => JSON.stringify(window.pad.solids.eye?.dress), (d) => d === '{"style":"lines","figures":true}', 'looks: a reload has the look of the window');
} finally {
  await close();
}
