// 3D in the page, in a real browser (L5, W1): its module comes only when 3D is opened, and it then has the whole
// window; a figure's outline becomes a solid by a typed depth and a pick in 2D; the solid follows its figure, and undo;
// each mode is found again as it was left; a face is named; a reload opens 3D again.

import { readFileSync } from 'node:fs';
import { check } from './common.mjs';
import { hands, on, pressed, ready, served, until, wait } from './page.mjs';
import { shaded } from './shade.mjs';

export const sBytes = readFileSync(new URL('../../apps/pad/solid.wasm', import.meta.url));

const { url, browser, asked, close } = await served();
/** The line at the foot of the view; about one part alone also what is said of it once it is picked. */
const facts = () => {
  const { solids } = window.pad;
  const words = document.createElement('div');
  words.innerHTML = document.getElementById('solid-facts').innerHTML + (solids.facts.line && solids.rows.length === 1 ? solids.row(solids.rows[0]) : '');
  return words.textContent.replace(/\s+/g, ' ').trim();
};
const send = (cmd) => window.pad.send(cmd);
/** Waits until the readout says it, and answers with what it says. */
const says = async (tab, what) => {
  let text;
  for (let i = 0; i < 100; i++) {
    text = await on(tab, facts);
    if (what.test(text)) return text;
    await wait(50);
  }
  return text;
};
/** Waits until the switch of 2D and 3D is drawn. */
const opened = (tab) =>
  on(tab, async () => {
    while (!document.querySelector('#modes button')) await new Promise((r) => setTimeout(r, 20));
  });
/** Takes a mode by its key on the switch, then its view, and waits until 3D is there or gone. */
const go = async (tab, mode) => {
  await opened(tab);
  await tab.click(...(await on(tab, middle, `#modes button:nth-of-type(${mode === '3d' ? 3 : 2})`)));
  await on(tab, send, { do: 'in_view', space: mode === '3d' });
  await until(tab, () => !document.getElementById('solid').hidden, (shown) => shown === (mode === '3d'), `3D: the window goes to ${mode}`);
};
/** The keys and fields in sight, by what they are called. */
const inSight = () =>
  [...document.querySelectorAll('.key, #modes button, .view-key, #hint, #bar, #pad, #solid')]
    .filter((e) => e.checkVisibility({ visibilityProperty: true }))
    .map((e) => e.id || e.getAttribute('aria-label') || e.title || e.textContent);
const press = (key) => dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true }));
const middle = (selector) => {
  const b = document.querySelector(selector).getBoundingClientRect();
  return [b.x + b.width / 2, b.y + b.height / 2];
};
/** Opens the list of the view key, where it is not open yet. */
const list = async (tab) => (await on(tab, () => document.getElementById('views').classList.contains('on'))) || tab.click(...(await on(tab, middle, '.view-key')));
/** A point of the figure, in model mm, on the screen. */
const place = (x, y) => {
  const m = window.pad.pad.view();
  const r = document.getElementById('pad').getBoundingClientRect();
  return [r.left + m[0] * x + m[2] * y + m[4], r.top + m[1] * x + m[3] * y + m[5]];
};
const rectangle = (corners) => window.pad.pad.commit(window.pad.pad.call({ id: 'rectangle', args: { corners } }));
/** The part of the 3D view that solids and the mark cover, the part painted as picked, and the part half covered: shade, and edges. */
const painted = () => {
  const { solids } = window.pad;
  solids.draw();
  const { gl } = solids;
  const [w, h] = [gl.drawingBufferWidth, gl.drawingBufferHeight];
  const px = new Uint8Array(w * h * 4);
  gl.readPixels(0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, px);
  let [any, blue, soft] = [0, 0, 0];
  for (let i = 0; i < px.length; i += 4) {
    if (px[i + 3] === 255) any++;
    else if (px[i + 3]) soft++;
    if (px[i + 3] && px[i + 2] > px[i] + 40) blue++;
  }
  return [any / (w * h), blue / (w * h), soft / (w * h)];
};

