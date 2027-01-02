// The shadows of a view (2.54): a slider says how strong they are and one how warm, in any light. The view follows while one is held; a number is
// typed beside it; a call says both; and a view that says neither looks as one that says the usual.

import { check } from './common.mjs';
import { hands, on, ready, served, until } from './page.mjs';
import { shaded } from './shade.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
const last = () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Post').items.at(-1).meta.id;
const middle = (selector, text) => {
  const b = [...document.querySelectorAll(selector)].find((b) => !text || b.textContent === text)?.getBoundingClientRect();
  return b && [b.x + b.width / 2, b.y + b.height / 2];
};
const press = async (tab, selector, text) => tab.click(...(await until(tab, middle, Boolean, `shadows: ${selector} ${text ?? ''} is there`, selector, text)));
/** The px of the view, seen from above, over the points `at` of the model, mm from its middle: red, green, blue and how much covers the paper. */
const seen = (at, tall) => {
  const { solids } = window.pad;
  const { gl } = solids;
  solids.draw();
  const [x, y, w, h] = solids.eye.box;
  const dpr = gl.drawingBufferWidth / solids.canvas.clientWidth;
  return at.map(([east, north]) => {
    const px = new Uint8Array(4);
    const [left, up] = [x + w / 2 + (east * h) / tall, y + h / 2 - (north * h) / tall].map((n) => Math.round(n * dpr));
    gl.readPixels(left, gl.drawingBufferHeight - up, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, px);
    return [...px];
  });
};
const TALL = 8000; // mm of the model from the top of the view to its foot
/** On the ground in the post's shadow, on the slab in it, on the slab in the sun, and on the ground close to the post on its lit side. */
const SPOTS = [[250, 0], [1000, 0], [2700, 0], [-300, 0]];
const view = (dress) => ({ kept: 'Plan', stand: { middle: [0, 0, 0], turn: -90, tilt: 90, height: TALL }, dress: { style: 'white', sun: [180, 45], ...dress } });
const slide = (label, to, kind) => {
  const input = document.querySelector(`#views [aria-label="${label}"]`);
  input.value = String(to);
  input.dispatchEvent(new Event(kind, { bubbles: true }));
};
const [STRONG, WARM] = ['How strong shadows are', 'How warm shadows are'];

