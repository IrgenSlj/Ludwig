// A sketch over the model (ON5 b): Sketch, pressed in 3D, lays a sheet over the view, and what is under it stands where it stood in 3D.
// The model under it is as it is now while the sketch is in hand; as one turns from it, it keeps what it was drawn over (2.7, V402).

import { check } from './common.mjs';
import { hands, list, on, ready, served, until, wait } from './page.mjs';
import { shaded } from './shade.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  window.pad.chrome.on.fx(pad.commit(pad.call({ id, args }))); // as the page does it for an agent
};
const last = () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.meta.id === window.pad.pad.chrome().sheet).items.at(-1).meta.id;
/** Each sheet's name, a star at the one in hand, and the mode. */
const stands = () => {
  const { sheet, sheets, modes } = window.pad.pad.chrome();
  return `${sheets.map((s) => s.name + (s.id === sheet ? '*' : '')).join()} ${modes.find((m) => m.on)?.id}`;
};
/** How dark the middle of a picture of the window is, by squares of 4 px: the paper over the model only makes it fainter. */
const tones = async (png) => {
  const image = await createImageBitmap(await (await fetch(`data:image/png;base64,${png}`)).blob());
  const [w, h] = [200, 130];
  const g = Object.assign(document.createElement('canvas'), { width: w, height: h }).getContext('2d');
  const k = image.width / innerWidth;
  g.drawImage(image, 200 * k, 140 * k, 800 * k, 520 * k, 0, 0, w, h);
  const px = g.getImageData(0, 0, w, h).data;
  return Array.from({ length: w * h }, (_, i) => px[4 * i] + px[4 * i + 1] + px[4 * i + 2]);
};
const like = (a, b, by = 0) => {
  const pairs = a.map((v, i) => [v, b[i + by]]).filter(([, w]) => w !== undefined);
  const mean = (n) => pairs.reduce((s, p) => s + p[n], 0) / pairs.length;
  const [p, q] = [mean(0), mean(1)];
  const [xy, xx, yy] = pairs.reduce(([xy, xx, yy], [x, y]) => [xy + (x - p) * (y - q), xx + (x - p) ** 2, yy + (y - q) ** 2], [0, 0, 0]);
  return xy / Math.sqrt(xx * yy);
};
const seen = async (tab) => on(tab, tones, await tab.shot());
/** The same without the list, whose rows say more once the model changed. */
const bare = async (tab) => {
  const shows = (is) => (document.getElementById('layers').style.display = is);
  await on(tab, shows, 'none');
  const all = await seen(tab);
  await on(tab, shows, '');
  return all;
};
const steady = () => !window.pad.solids.stale && window.pad.solids.rows.filter((r) => r.places?.length).length;
const under = () => {
  const { places } = window.pad.windows.beneath;
  return [...places.values()].map((p) => (p.wants || !p.seen ? null : p.made));
};

