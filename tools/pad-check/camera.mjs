// A view of 3D as a camera (4.3), by hand in its list: the lens, upright lines, the format with its frame, and the layers it leaves
// out; and all of it kept with the view.

import { check } from './common.mjs';
import { hands, on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => window.pad.pad.commit(window.pad.pad.call({ id, args }));
const last = () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Room').items.at(-1).meta.id;
const middle = (selector, text) => {
  const b = [...document.querySelectorAll(selector)].find((b) => !text || b.textContent === text)?.getBoundingClientRect();
  return b && [b.x + b.width / 2, b.y + b.height / 2];
};
const press = async (tab, selector, text) => tab.click(...(await until(tab, middle, Boolean, `camera: ${selector} ${text ?? ''} is there`, selector, text)));
/** The keys of one row of the view's list, the ones that are on with a star. */
const row = (label) => [...document.querySelectorAll(`#views [aria-label="${label}"] button`)].map((b) => b.textContent + (b.ariaPressed === 'true' ? '*' : '')).join();
const reads = (tab, label, want) => until(tab, row, (is) => is === want, `camera: ${label} reads ${want}`, label);
const camera = () => window.pad.solids.camera(window.pad.solids.eye);
/** Where the frame of the picture is painted along the middle line of the view, as shares of its width, and how much is covered at all. */
const painted = () => {
  const { solids } = window.pad;
  const { gl } = solids;
  solids.draw();
  const [w, h] = [gl.drawingBufferWidth, gl.drawingBufferHeight];
  const px = new Uint8Array(w * h * 4);
  gl.readPixels(0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, px);
  const frame = [];
  let all = 0;
  for (let i = 0; i < w * h; i++) if (px[4 * i + 3] === 255) all++;
  for (let x = 0; x < w; x++) {
    let high = 0;
    for (let y = 0; y < h; y++) if (Math.abs(px[4 * (y * w + x) + 3] - 127.5) < 2) high++;
    if (high >= h - 2) frame.push(x);
  }
  return { w, h, frame, all, error: gl.getError() };
};

try {
  const tab = await browser.tab();
  await tab.size(1200, 800);
  await tab.still();
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Room' });
  for (const [name, corners] of [['Wall', [[0, 2000], [4000, 2300]]], ['Roof', [[0, 0], [4000, 1500]]]]) {
    await on(tab, call, 'rectangle', { corners });
    await on(tab, call, 'extrude', { outline: await on(tab, last), depth: 2700, holes: [], name });
    const part = await on(tab, () => JSON.parse(window.pad.pad.book()).parts.at(-1).meta.id);
    await on(tab, call, 'describe', { part, layer: name });
  }
  await hands(tab, '3d');
  await until(tab, () => window.pad.solids.rows.length, (n) => n === 2, 'camera: both stand');
  await press(tab, '.view-key');
  await press(tab, '#views [aria-label=From] button', 'Perspective');
  // One key tells the camera, and opens what sets it.
  await reads(tab, 'Camera', '28 mm');
  await reads(tab, 'Lens', '');
  await press(tab, '#views [aria-label=Camera] .fold');
  await reads(tab, 'Lens', '18,24,28*,35,50,85,Upright');
  await reads(tab, 'Format', 'Window*,3:2,16:9,Square');
  const eye = (name) => [...document.querySelectorAll('#layers .layer')].find((r) => r.ariaLabel === name)?.querySelector('.eye').title.split('.')[0];
  const says = (want, name) => until(tab, eye, (t) => t === `${name}: ${want}`, `camera: the eye of ${name} says ${want}`, name);
  const opens = (name) => on(tab, (name) => [...document.querySelectorAll('#layers .layer')].find((r) => r.ariaLabel === name).querySelector('.eye').click(), name);
  const leaves = (want) => until(tab, () => window.pad.solids.camera(window.pad.solids.eye).without.length, (n) => n === want, `camera: the view leaves out ${want}`);
  await leaves(0);
  const usual = await on(tab, painted);
  check(usual.error === 0 && usual.frame.length === 0, `camera: as wide as the window it has no frame: ${JSON.stringify(usual)}`);

  await press(tab, '#views [aria-label=Lens] button', '50');
  await reads(tab, 'Lens', '18,24,28,35,50*,85,Upright');
  const long = await on(tab, painted);
  check(long.all > 1.5 * usual.all, `camera: from the same place a long lens shows things larger: ${long.all} after ${usual.all}`);
  check((await on(tab, () => document.querySelector('.view-key').textContent)) === 'Perspective, changed', 'camera: its name says that it is another');
  await press(tab, '#views [aria-label=Lens] button', 'Upright');
  await reads(tab, 'Lens', '18,24,28,35,50*,85,Upright*');
  await press(tab, '#views [aria-label=Format] button', 'Square');
  await reads(tab, 'Format', 'Window,3:2,16:9,Square*');
  await reads(tab, 'Camera', '50 mm · upright · Square');
  const square = await on(tab, painted);
  const [left, right] = [square.frame[0], square.frame.at(-1)];
  check(square.error === 0 && Math.abs(right - left + 1 - square.h) <= 2 && Math.abs(left + right + 1 - square.w) <= 2, `camera: a square frame in the middle: ${JSON.stringify(square)}`);
  // The eye of a layer in 3D hides it in the model, and so in all its views (V555); a drawing of one's own keeps what it shows.
  const layers = () => on(tab, () => (window.pad.chrome.lists.on || window.pad.chrome.lists.toggle(), window.pad.chrome.lists.pick('layers')));
  const shut = () => on(tab, () => window.pad.chrome.lists.toggle());
  const hidden = () => JSON.parse(window.pad.pad.book()).layers.filter((l) => l.hidden).length;
  await layers();
  await until(tab, () => document.querySelector('#layers .f-head span').textContent, (t) => t === 'in 3D', 'camera: the title of the layers says where they hide');
  await says('Shown', 'Roof');
  await opens('Roof');
  await says('Faded in every drawing', 'Roof');
  await opens('Roof');
  await says('Hidden in the model and its views', 'Roof');
  check((await on(tab, hidden)) === 1, 'camera: hidden in the model');
  await leaves(0);
  check((await on(tab, painted)).all < square.all, 'camera: and not painted');
  await opens('Roof');
  await says('Shown', 'Roof');
  await shut();

  // Kept, the view is a scene with all of its camera, and there the eye hides in it alone.
  const keeps = async (name) => {
    await press(tab, '#views .keep');
    await tab.type(name);
    await on(tab, () => document.activeElement.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true })));
    return until(tab, (name) => JSON.parse(window.pad.pad.book()).eyes?.find((e) => e.name === name), Boolean, `camera: ${name} is kept`, name);
  };
  await keeps('Garden');
  await layers();
  await until(tab, () => document.querySelector('#layers .f-head span').textContent, (t) => t === 'in 3D: Garden', 'camera: the title of the layers names the scene');
  await opens('Roof');
  await says('Faded in every drawing', 'Roof');
  await opens('Roof');
  await says('Hidden in this scene', 'Roof');
  await leaves(1);
  check((await on(tab, hidden)) === 0, 'camera: the model still shows it');
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(`${process.env.SHOT}.png`, Buffer.from(await tab.shot(), 'base64'));
  await shut();
  const kept = await keeps('Terrace');
  check(kept.stand.lens === 50 && kept.stand.upright && kept.stand.format?.join() === '1,1' && kept.without?.length === 1, `camera: with its lens, format and layers: ${JSON.stringify(kept)}`);
  await press(tab, '#views [aria-label=From] button', 'Perspective');
  await leaves(0);
  await reads(tab, 'Lens', '18,24,28*,35,50,85,Upright');
  await press(tab, '#views [aria-label="The next scene"]');
  await press(tab, '#views [aria-label="The next scene"]');
  await leaves(1);
  await reads(tab, 'Format', 'Window,3:2,16:9,Square*');
  check((await on(tab, camera)).lens === 50, 'camera: the kept view has its lens again');

  await layers();
  await says('Hidden in this scene', 'Roof');
  await opens('Roof');
  await leaves(0);
  await says('Shown', 'Roof');
  check((await on(tab, () => JSON.parse(window.pad.pad.book()))).sheets.every((s) => !s.head.without), 'camera: no drawing hides it for that');
  await on(tab, () => window.pad.chrome.lists.toggle());
  await press(tab, '#views [aria-label=Lens] button', '35');
  await until(tab, () => document.querySelector('.view-key').textContent, (t) => t === 'Perspective, changed', 'camera: through another lens it is not the kept view');
  await press(tab, '#views [aria-label=From] button', 'Top');
  await reads(tab, 'Lens', '18,24,28,35,50,85,Upright');
  check((await on(tab, () => [...document.querySelectorAll('#views [aria-label=Lens] button')].at(-1).disabled)) === true, 'camera: a parallel view has no upright lines to keep');

  // Kept by a call and looked from in one breath, before 3D has read the book again: it is there, and not taken for one that is gone.
  const at = await on(tab, () => {
    const { pad, solids, windows } = window.pad;
    pad.commit(pad.call({ id: 'view', args: { kept: 'Gate', stand: { middle: [0, 0, 0], turn: -90, tilt: 90, height: 8000 } } }));
    solids.changed();
    windows.show(solids.eye, { kept: 'Gate' });
    return solids.eye.kept;
  });
  check(at === 'Gate', `camera: a view is looked from as soon as it is kept: ${at}`);
} finally {
  await close();
}
