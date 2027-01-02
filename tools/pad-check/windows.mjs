// The parts of Ludwig's window in a real browser (W3b, W3c): the view key, the five set-ups, another drawing and 3D
// views beside the one worked on, the double tap, the lines between them, and a reload.

import { AXONOMETRIC, PERSPECTIVE, righted, swapped } from '../../apps/pad/setup.js';
import { check } from './common.mjs';
import { drawing, hands, on, ready, served, until } from './page.mjs';

// Where 3D lies in a set-up that is chosen (V615), and two views that change places (V616).
const plan = { sheet: 'plan' }, front = { sheet: 'front' }, solid = { place: PERSPECTIVE }, above = { place: 0 }, home = { kept: 'Home' };
const lie = (setup, ...parts) => setup.parts.length === parts.length && setup.parts.every((p, i) => p === parts[i]);
const pair = righted({ shape: 'beside', parts: [solid, plan], worked: 1 });
check(lie(pair, plan, solid) && pair.worked === 0, 'windows: of two side by side 3D is the right one, and the drawing stays the one worked on');
check(lie(righted({ shape: 'four', parts: [plan, front, above, home], worked: 1 }), plan, home, front, above), 'windows: of four it lies at the top right, one that was turned before one from above');
check(lie(righted({ shape: 'above', parts: [solid, plan], worked: 1 }), solid, plan), 'windows: of two stacked each stays');
const turned = swapped({ shape: 'three', parts: [plan, solid, front], worked: 0 }, 0, 2);
check(lie(turned, front, solid, plan) && turned.worked === 2, 'windows: two that change places, and the drawing worked on is the same');

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
/** The parts in sight: each name, the one worked on starred, and its box. */
const parts = () => {
  const { windows } = window.pad;
  if (windows.parts.some((p) => !p.box)) return 'not laid out: ' + window.faults;
  return windows.parts.map((p) => `${windows.name(p)}${p === windows.worked ? '*' : ''} ${p.box.join()}`).join(' | ');
};
/** The middle of what the selector finds, or of the button of that text inside it. */
const middle = (selector, text) => {
  const all = [...document.querySelectorAll(selector)].filter((e) => e.checkVisibility());
  const found = text ? all.find((e) => e.textContent === text) : all[0];
  if (!found) throw new Error(`no ${selector} ${text ?? ''} in sight, but ${all.map((e) => e.textContent).join(' | ')}; ${window.pad.windows.parts.length} parts`);
  const r = found.getBoundingClientRect();
  return [r.x + r.width / 2, r.y + r.height / 2];
};
const press = async (tab, ...what) => tab.click(...(await on(tab, middle, ...what)));
const rectangle = (corners) => window.pad.pad.commit(window.pad.pad.call({ id: 'rectangle', args: { corners } }));
const shown = () => document.getElementById('views').classList.contains('on');
/** How many px of each other drawing are neither desk nor paper, and of each 3D view hold a solid. */
const painted = () => {
  const { windows, solids } = window.pad;
  const other = windows.panes.filter((p) => p.part).map(({ canvas }) => {
    const px = canvas.getContext('2d').getImageData(0, 0, canvas.width, canvas.height).data;
    let n = 0;
    for (let i = 0; i < px.length; i += 4) if (px[i + 3] && px[i] + px[i + 1] + px[i + 2] < 300) n++;
    return n;
  });
  if (!solids.on || !solids.gl) return { other, solid: [] };
  solids.draw();
  const { gl, canvas } = solids;
  const k = canvas.width / canvas.clientWidth;
  const solid = solids.views.map(({ box: [x, y, w, h] }) => {
    const [pw, ph] = [Math.floor(w * k), Math.floor(h * k)];
    const px = new Uint8Array(pw * ph * 4);
    gl.readPixels(Math.ceil(x * k), canvas.height - Math.floor((y + h) * k), pw, ph, gl.RGBA, gl.UNSIGNED_BYTE, px);
    let n = 0;
    for (let i = 3; i < px.length; i += 4) if (px[i] === 255) n++;
    return n;
  });
  return { other, solid };
};