try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.still();
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Post' });
  for (const [name, corners, depth] of [['Post', [[-100, -100], [100, 100]], 2000], ['Slab', [[300, -1500], [3000, 1500]], 200]]) {
    await on(tab, call, 'rectangle', { corners });
    await on(tab, call, 'extrude', { outline: await on(tab, last), depth, name });
  }
  await on(tab, call, 'view', view({ light: 'sun' }));
  await hands(tab, '3d');
  await on(tab, () => window.pad.solids.changed());
  await until(tab, () => document.getElementById('solid-facts').textContent, (t) => t.includes('2 parts'), 'shadows: both stand');
  await press(tab, '.view-key');
  await press(tab, '#views [aria-label="The next scene"]');
  await until(tab, () => window.pad.solids.eye.dress?.light, (l) => l === 'sun', 'shadows: the kept view has its light');
  if (!(await on(tab, () => document.getElementById('views').classList.contains('on')))) await press(tab, '.view-key');
  await press(tab, '#views [aria-label=Light] .fold');
  // Those of the view as it was before have sliders too, but none for the sun.
  await until(tab, () => Boolean(document.querySelector('#views [aria-label^="The sun"]')), Boolean, 'shadows: the sliders are there, of the kept view');
  await shaded(tab); // without a graphics card the shade comes once the view stands
  const look = () => on(tab, seen, SPOTS, TALL);
  const dress = () => on(tab, () => window.pad.solids.eye.dress);
  const usual = await look();
  const [fallen, under, lit] = usual;
  check(fallen[3] > 60 && under[0] < lit[0] - 30, `shadows: the post throws one: ${JSON.stringify(usual)}`);

  // Held, the slider is followed at once, before it is let go.
  await on(tab, slide, STRONG, 200, 'input');
  const strong = await look();
  check(strong[0][3] > 1.7 * fallen[3] && strong[1][0] < under[0] - 30, `shadows: twice as strong on the ground and on a part: ${JSON.stringify(strong)}`);
  check(Math.abs(strong[2][0] - lit[0]) <= 2, `shadows: what the sun reaches stays: ${strong[2]} beside ${lit}`);
  await on(tab, slide, STRONG, 0, 'input');
  const none = await look();
  check(none[0][3] === 0 && Math.abs(none[1][0] - none[2][0]) <= 1, `shadows: at 0 there are none: ${JSON.stringify(none)}`);
  await on(tab, slide, STRONG, 100, 'input');
  check(JSON.stringify(await look()) === JSON.stringify(usual), 'shadows: back at 100 all is as it was');

  // Warm is brown, cool is blue, as strong as before.
  const tint = ([r, , b]) => r - b;
  for (const [to, sign] of [[100, 1], [-100, -1]]) {
    await on(tab, slide, WARM, to, 'input');
    const [ground, part, sun] = await look();
    check(sign * (tint(ground) - tint(fallen)) > 15 && sign * (tint(part) - tint(under)) > 15, `shadows: at ${to} they have their colour: ${ground} and ${part}`);
    check(ground[3] === fallen[3] && Math.abs(tint(sun) - tint(lit)) <= 2, `shadows: at ${to} the light keeps its own: ${sun}`);
  }

  // Let go, the view keeps it; typed, it is the same; and out of bounds it is the nearest there is.
  await on(tab, slide, WARM, -40, 'change');
  check(JSON.stringify((await dress()).shadows) === '[100,-40]', `shadows: let go, it holds: ${JSON.stringify(await dress())}`);
  await on(tab, slide, `${STRONG}, %`, 150, 'change');
  check(JSON.stringify((await dress()).shadows) === '[150,-40]', `shadows: typed: ${JSON.stringify(await dress())}`);
  await on(tab, slide, `${STRONG}, %`, 900, 'change');
  check(JSON.stringify((await dress()).shadows) === '[200,-40]', `shadows: no more than 200: ${JSON.stringify(await dress())}`);

  // In soft light the shade on the ground follows too. Nothing of the sky is counted again for it.
  await press(tab, '#views [aria-label=Light] button', 'Soft');
  await on(tab, slide, WARM, 0, 'change');
  await on(tab, slide, STRONG, 100, 'change');
  const soft = (await look())[3][3];
  const counted = await on(tab, (label) => {
    const { solids } = window.pad;
    const { ground } = solids.brush;
    const { begin } = ground;
    let n = 0;
    ground.begin = function (...args) { n++; return begin.apply(this, args); };
    const input = document.querySelector(`#views [aria-label="${label}"]`);
    for (const to of [110, 150, 200]) {
      input.value = String(to);
      input.dispatchEvent(new Event('input', { bubbles: true }));
      solids.draw();
    }
    delete ground.begin;
    return n;
  }, STRONG);
  const deep = (await look())[3][3];
  check(soft > 5 && Math.abs(deep - 2 * soft) <= 3, `shadows: in soft light the ground is twice as dark: ${soft}, then ${deep}`);
  check(counted === 0, `shadows: the sky is not counted again for a slider: ${counted}`);

  // By call, and an older view that says nothing of them.
  const shown = async (to) => {
    await on(tab, call, 'view', view(to));
    await on(tab, () => (window.pad.solids.changed(), window.pad.windows.show(window.pad.solids.eye, { place: 4 })));
    await on(tab, () => window.pad.windows.show(window.pad.solids.eye, { kept: 'Plan' }));
    await until(tab, (want) => JSON.stringify(window.pad.solids.eye.dress?.shadows ?? null) === want, Boolean, `shadows: the view has ${JSON.stringify(to)}`, JSON.stringify(to.shadows ?? null));
    return look();
  };
  const called = await shown({ light: 'sun', shadows: [200, 0] });
  check(JSON.stringify(called) === JSON.stringify(strong), `shadows: a call says the same as the hand: ${JSON.stringify(called)}`);
  const old = await shown({ light: 'sun' });
  check(JSON.stringify(old) === JSON.stringify(usual), `shadows: a view that says nothing is as before: ${JSON.stringify(old)}`);
} finally {
  await close();
}