try {
  const tab = await browser.tab();
  await tab.still();
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Room' });
  for (const [name, corners] of [['Wall', [[0, 2000], [4000, 2300]]], ['Post', [[0, 0], [300, 1000]]]]) {
    await on(tab, call, 'rectangle', { corners });
    await on(tab, call, 'extrude', { outline: await on(tab, last), depth: 2700, holes: [], name });
  }
  const before = await on(tab, stands);
  await hands(tab, '3d');
  await until(tab, steady, (n) => n === 2, 'over3d: two solids stand in 3D');
  await shaded(tab);

  // In perspective and in a parallel view.
  for (const [place, what] of [[4, 'a camera'], [3, 'a parallel view']]) {
    await hands(tab, '3d');
    await until(tab, () => window.pad.solids.on, Boolean, 'over3d: 3D is back');
    await on(tab, (place) => window.pad.solids.go(window.pad.solids.eye, place, 0), place);
    await wait(120);
    const was = await seen(tab);
    await on(tab, send, { do: 'mode', mode: 'sketch' });
    await until(tab, stands, (s) => /Sketch \d\* sketch$/.test(s), `over3d: a sketch lies over ${what}`);
    await until(tab, under, (all) => all.length && all.every(Boolean), 'over3d: with the model under it');
    await wait(60);
    const now = await seen(tab);
    const [there, beside] = [like(was, now), like(was, now, 3)];
    check(there > 0.9 && there > beside + 0.05, `over3d: the model stands where it stood, from ${what}: ${there.toFixed(3)}, 12 px beside ${beside.toFixed(3)}`);
    await tab.drag(...Array.from({ length: 16 }, (_, i) => [420 + 20 * i, 380 + 6 * i]));
    await until(tab, () => JSON.parse(window.pad.pad.book()).sheets.at(-1).items.length, (n) => n === 1, 'over3d: one draws on it');
  }

  // The first sketch was left: it has its picture by itself, and a light one.
  const left = await until(tab, () => {
    const sheet = JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Sketch 1');
    return sheet.items.filter((i) => i.body.kind === 'image' && !i.meta.deleted).map((i) => i.body.hash);
  }, (all) => all.length === 1, 'over3d: a sketch that is left keeps what it was drawn over');
  const { type, size } = await on(tab, async (hash) => {
    const { type, size } = await window.pad.windows.painter.pictures.blob(hash);
    return { type, size };
  }, left[0]);
  check(type === 'image/webp' && size < 150_000, `over3d: as a light picture: ${type}, ${size} bytes`);

  // What is behind is kept with the sketch, by the list's key: the model may change, and the sketch shows what it showed.
  await list(tab, 'sketches');
  // No frame comes between this and the change below, as on a slow machine: each has the time it was made at all the same.
  await on(tab, () => void (window.pad.pad.tick = () => 0));
  await on(tab, () => document.querySelector('#layers .keep-behind').click());
  const image = () => JSON.parse(window.pad.pad.book()).sheets.at(-1).items.filter((i) => i.body.kind === 'image' && !i.meta.deleted).length;
  await until(tab, image, (n) => n === 1, 'over3d: what is behind is kept on the sketch');
  await until(tab, () => document.querySelector('.toast')?.textContent ?? '', (s) => !s, 'over3d: what the key said is gone');
  const kept3d = await bare(tab);
  await on(tab, call, 'delete_solid', { parts: ['Post'] });
  await on(tab, () => void delete window.pad.pad.tick);
  await wait(400);
  const still = like(kept3d, await bare(tab));
  check(still > 0.995, `over3d: and stays when the model changes: ${still.toFixed(3)}`);
  // It says that it is older than the model, and one press keeps the model as it is now (7.8).
  const row = () => document.querySelector('#layers [data-behind]').textContent;
  await until(tab, row, (t) => t === 'BackgroundolderAnew', 'over3d: the picture says that it is older');
  if (process.env.SHOT) (await import('node:fs')).writeFileSync(`${process.env.SHOT}-older.png`, Buffer.from(await tab.shot(), 'base64'));
  await until(tab, steady, (n) => n === 1, 'over3d: the post is gone from the model');
  await wait(300);
  await on(tab, () => document.querySelector('#layers [data-behind] .anew').click());
  await until(tab, row, (t) => t === 'Background', 'over3d: made anew, it is as old as the model');
  await until(tab, () => document.querySelector('.toast')?.textContent ?? '', (s) => !s, 'over3d: what the key said is gone again');
  const anew = like(kept3d, await bare(tab));
  check(anew < 0.99 && (await on(tab, image)) === 1, `over3d: and shows the model without the post: ${anew.toFixed(3)}`);
  for (let i = 0; i < 3; i++) await on(tab, send, { do: 'undo' });
  await until(tab, image, (n) => n === 0, 'over3d: undone, the picture is gone and the post is back');
  await on(tab, () => document.getElementById('layers-key').click());
  await until(tab, steady, (n) => n === 2, 'over3d: both solids stand again');
  await wait(300);
  await until(tab, under, (all) => all.length && all.every(Boolean), 'over3d: and are painted under the sketch');
  await wait(60);

  // The model changes: another picture. A mark on the sketch changes nothing under it.
  const [made] = (await on(tab, under)).slice(-1);
  const picture = await seen(tab);
  await on(tab, call, 'delete_solid', { parts: ['Post'] });
  await until(tab, under, (all) => all.at(-1) && all.at(-1) !== made, 'over3d: it follows the model');
  await wait(60);
  const without = like(picture, await seen(tab));
  check(without < 0.98, `over3d: and shows it so: ${without.toFixed(3)}`);
  const [after] = (await on(tab, under)).slice(-1);
  await on(tab, async () => {
    const { Beneath } = await import('./under3d.js');
    const { paint } = Beneath.prototype;
    window.painted = 0;
    Beneath.prototype.paint = function (...how) { return window.painted++, paint.apply(this, how); };
  });
  await tab.drag([420, 480], [500, 500], [580, 490]);
  await wait(300);
  check((await on(tab, under)).at(-1) === after, 'over3d: a mark paints no model anew');
  check((await on(tab, () => window.painted)) === 0, `over3d: nor the same model again: ${await on(tab, () => window.painted)} times`);

  // Of the model the project keeps the place alone.
  const kept = await on(tab, () => window.pad.pad.book().length);
  check(kept < 40000, `over3d: no picture is in the project: ${kept} B`);

  // Back in 2D the drawing from before; a new sketch from 3D is another one, from the list's key too.
  await hands(tab, 'design');
  await until(tab, stands, (s) => s.includes('Room*') && s.endsWith('design'), `over3d: 2D has the drawing again, as before: ${before}`);
  await hands(tab, '3d');
  await until(tab, () => window.pad.solids.on, Boolean, 'over3d: 3D is back');
  await list(tab, 'sketches');
  const press = () => [...document.querySelectorAll('#layers button')].find((b) => b.textContent === 'New sketch')?.click();
  await until(tab, () => [...document.querySelectorAll('#layers button')].some((b) => b.textContent === 'New sketch'), Boolean, 'over3d: the list makes sketches in 3D');
  await on(tab, press);
  await until(tab, stands, (s) => /Sketch 3\* sketch$/.test(s), 'over3d: its key lays another one over the model');

  // Of two views side by side a sketch takes the whole window, and both are back when it is left, by either key and after a reload.
  const parts = () => {
    const { windows } = window.pad;
    return windows.parts.map((p) => windows.name(p) + (p === windows.worked ? '*' : '')).join(' | ');
  };
  await hands(tab, 'design');
  await until(tab, stands, (s) => s.includes('Room*'), 'over3d: the drawing is in hand again');
  await on(tab, () => window.pad.windows.shape('beside'));
  await until(tab, parts, (p) => p === 'Room* | Perspective', 'over3d: the drawing and 3D side by side');
  for (const [mode, back, again] of [['3d', 'Room | Perspective'], ['design', 'Room | Perspective'], ['design', 'Room* | Perspective', true]]) {
    await hands(tab, '3d');
    await until(tab, parts, (p) => p === 'Room | Perspective', 'over3d: 3D is in hand beside the drawing');
    await until(tab, steady, Boolean, 'over3d: and its solids stand');
    await on(tab, send, { do: 'mode', mode: 'sketch' });
    await until(tab, parts, (p) => /^Sketch \d\*$/.test(p), 'over3d: a sketch over it takes the whole window');
    if (again) {
      await wait(400);
      await tab.open(url());
      await ready(tab);
      await until(tab, parts, (p) => /^Sketch \d\*$/.test(p), 'over3d: and has it after a reload');
    }
    await on(tab, send, { do: 'mode', mode });
    await until(tab, parts, (p) => p === back, `over3d: both views are back in ${mode}${again ? ', after a reload too' : ''}`);
  }

  // On a phone the name of the sheet lies clear of the switch.
  await tab.size(390, 844);
  const clear = () => {
    const [a, b] = ['#modes', '.view-key'].map((s) => document.querySelector(s).getBoundingClientRect());
    return b.width > 0 && (a.right <= b.left || a.bottom <= b.top);
  };
  await until(tab, clear, Boolean, 'over3d: on a phone the name lies clear of the switch');
} finally {
  await close();
}