try {
  const tab = await browser.tab();
  await tab.still();
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  await on(tab, () => {
    window.faults = [];
    addEventListener('error', (e) => window.faults.push(e.message));
    addEventListener('unhandledrejection', (e) => window.faults.push(String(e.reason)));
  });
  await on(tab, send, { do: 'run', id: 'line_weights' }); // lines as thick as they print, so that their ink can be counted
  await on(tab, send, { do: 'new_figure', name: 'Plan' });
  await on(tab, send, { do: 'new_figure', name: 'Frame' });
  await on(tab, rectangle, [[0, 0], [1200, 1450]]);
  await on(tab, () => {
    const { pad } = window.pad;
    const item = JSON.parse(pad.book()).sheets.find((s) => s.head.name === 'Frame').items[0].meta.id;
    pad.commit(pad.call({ id: 'extrude', args: { outline: item, depth: 90 } }));
  });
  await on(tab, send, { do: 'home' });
  await until(tab, parts, (p) => p === 'Frame* 0,0,1200,800', 'windows: one view at first');

  // The key names the view; a tap opens its menu, and a set-up of it puts 3D beside the drawing.
  await press(tab, '.view-key');
  check(await on(tab, shown), 'windows: a tap opens it');
  await press(tab, '[data-shape=beside]');
  await until(tab, parts, (p) => p === 'Frame* 0,0,600,800 | Perspective 600,0,600,800', 'windows: two side by side, the drawing and 3D');
  await until(tab, painted, (p) => p.solid[0] > 1000, 'windows: the solid is in the part beside the drawing');
  check(await on(tab, () => document.getElementById('pad').checkVisibility({ visibilityProperty: true })), 'windows: the drawing stays in sight');
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(`${process.env.SHOT}-2.png`, Buffer.from(await tab.shot(), 'base64'));

  // Another drawing in place of 3D: a press on it works on it, and each keeps its place.
  await press(tab, '#views .ib');
  await press(tab, '.view-key', 'Perspective');
  await on(tab, drawing, 'Plan');
  await until(tab, parts, (p) => p === 'Frame* 0,0,600,800 | Plan 600,0,600,800', 'windows: a part shows another drawing');
  await tab.click(900, 500);
  await until(tab, parts, (p) => p === 'Frame 0,0,600,800 | Plan* 600,0,600,800', 'windows: a press on it works on it');
  await until(tab, painted, (p) => p.other[0] > 100, 'windows: the one before is still painted in its part');
  check((await on(tab, () => window.pad.pad.chrome().sheet)) === (await on(tab, () => window.pad.windows.worked.sheet)), 'windows: the pad works on the same drawing');
  await tab.click(300, 700);
  await until(tab, parts, (p) => p === 'Frame* 0,0,600,800 | Plan 600,0,600,800', 'windows: and back');

  // Four parts: a change by hand is in every one of them after the next frame.
  await press(tab, '.view-key', 'Plan');
  await press(tab, '[data-shape=four]');
  const four = 'Frame 0,0,600,400 | Perspective 600,0,600,400 | Plan* 0,400,600,400 | Top 600,400,600,400';
  await until(tab, parts, (p) => p === four, 'windows: four, 3D at the top right');
  // A view goes to another's place by its name (V616); a drop in its own place or Escape on the way leaves it.
  const [px, py] = await on(tab, middle, '.view-key', 'Plan');
  await tab.drag([px, py], [px + 300, py - 380]);
  const moved = 'Frame 0,0,600,400 | Plan* 600,0,600,400 | Perspective 0,400,600,400 | Top 600,400,600,400';
  await until(tab, parts, (p) => p === moved, 'windows: dragged onto another view the two change places');
  check(!(await on(tab, shown)), 'windows: and no menu opens');
  await tab.drag(await on(tab, middle, '.view-key', 'Plan'), [900, 200]);
  await until(tab, parts, (p) => p === moved, 'windows: dropped on itself it stays');
  await tab.drag(await on(tab, middle, '.view-key', 'Perspective'), [900, 200]);
  await until(tab, parts, (p) => p === four, 'windows: and back');
  await new Promise((r) => setTimeout(r, 450)); // longer than between the two taps of a double one
  await press(tab, '.view-key', 'Plan');
  // The fourth is the drawing Top, as every project has it. From here on 3D is there, seen from above: two 3D views to tell apart.
  check((await on(tab, () => window.pad.windows.parts[3].sheet)) !== undefined, 'windows: the fourth is the drawing Top');
  await on(tab, () => window.pad.windows.show(window.pad.windows.parts[3], { place: 0 }));
  await until(tab, parts, (p) => p === four, 'windows: and 3D from above is called so too');
  await on(tab, drawing, 'Frame');
  await until(tab, parts, (p) => p === four.replace('Plan', 'Frame'), 'windows: one drawing in two parts, each from its own place');
  await on(tab, () => window.pad.windows.work(0));
  const before = await until(tab, painted, (p) => p.other[0] > 100 && p.solid.every((n) => n > 1000), 'windows: all four are painted');
  await tab.click(200, 60);
  await tab.click(400, 330);
  await on(tab, send, { do: 'finish' });
  await until(tab, painted, (p) => p.other[0] > before.other[0] + 50, 'windows: a line drawn by hand is in the other part');
  check((await on(tab, () => window.pad.solids.meshes.size)) === 1, 'windows: two 3D views share one upload of the solid');
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(`${process.env.SHOT}-4.png`, Buffer.from(await tab.shot(), 'base64'));

  // An agent opens the sheet of another part: that part is worked on, and each keeps what it shows.
  await press(tab, '.view-key', 'Frame');
  await on(tab, drawing, 'Plan');
  const now = await until(tab, parts, (p) => p === four.replace('| Plan*', '| Frame').replace('Frame ', 'Plan* '), 'windows: another drawing in the first part');
  const opens = (name) => {
    const { pad, send } = window.pad;
    send({ do: 'ai', follow: true });
    pad.answer(JSON.stringify({ ask: 'read', known: null, on: pad.chrome().sheets.find((s) => s.name === name).id }));
  };
  await on(tab, opens, 'Frame');
  await until(tab, parts, (p) => p === now.replace('Plan*', 'Plan').replace('| Frame', '| Frame*'), 'windows: an agent works in the part that shows its sheet');
  await on(tab, opens, 'Plan');
  await until(tab, parts, (p) => p === now, 'windows: and back');
  await on(tab, drawing, 'Frame');
  await until(tab, parts, (p) => p === four.replace('Plan*', 'Frame').replace('Frame ', 'Frame* '), 'windows: as before');

  // A 3D view is turned where it lies: the tool and the other views stay.
  const looks = () => window.pad.solids.views.map((v) => [...v.looks].join());
  const [one, two] = await on(tab, looks);
  await tab.turn([900, 300], [980, 320]);
  await until(tab, looks, ([a, b]) => a !== one && b === two, 'windows: the right button turns the 3D view under it alone').then((l) => l, () => null);
  check((await on(tab, () => window.pad.pad.chrome().tool)) === 'line', 'windows: and the tool in hand stays');
  // The zoom keys are for the view last touched (V190): here a 3D one, and a window is drawn over it.
  const held = () => Boolean(window.pad.solids.waits);
  const z = async (...then) => {
    await on(tab, () => void window.pad.send({ do: 'run', id: 'zoom' }));
    await until(tab, held, (s) => s, 'windows: Zoom waits over a 3D view as well');
    for (const key of then) await tab.key(key);
  };
  const flat = await on(tab, () => window.pad.pad.chrome().zoom);
  await tab.key('z');
  await until(tab, looks, ([a, b]) => a !== one && b === two, 'windows: the key Z shows all of the solids at once, in the view last touched');
  check(!(await on(tab, held)), 'windows: and waits for nothing');
  await z('e');
  const [fitted, other] = await until(tab, looks, ([, b]) => b === two, 'windows: Zoom and E show all of the solids');
  await until(tab, held, (s) => !s, 'windows: and Z is done');
  await z();
  await tab.drag([760, 150], [960, 300]);
  const [near] = await until(tab, looks, ([a, b]) => a !== fitted && b === other, 'windows: a window drawn over a 3D view fills it');
  await until(tab, () => [window.pad.solids.waits, document.querySelectorAll('.eye .frame').length].join(), (s) => s === 'false,0', 'windows: and is gone then');
  await z('h');
  await until(tab, looks, ([a, b]) => a === fitted && a !== near && b === other, 'windows: Z H goes home');
  await z('p');
  await until(tab, looks, ([a, b]) => a === near && b === other, 'windows: Z P goes back to the view before');
  await z('h');
  await until(tab, looks, ([a]) => a === fitted, 'windows: and home again');
  await z();
  await tab.key('Escape');
  await until(tab, held, (s) => !s, 'windows: Escape lets a 3D view go');
  check((await on(tab, () => window.pad.pad.chrome().zoom)) === flat, 'windows: the drawings stay as they were');

  await on(tab, () => window.pad.windows.work(0)); // 3D was touched, and in hand (follows.mjs)

  // The lines between the parts: a drag sizes them, a double tap puts them back.
  await tab.drag([600, 200], [680, 200]);
  await until(tab, parts, (p) => p.startsWith('Frame* 0,0,680,400 | Perspective, turned 680,0,520,400'), 'windows: a drag of the upright line sizes the parts');
  await tab.drag([300, 400], [300, 500]);
  await until(tab, parts, (p) => p.startsWith('Frame* 0,0,680,500'), 'windows: and of the level one');
  // Each edge goes its own way: the row below kept its places, and moves alone too (V187).
  const wide = () => window.pad.windows.parts.map((p) => p.box.join()).join(' ');
  const lies = (boxes, is) => until(tab, wide, (b) => b === boxes, `windows: ${is}`);
  await lies('0,0,680,500 680,0,520,500 0,500,600,300 600,500,600,300', 'the row below stays where it was');
  await tab.drag([600, 650], [300, 650]);
  await lies('0,0,680,500 680,0,520,500 0,500,300,300 300,500,900,300', 'and its edge moves alone');
  check((await on(tab, () => JSON.parse(localStorage['ludwig.window/1']).now.below)) === 1 / 4, 'windows: the edges are kept');
  await tab.drag([300, 650], [675, 650]);
  await lies('0,0,680,500 680,0,520,500 0,500,680,300 680,500,520,300', 'near the edge above it catches into one line');
  await tab.drag([680, 500], [600, 400]);
  await lies('0,0,600,400 600,0,600,400 0,400,600,400 600,400,600,400', 'where the lines cross both move');
  await tab.drag([900, 400], [900, 300]);
  await lies('0,0,600,400 600,0,600,300 0,400,600,400 600,300,600,500', 'the level line moves in two pieces as well');
  await tab.drag([600, 600], [500, 600]);
  await lies('0,0,500,400 500,0,700,300 0,400,500,400 500,300,700,500', 'and the upright one is whole then');
  const { twice } = tab;
  await on(tab, () => document.querySelectorAll('.edge').forEach((e) => e.dispatchEvent(new MouseEvent('dblclick'))));
  await until(tab, parts, (p) => p.startsWith('Frame* 0,0,600,400'), 'windows: a double tap puts a line back');

  // Two taps on a key give its part the whole window, and two more the set-up before.
  let all = await on(tab, parts);
  await twice(...(await on(tab, middle, '.view-key', 'Top')));
  await until(tab, parts, (p) => p === 'Top 0,0,1200,800', 'windows: two taps give 3D the whole window');
  check((await on(tab, () => window.pad.pad.chrome().modes.find((m) => m.on).id)) === 'design', 'windows: and the keys stay with 3D alone (V411)');
  await twice(...(await on(tab, middle, '.view-key')));
  await until(tab, parts, (p) => p === all, 'windows: and two more bring the set-up back');
  await until(tab, () => window.pad.pad.chrome().modes.find((m) => m.on).id, (m) => m === 'design', 'windows: in 2D');
  await hands(tab, '3d');
  await until(tab, parts, (p) => p === all.replace('*', ''), 'windows: 3D is in hand where it is in sight, and the views stay');
  await hands(tab, 'design');
  await until(tab, parts, (p) => p === all, 'windows: and the drawing');
  await twice(...(await on(tab, middle, '.view-key', 'Frame')));
  await until(tab, parts, (p) => p === 'Frame* 0,0,1200,800', 'windows: two taps give the drawing the whole window');
  await hands(tab, '3d');
  await until(tab, parts, (p) => p === 'Top 0,0,1200,800', 'windows: from one view 3D has the whole window, as it was last in hand');
  await hands(tab, 'design');
  await until(tab, parts, (p) => p === 'Frame* 0,0,1200,800', 'windows: and the drawing');
  await twice(...(await on(tab, middle, '.view-key')));
  await until(tab, parts, (p) => p === all, 'windows: and the set-up is there still');

  // Custom: a set-up of one's own from the window as it is, changed in its picture, named, offered or not, and used again.
  await press(tab, '.view-key', 'Top');
  await press(tab, '#views button', 'Own …');
  await press(tab, '#view-sets button', 'New set-up');
  const pickIn = async (i, text) =>
    on(tab, (i, text) => {
      const list = document.querySelectorAll('.view-plan select')[i];
      list.value = [...list.options].find((o) => o.text === text).value;
      list.dispatchEvent(new Event('change'));
    }, i, text);
  await until(tab, () => document.querySelectorAll('.view-plan select').length, (n) => n === 4, 'windows: the manager shows the set-up being made');
  await on(tab, () => document.querySelector('#view-sets .row [aria-label="Three, one large"]').click());
  await pickIn(1, '3D: Front');
  await pickIn(2, 'Plan');
  const mine = 'Frame* 0,0,800,800 | Front 800,0,400,400 | Plan 800,400,400,400';
  await until(tab, parts, (p) => p === mine, "windows: a set-up of one's own shows as it is changed");
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(`${process.env.SHOT}-sets.png`, Buffer.from(await tab.shot(), 'base64'));
  await on(tab, () => {
    const name = document.querySelector('#view-sets .field input');
    name.focus();
    name.value = 'Detailing';
    name.blur();
  });
  await on(tab, () => document.querySelector('#view-sets [title="The view key offers Two, stacked"]').click());
  await press(tab, '#view-sets .ib');
  await press(tab, '.view-key', 'Front');
  const offered = () => [...document.querySelectorAll('#views [aria-label=Window] button')].filter((b) => b.checkVisibility()).map((b) => (b.dataset.shape ?? b.textContent) + (b.ariaPressed === 'true' ? '*' : '')).join();
  await until(tab, offered, (o) => o === 'one,beside,three,four,Detailing*,Own …', 'windows: the view key offers what the manager says');
  await on(tab, () => dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', cancelable: true })));
  check(!(await on(tab, shown)), 'windows: Escape closes the list');
  await tab.drag([800, 200], [680, 200]);
  await press(tab, '.view-key', 'Front');
  await press(tab, '[data-shape=four]');
  await until(tab, parts, (p) => p.split(' | ').length === 4, 'windows: another set-up');
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(`${process.env.SHOT}-menu.png`, Buffer.from(await tab.shot(), 'base64'));
  await until(tab, () => window.pad.windows.keys.menu.held === false, Boolean, 'windows: the menu goes along once the press is over');
  await press(tab, '#views button', 'Detailing'); // the menu is open still
  await until(tab, parts, (p) => p === 'Frame* 0,0,680,800 | Front 680,0,520,400 | Plan 680,400,520,400', "windows: and one's own again, as wide as it was made");

  all = await on(tab, parts);
  // A small window shows one part.
  await tab.size(500, 800);
  await until(tab, parts, (p) => p === 'Frame* 0,0,500,800', 'windows: a narrow window shows the part worked on');
  await tab.size(1200, 800);
  await until(tab, parts, (p) => p === all, 'windows: a wide one all of them again');

  await on(tab, () => new Promise((r) => setTimeout(r, 600)));
  const faults = await on(tab, () => window.faults);
  check(!faults.length, `windows: nothing breaks: ${faults[0]}`);
  await tab.open(url());
  await ready(tab);
  await until(tab, parts, (p) => p === all, 'windows: the set-up is there after a reload');
  await press(tab, '.view-key', 'Front');
  check(/Detailing\*/.test(await on(tab, offered)), "windows: and one's own with it");
  await on(tab, () => dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', cancelable: true })));

  // A program sets the views by the names of what they show, and asks what is in sight.
  await on(tab, send, { do: 'ai', follow: true });
  const views = (asked) => JSON.parse(window.pad.answer(JSON.stringify({ ask: 'views', ...asked })));
  const { Frame, Plan } = await on(tab, () => Object.fromEntries(window.pad.pad.chrome().sheets.map((s) => [s.name, s.id])));
  const says = async (asked, shape, show, what) => {
    const got = await on(tab, views, asked);
    check(!got.note && got.shape === shape && got.show?.join() === show.join(), `windows: ${what}: ${JSON.stringify(got)}`);
  };
  await says({}, 'three', [Frame, 'Front', Plan], 'a program reads what is in sight');
  await says({ shape: 'four', show: [Frame, 'perspective'] }, 'four', [Frame, 'Perspective', 'Front', Plan], 'it has the window show four views');
  await until(tab, parts, (p) => p === 'Frame* 0,0,600,400 | Perspective 600,0,600,400 | Front 0,400,600,400 | Plan 600,400,600,400', 'windows: the four it named');
  await until(tab, painted, (p) => p.solid.length === 2 && p.solid.every((n) => n > 1000), 'windows: and the solid is in both 3D ones');
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(`${process.env.SHOT}-asked.png`, Buffer.from(await tab.shot(), 'base64'));
  await says({ show: ['Top'] }, 'one', ['Top'], 'one alone, in 3D');
  await until(tab, parts, (p) => p === 'Top 0,0,1200,800', 'windows: the whole window is 3D');
  await says({ show: [Plan, Frame] }, 'beside', [Plan, Frame], 'and two drawings again');
  await until(tab, parts, (p) => p === 'Plan 0,0,600,800 | Frame* 600,0,600,800', 'windows: the open one is worked on where it lies');
  const numbers = await on(tab, () => window.pad.pad.chrome().views.filter((v) => ['axonometric', 'perspective'].includes(v.id)).map((v) => v.place));
  check(numbers.join() === [AXONOMETRIC, PERSPECTIVE].join(), `windows: the page calls a turned view by the numbers of the table: ${numbers}`);
  check((await on(tab, views, { show: ['Left'] })).refused?.code === 'no_view', 'windows: a view there is none of is refused');
  for (const show of [[null], [Plan, null], [4], ['']]) {
    const { refused } = await on(tab, views, { show });
    check(refused?.code === 'no_view' && refused.message.includes('Perspective'), `windows: and so is ${JSON.stringify(show)}, with the names there are: ${refused?.message}`);
  }
  // While the person is in the middle of a line the window stays, and the views come when it ends.
  await on(tab, send, { do: 'pick', tool: 'line' });
  await tab.click(900, 500);
  const waits = await on(tab, views, { show: ['Perspective'] });
  check(waits.note && waits.show?.join() === [Plan, Frame].join(), `windows: the views wait for the person: ${JSON.stringify(waits)}`);
  check((await on(tab, () => window.pad.pad.chrome().ai.views)) === true, 'windows: and the pad says so');
  for (let i = 0; i < 2; i++) await on(tab, send, { do: 'cancel' });
  await until(tab, parts, (p) => p === 'Perspective 0,0,1200,800', 'windows: they come when it has ended');
  // 3D put beside an empty page: a drawing of the model comes there, so that an outline becomes a solid at once (V390).
  await on(tab, () => window.pad.windows.shape('one'));
  await hands(tab, 'design');
  await on(tab, send, { do: 'new_sheet', kind: 'paper', name: 'Empty' });
  await until(tab, parts, (p) => p.startsWith('Empty* 0,0'), 'windows: an empty page alone');
  await on(tab, () => ((window.pad.windows.last = null), window.pad.windows.shape('beside'))); // no pair to come back to
  await until(tab, parts, (p) => /^(?!Empty)[^*|]+\* 0,0,600,800 \| Perspective/.test(p), 'windows: gives way to a drawing of the model beside 3D');
  // So does the page of a new project that opens as the last one was left.
  await on(tab, () => {
    const { pad, windows, send } = window.pad;
    const book = JSON.parse(pad.book());
    const page = book.sheets.find((s) => s.head.name === 'Empty');
    send({ do: 'load', book: JSON.stringify({ ...book, sheets: [page], parts: [] }) });
    windows.start();
  });
  await until(tab, parts, (p) => /^(?!Empty)[^*|]+\* 0,0,600,800 \| Perspective/.test(p), 'windows: a new project beside 3D begins with a drawing');
  // The words at the foot of 3D stand over the command line's window, also where they come after it.
  if (!(await on(tab, () => document.getElementById('line').classList.contains('on')))) await press(tab, '#line-key');
  await tab.open(url());
  await ready(tab);
  await until(tab, () => {
    const [words, line] = ['solid-facts', 'line'].map((id) => document.getElementById(id).getBoundingClientRect());
    return [document.getElementById('solid-facts').textContent, line.width > 0 && words.right > line.left, words.bottom <= line.top].join();
  }, (t) => /^No parts yet.*,true,true$/.test(t), 'windows: no words lie under the command line');
} finally {
  await close();
}
