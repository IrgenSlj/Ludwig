// The looks of 3D (VC2): chosen in the view's list, painted, kept with the window and with a kept view; and what stands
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
  [...document.querySelectorAll(`#views [aria-label="${label}"] button:not(.does, .told)`)].map((b) => b.textContent + (b.ariaPressed === 'true' ? '*' : '')).join();
const middle = (selector, text) => {
  const b = [...document.querySelectorAll(selector)].find((b) => !text || b.textContent === text)?.getBoundingClientRect();
  return b && [b.x + b.width / 2, b.y + b.height / 2];
};
const press = async (tab, selector, text) => tab.click(...(await until(tab, middle, Boolean, `looks: ${selector} ${text ?? ''} is there`, selector, text)));
const list = async (tab) => (await on(tab, () => document.getElementById('views').classList.contains('on'))) || press(tab, '.view-key');
const facts = () => document.getElementById('solid-facts').textContent.replace(/\s+/g, ' ').trim();
/** Moves the slider of this name. */
const slide = (name, to) => {
  const el = document.querySelector(`#views input[type=range][aria-label="${name}"]`);
  el.value = String(to);
  el.dispatchEvent(new Event('change', { bubbles: true }));
};
/** How dark the middle of the nearest upright line of the wall is, and that of the farthest, which its faces would hide: the darkest px within 4 of where each stands on the screen. */
const strong = () => {
  const { solids } = window.pad;
  const { gl, eye } = solids;
  solids.draw();
  const clip = solids.brush.seen(eye);
  const [w, h] = [gl.drawingBufferWidth, gl.drawingBufferHeight];
  const [left, low, wide, high] = solids.brush.lies(eye.box);
  const ends = [[0, 2000], [4000, 2000], [4000, 2300], [0, 2300]].map(([x, y]) => {
    const [px, py, , pw] = [0, 1, 2, 3].map((row) => clip[row] * x + clip[4 + row] * y + clip[8 + row] * 1350 + clip[12 + row]);
    return { off: pw, at: [left + ((px / pw + 1) / 2) * wide, low + ((py / pw + 1) / 2) * high] };
  }).sort((a, b) => a.off - b.off);
  return [ends[0], ends[3]].map(({ at: [x, y] }) => {
    const px = new Uint8Array(9 * 4);
    gl.readPixels(Math.round(x) - 4, Math.round(y), 9, 1, gl.RGBA, gl.UNSIGNED_BYTE, px);
    return Math.max(...px.filter((_, i) => i % 4 === 3));
  });
};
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
  check((await on(tab, row, 'Look')) === 'Model*,White,X-ray,By element', `looks: a project opens in the look of the model: ${await on(tab, row, 'Look')}`);
  await shaded(tab); // or a slow machine adds to the shade between two pictures
  const paper = await on(tab, painted);
  check(paper.error === 0 && paper.all > 0.02 && paper.half > 0.02, `looks: the wall is solid, and one sees through the pane: ${JSON.stringify(paper)}`);

  // A look that is only pointed at shows on the solids, and goes with the pointer.
  await tab.mouse('mouseMoved', ...(await on(tab, middle, '#views [aria-label=Look] button', 'X-ray')));
  await until(tab, () => window.pad.solids.eye.dress?.style, (s) => s === 'x-ray', 'looks: a look pointed at shows');
  check((await on(tab, row, 'Look')).startsWith('Model*'), 'looks: and is not chosen');
  await tab.mouse('mouseMoved', 300, 700);
  await until(tab, painted, (p) => p.sum === paper.sum, 'looks: and goes with the pointer');

  // A pointer that only crosses the pictures on its way has the view wear none of them, and a press counts where it goes down, though the hand lets go beside it (V620).
  const at = (name) => on(tab, middle, '#views [aria-label=Look] .pictured', name);
  await on(tab, () => {
    const { solids } = window.pad;
    const wears = solids.wears.bind(solids);
    window.worn = 0;
    solids.wears = (...a) => (window.worn++, wears(...a));
  });
  for (const name of ['White', 'By element']) await tab.mouse('mouseMoved', ...(await at(name)));
  await tab.mouse('mouseMoved', 300, 700);
  await wait(200);
  check((await on(tab, () => window.worn)) === 0, `looks: a pointer on its way asks for no look: ${await on(tab, () => window.worn)}`);
  await tab.mouse('mousePressed', ...(await at('White')), { button: 'left', buttons: 1, clickCount: 1 });
  await until(tab, () => window.pad.solids.eye.dress?.style, (s) => s === 'white', 'looks: a press counts as it goes down');
  await tab.mouse('mouseReleased', ...(await at('By element')), { button: 'left', clickCount: 1 });
  await until(tab, row, (r) => r.includes('White*'), 'looks: and stays, let go beside it', 'Look');
  check((await on(tab, () => window.worn)) === 1, `looks: one press counts once: ${await on(tab, () => window.worn)}`);
  await tab.click(...(await on(tab, middle, '#views [aria-label=Look] .pictured')));
  await tab.mouse('mouseMoved', 300, 700);
  await until(tab, painted, (p) => p.sum === paper.sum, 'looks: and back');

  const seen = new Set([paper.sum]);
  for (const look of ['White', 'X-ray', 'By element']) {
    await press(tab, '#views [aria-label=Look] button', look);
    await until(tab, () => document.querySelector('#views [aria-label=Look] [aria-pressed=true]').textContent, (t) => t === look, `looks: ${look} is chosen`);
    const now = await on(tab, painted);
    if (process.env.SHOT) (await import('node:fs')).writeFileSync(`${process.env.SHOT}-${look.replace(' ', '-')}.png`, Buffer.from(await tab.shot(), 'base64'));
    check(now.error === 0 && !seen.has(now.sum), `looks: ${look} is a picture of its own: ${JSON.stringify(now)}`);
    if (look === 'X-ray') check(now.all < 0.5 * paper.all, `looks: in ${look} no face covers what is behind it: ${now.all}`);
    seen.add(now.sum);
    if (look !== 'X-ray') continue;
    // How much there is of the faces, how white they are, and how far off is fainter: each is a picture of its own, and with no faces it is the wireframe (V620).
    for (const [name, to] of [['How much there is of the faces', 40], ['How white the faces are', 80], ['How much what lies farther off fades', 100], ['How much there is of the faces', 0]]) {
      await on(tab, slide, name, to);
      const then = await on(tab, painted);
      check(then.error === 0 && !seen.has(then.sum), `looks: X-ray, ${name} ${to}: ${JSON.stringify(then)}`);
      seen.add(then.sum);
    }
    check((await on(tab, () => JSON.stringify(window.pad.solids.eye.dress))) === '{"style":"x-ray","xray":[0,80,100]}', `looks: its three numbers: ${await on(tab, () => JSON.stringify(window.pad.solids.eye.dress))}`);
    const [front, back] = await on(tab, strong);
    await on(tab, slide, 'How much what lies farther off fades', 0);
    const even = await on(tab, strong);
    check(even[0] > 200 && Math.abs(even[0] - even[1]) < 12, `looks: a line behind a face is there in the wireframe, as strong as one before it: ${even}`);
    check(front > 0.5 * even[0] && back > 8 && back < 0.3 * front, `looks: and with the fading the fainter the farther off: ${[front, back]} of ${even}`);
    for (const [name, to] of [['How much there is of the faces', 5], ['How white the faces are', 0], ['How much what lies farther off fades', 50]]) await on(tab, slide, name, to);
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
  await tab.mouse('mouseMoved', ...(await on(tab, middle, '#views [aria-label=Look] button', 'X-ray')));
  await until(tab, () => window.pad.solids.eye.dress?.style, (s) => s === 'x-ray', 'looks: pointed at again');
  await on(tab, () => void window.pad.solids.go(window.pad.solids.eye, 'Coloured'));
  await until(tab, () => window.pad.solids.eye.dress.style, (s) => s === 'element', 'looks: the kept look comes while another is pointed at');
  await tab.mouse('mouseMoved', 300, 700);
  await wait(100);
  check((await on(tab, () => window.pad.solids.eye.dress.style)) === 'element', 'looks: and the pointer takes nothing of it away');
  await press(tab, '#views [aria-label=Look] button', 'White');
  await press(tab, '#views [aria-label="The next scene"]');
  await until(tab, () => window.pad.solids.eye.dress.style, (s) => s === 'element', 'looks: which comes back as it was kept');
  await press(tab, '#views [aria-label=From] button', 'Front');
  await press(tab, '#views [aria-label=Look] button', 'X-ray');
  await until(tab, () => Boolean(document.querySelector('#views [aria-label=Colours]')), (is) => !is, 'looks: the row of colours goes with the look');
  // What is drawn on the plan stands on the ground among the solids, in every look, and the window keeps it.
  await on(tab, call, 'line', { refs: [[-3000, -2000], [7000, 5000]] });
  await until(tab, () => window.pad.solids.stale, (stale) => !stale, 'looks: 3D follows the line');
  const plain = await on(tab, painted);
  await press(tab, '#views .foot button', 'Drawings');
  const drawn = await on(tab, painted);
  check(drawn.error === 0 && drawn.sum !== plain.sum && drawn.half + drawn.all > plain.half + plain.all, `looks: the figures are seen: ${JSON.stringify([plain, drawn])}`);
  await until(tab, () => document.querySelector('#views .foot [aria-label="Show the drawings"]').ariaPressed, (on) => on === 'true', 'looks: the key of the figures is on');
  check((await on(tab, row, 'Look')).endsWith('X-ray*,By element'), `looks: beside the look: ${await on(tab, row, 'Look')}`);
  await wait(600);
  await tab.open(url());
  await ready(tab);
  await until(tab, () => JSON.stringify(window.pad.solids.eye?.dress), (d) => d === '{"style":"x-ray","by":"material","figures":true}', 'looks: a reload has the look of the window');
} finally {
  await close();
}