export let solidReport;
try {
  const tab = await browser.tab();
  await tab.still();
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Frame' });
  await on(tab, rectangle, [[0, 0], [1200, 1450]]);
  await on(tab, rectangle, [[110, 200], [1090, 1380]]);
  await on(tab, send, { do: 'home' });
  check(!asked.includes('solid.wasm'), '3D: its module waits until 3D is opened');

  const place2d = () => [...window.pad.pad.view()].join();
  const flat = await on(tab, place2d);
  await go(tab, '3d');
  check(/No parts yet/.test(await says(tab, /No parts/)), '3D: with no part the view says what to do');
  const whole = () => ['solid', 'pad'].map((id) => document.getElementById(id)).map((e) => [e.clientWidth, e.clientHeight].join());
  check((await on(tab, whole)).join(' ') === '1200,800 1200,800', '3D: it has the whole window, and the drawing keeps its size behind it');
  const shown = await on(tab, inSight);
  const stray = shown.filter((n) => !/^(File|Undo|Redo|Zoom|Sketch|2D|3D|solid|line-key|ai-key|choose-key|scenes-key|materials-key|assist-key|props-key|layers-key|Top|Front|Side|Perspective|Select: Select|Draw: Bar|Transform: Move|Edit: Union|Tools: Work plane|More: Place block)/.test(n));
  check(!stray.length && shown.length >= 5, `3D: only what works there is in sight: ${shown}`);
  await go(tab, 'design');
  check((await on(tab, place2d)) === flat, '3D: the drawing is where it was');

  // The part is made where its outline is, and seen after the switch.
  await on(tab, send, { do: 'pick', tool: 'extrude' });
  await until(tab, () => document.getElementById('corner-length').checkVisibility(), Boolean, '3D: Extrude asks for a depth');
  await pressed(tab, middle, '#corner-length');
  await tab.type('90');
  await tab.click(...(await on(tab, place, 1200, 700)));
  await until(tab, () => document.getElementById('toast').textContent, (t) => t === 'Part 1 is made: it shows in 3D', '3D: the hand is told where the part shows');
  await go(tab, '3d');
  const made = await says(tab, /0\.052524/);
  check(made.startsWith('1 part · passed') && made.includes('1200 × 1450 × 90 mm · 0.052524 m³'), `3D: the frame is made, and one line says so: ${made}`);
  await shaded(tab);
  const [any, , shade] = await on(tab, painted);
  check(any > 0.05 && any < 0.95, `3D: the solid is painted (${any.toFixed(3)} of the view)`);
  await on(tab, () => window.pad.solids.move(0, 0, -200));
  const [, , under] = await on(tab, painted);
  // Edges are smoothed, so a few px are half covered without any shade.
  check(shade > 3 * under, `3D: it casts a soft shade on the ground, not seen from below (${shade.toFixed(4)} of the view, then ${under.toFixed(4)})`);
  await on(tab, () => window.pad.solids.move(0, 0, 200));

  // Widening the opening by 10 mm to each side takes 20 × 1180 × 90 mm out of the frame, and one undo puts it back. 3D is
  // found again from where it was left, turned and closer.
  await on(tab, () => window.pad.solids.move(0, 40, 10));
  await on(tab, press, '=');
  const eye = () => [...window.pad.solids.looks].join();
  const [left] = await on(tab, painted);
  check(left > 1.2 * any, `3D: a zoom key comes closer (${left.toFixed(3)} of the view, ${any.toFixed(3)} before)`);
  const from = await on(tab, eye);
  await go(tab, 'design');
  check((await on(tab, place2d)) === flat, '3D: no zoom of its own moved the drawing');
  await go(tab, '3d');
  await says(tab, /0\.052524/);
  check((await on(tab, eye)) === from, '3D: it is seen from where it was left');
  await go(tab, 'design');
  await on(tab, send, { do: 'pick', tool: 'move_edge' });
  await on(tab, send, { do: 'cycle' });
  await tab.click(...(await on(tab, place, 1090, 700)));
  await on(tab, send, { do: 'text', text: '10' });
  await tab.click(...(await on(tab, place, 1150, 700)));
  await go(tab, '3d');
  const wide = await says(tab, /0\.0504 /);
  check(/0\.0504 m³/.test(wide), `3D: the solid follows its opening: ${wide}`);
  const [less] = await on(tab, painted);
  check(less < 0.99 * left, `3D: the picture follows too (${less.toFixed(4)} of the view, ${left.toFixed(4)} before)`);
  await tab.click(...(await on(tab, middle, '[title^=Undo]')));
  check(/0\.052524/.test(await says(tab, /0\.052524/)), '3D: undo brings the solid back too, from 3D');
  await on(tab, press, 'Delete');
  await on(tab, press, 'Escape');
  check(/0\.052524/.test(await on(tab, facts)), '3D: Delete does not reach the drawing behind');
  await on(tab, () => window.pad.solids.move(4));

  // Six places to look from, one tap each: all of the solid is seen from each, and the last two are in perspective.
  const from6 = [];
  await list(tab);
  for (let i = 1; i <= 6; i++) {
    await tab.click(...(await on(tab, middle, `#views [aria-label=From] button:nth-of-type(${i})`)));
    from6.push(await on(tab, () => [window.pad.solids.looks[7] || window.pad.solids.looks[3] ? 1 : 0, ...window.pad.solids.looks.subarray(0, 16)].join()));
    const [seen] = await on(tab, painted);
    check(seen > 0.002 && seen < 0.95, `3D: place ${i} shows the solid (${seen.toFixed(4)} of the view)`);
  }
  check(new Set(from6).size === 6 && from6.every((v, i) => v.startsWith(i >= 4 ? '1,' : '0,')), '3D: each place is its own view, the last two in perspective');
  // The view at eye level, turned a little, is kept by a name; it is there again from elsewhere, renamed, and after undo.
  await on(tab, () => window.pad.solids.move(0, 30, 12));
  const street = await on(tab, eye);
  const keptNames = () => [...document.querySelectorAll('#views [aria-label=Kept] button:not(.does)')].map((b) => b.textContent).join();
  await tab.click(...(await on(tab, middle, '#views .keep')));
  check((await on(tab, () => document.activeElement.value)) === 'View 1', '3D: a kept view has a name to begin with');
  await tab.type('Street');
  await on(tab, () => document.activeElement.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true })));
  await until(tab, keptNames, (n) => n === 'Street', '3D: the view is kept by its name');
  check(await on(tab, () => document.querySelector('#views [aria-label=Kept] [aria-pressed=true]')?.textContent === 'Street'), '3D: and is the one in sight');
  await tab.click(...(await on(tab, middle, '#views [aria-label=From] button:nth-of-type(5)')));
  check((await on(tab, eye)) !== street, '3D: a place is looked from after it');
  await tab.click(...(await on(tab, middle, '#views [aria-label=Kept] button')));
  check((await on(tab, eye)) === street, '3D: the kept view is looked from again, exactly');
  // Its name and its place are changed in the window of the scenes (scenes.mjs); the menu goes along.
  await on(tab, () => window.pad.windows.row({ kept: 'Street', remove: true }));
  await until(tab, keptNames, (n) => n === '', '3D: a kept view is removed');
  await tab.click(...(await on(tab, middle, '[title^=Undo]')));
  await list(tab);
  await until(tab, keptNames, (n) => n === 'Street', '3D: undo brings a kept view back');
  await tab.click(...(await on(tab, middle, '#views [aria-label=From] button:nth-of-type(5)')));
  await on(tab, press, 'Escape');

  // The top is what the first view shows most of: a tap on the solid names a face and paints it.
  const hit = await on(tab, () => {
    const { solids } = window.pad;
    const { clientWidth: w, clientHeight: h } = solids.canvas;
    const r = solids.canvas.getBoundingClientRect();
    for (let x = 20; x < w; x += 10) if (solids.json(solids.x.solid_pick(x, h / 2))) return [r.left + x + 6, r.top + h / 2];
    return null;
  });
  check(hit, '3D: the solid lies across the middle of its view');
  if (hit) await tab.click(...hit);
  const named = await says(tab, /place 1:/);
  check(/Part 1, place 1: (the top|the bottom|edge \d of its path)/.test(named), `3D: a tap names a face as it is seen: ${named}`);
  check(/0\.052524 m³, measured on the exact surfaces/.test(named), '3D: and the part is told in full');
  check(/The solid passed its checks/.test(named), '3D: the check is said apart from the measure');
  const [, blue] = await on(tab, painted);
  check(blue > 0.001, `3D: the picked face is painted (${blue.toFixed(4)} of the view)`);

  // Moved out of sight, the key `z` brings the picked part back, or with none picked every one (V190, V423).
  await on(tab, () => window.pad.solids.move(1, 5000, 0));
  const [none] = await on(tab, painted);
  check(none < 0.001, `3D: moved aside nothing is seen (${none.toFixed(3)} of the view)`);
  await on(tab, press, 'z');
  const [all] = await on(tab, painted);
  check(all > 0.05, `3D: z shows every part (${all.toFixed(3)} of the view)`);

  // A fault in the module: it is said, a fresh one shows the parts again, and the drawing is untouched. One that stops on
  // the same book again waits for the next change.
  const fault = () => {
    const { solids, pad } = window.pad;
    const [was, book] = [solids.x, pad.book()];
    try {
      was.io_reserve(-1); // more than there is: the module traps
    } catch (e) {
      return [e instanceof WebAssembly.RuntimeError, solids.x === null, pad.book() === book, document.getElementById('toast').textContent].join();
    }
    return 'no fault';
  };
  check((await on(tab, fault)) === 'true,true,true,3D stopped and opens again; the drawing is as it was', '3D: a fault is said, and the drawing is untouched');
  check(/0\.052524/.test(await says(tab, /0\.052524/)), '3D: after a fault a fresh module shows the part again');
  const [fresh] = await on(tab, painted);
  check(fresh > 0.002, `3D: and it is painted (${fresh.toFixed(4)} of the view)`);
  check(/stopped again/.test(await on(tab, fault)), '3D: a second fault on the same drawing is said too');
  check(/after the next change/.test(await on(tab, facts)), '3D: and 3D waits for a change');
  await on(tab, press, '=');
  await on(tab, () => window.pad.solids.changed());
  check(/0\.052524/.test(await says(tab, /0\.052524/)), '3D: which opens it again');

  // What was made is kept, and the mode with it.
  await wait(600);
  await tab.open(url());
  await ready(tab);
  const back = await says(tab, /0\.052524/);
  check(/0\.052524/.test(back), `3D: a reload opens 3D with its solid: ${back}`);
  await list(tab);
  check((await on(tab, keptNames)) === 'Street', '3D: a reload has the kept view');
  await go(tab, 'design');
  const two = await on(tab, inSight);
  check(['pad', 'bar'].every((id) => two.includes(id)) && !two.includes('solid'), `3D: 2D has the whole window again: ${two}`);
  // A tall window is no other case: 3D has all of it too.
  await tab.size(500, 900);
  // The switch goes to its place with the next frame; a hand is slower than that, a check is not.
  await on(tab, () => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))));
  await go(tab, '3d');
  await until(tab, whole, (w) => w.join(' ') === '500,900 500,900', '3D: a tall window is whole too');
  await go(tab, 'design'); // the next tab opens in the mode this one leaves, and is to open 3D only when told
  solidReport = { painted: +any.toFixed(3) };

  // A program asks for a place in the solids where there are none, so that nothing has brought the module yet: the first answer says
  // wait, and the module comes for it.
  await on(tab, () => void (window.pad.send({ do: 'run', id: 'select_all' }), window.pad.send({ do: 'run', id: 'delete' })));
  const live = () => JSON.parse(window.pad.pad.book()).parts.filter((p) => !p.meta.deleted).length;
  await until(tab, live, (n) => n === 0, '3D: the solid is deleted in 2D');
  await wait(600);
  const early = await browser.tab();
  await early.still();
  await early.open(url());
  await ready(early);
  const asks = () => {
    try {
      return JSON.stringify(window.pad.pad.call({ id: 'rectangle', args: { corners: [[0, 0], [10, 10]] }, checks: [{ empty: [1e6, 0, 0] }] }));
    } catch (e) {
      return `refused: ${e.message}`;
    }
  };
  const soon = await on(early, asks);
  check(/still loading/.test(soon), `3D: a place asked for too early is told to wait: ${soon.slice(0, 200)}`);
  await until(early, asks, (t) => !/still loading|refused/.test(t), '3D: asked again it is told');
  await early.close();

  // A browser that cannot paint 3D says so, and the drawing goes on in 2D.
  const plain = await browser.tab();
  await plain.still();
  await plain.open(url());
  await ready(plain);
  await on(plain, () => {
    window.faults = [];
    addEventListener('error', (e) => window.faults.push(e.message));
    const real = HTMLCanvasElement.prototype.getContext;
    HTMLCanvasElement.prototype.getContext = function (kind, ...rest) {
      return kind === 'webgl2' ? null : real.call(this, kind, ...rest);
    };
  });
  await hands(plain, '3d');
  const said = await says(plain, /did not open/);
  check(/3D did not open/.test(said), `3D: without WebGL2 the page says so: ${said}`);
  await on(plain, send, { do: 'new_figure', name: 'Still drawing' });
  await wait(200);
  const faults = await on(plain, () => window.faults);
  check(!faults.length, `3D: without WebGL2 nothing else breaks: ${faults[0]}`);
} finally {
  await close();
}
