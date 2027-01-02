// A clean picture of a sheet or a view of 3D (CAM5 a): for an agent by its name, whether it is in sight or not, and by hand from the
// export window as wide as asked. The same view gives the same picture, whatever is picked, and the window shows nothing of it.

import { writeFileSync } from 'node:fs';
import { check } from './common.mjs';
import { exported, hands, inTime, on, painted, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
const last = () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.meta.id === window.pad.pad.chrome().sheet).items.at(-1).meta.id;
/** What a PNG shows: its size, how much of it is not paper, how much is blue or red, and a sum of it all. */
const shown = async (png) => {
  const image = await createImageBitmap(await (await fetch(`data:image/png;base64,${png}`)).blob());
  const { width, height } = image;
  const g = Object.assign(document.createElement('canvas'), { width, height }).getContext('2d');
  g.drawImage(image, 0, 0);
  const px = g.getImageData(0, 0, width, height).data;
  let [all, blue, red, clear, sum] = [0, 0, 0, 0, 0];
  for (let i = 0; i < px.length; i += 4) {
    if (Math.abs(px[i] - 0xfb) + Math.abs(px[i + 1] - 0xfc) + Math.abs(px[i + 2] - 0xfe) > 12) all++;
    if (px[i + 2] - px[i] > 40) blue++;
    if (px[i] - px[i + 2] > 60) red++;
    if (px[i + 3] < 255) clear++;
    sum = (sum * 31 + px[i] + px[i + 1] * 3 + px[i + 2]) % 1000003;
  }
  return { width, height, all: all / (width * height), blue, red, clear, sum };
};
const taken = async (tab, name, size, within, about) => {
  const got = await on(tab, (name, size, within, about) => window.pad.windows.picture(name, size, within ?? undefined, about ?? undefined), name, size, within ?? null, about ?? null);
  return got.picture ? { ...(await on(tab, shown, got.picture)), bytes: got.picture.length } : got;
};
/** How much red the person sees of 3D: the cross at 0,0,0. */
const crossed = () => {
  const { solids } = window.pad;
  const { gl } = solids;
  solids.draw();
  const px = new Uint8Array(gl.drawingBufferWidth * gl.drawingBufferHeight * 4);
  gl.readPixels(0, 0, gl.drawingBufferWidth, gl.drawingBufferHeight, gl.RGBA, gl.UNSIGNED_BYTE, px);
  let red = 0;
  for (let i = 0; i < px.length; i += 4) if (px[i] - px[i + 2] > 60) red++;
  return red;
};
/** What the person sees of 3D. */
const screen = () => {
  const { solids } = window.pad;
  const { gl } = solids;
  solids.draw();
  const px = new Uint8Array(gl.drawingBufferWidth * gl.drawingBufferHeight * 4);
  gl.readPixels(0, 0, gl.drawingBufferWidth, gl.drawingBufferHeight, gl.RGBA, gl.UNSIGNED_BYTE, px);
  let sum = 0;
  for (const n of px) sum = (sum * 31 + n) % 1000003;
  return [gl.drawingBufferWidth, gl.drawingBufferHeight, sum, gl.getError(), solids.stands().turn].join();
};

try {
  const tab = await browser.tab();
  await tab.still();
  await tab.size(1200, 800);
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Room' });
  for (const [name, corners] of [['Wall', [[0, 2000], [4000, 2300]]], ['Post', [[0, 0], [300, 2000]]]]) {
    await on(tab, call, 'rectangle', { corners });
    await on(tab, call, 'extrude', { outline: await on(tab, last), depth: 2700, holes: [], name });
  }
  // 3D was never open: the picture is there all the same, and the window stays on the drawing.
  const mode = () => [window.pad.solids.on, window.pad.pad.chrome().modes.find((m) => m.on)?.id].join();
  const was = await on(tab, mode);
  const first = await taken(tab, 'Perspective', [900, 600]);
  check(first.width === 900 && first.height === 600 && first.all > 0.05 && first.all < 0.95, `picture: 900 by 600 with the solids in it: ${JSON.stringify(first)}`);
  check(first.clear === 0 && first.blue === 0, `picture: on paper, and nothing picked: ${JSON.stringify(first)}`);
  check((await on(tab, mode)) === was, 'picture: the window stays on the drawing');
  check((await taken(tab, 'perspective', [900, 600])).sum === first.sum, 'picture: the same view gives the same picture');
  const top = await taken(tab, 'Top', [900, 600]);
  check(top.sum !== first.sum, 'picture: another view another one');
  // A sheet's: all that is on it, or one part of it, by its id or its name.
  const sheet = await on(tab, () => window.pad.pad.chrome().sheet);
  const whole = await taken(tab, sheet, [900, 600]);
  check(whole.width === 900 && whole.height === 600 && whole.clear === 0 && whole.sum !== top.sum, `picture: a sheet has one too: ${JSON.stringify(whole)}`);
  check(first.red === 0 && top.red === 0 && whole.red === 0, `picture: none has the cross at 0,0,0: ${[first.red, top.red, whole.red]}`);
  check((await taken(tab, 'room', [900, 600])).sum === whole.sum, 'picture: by its name as well');
  const part = await taken(tab, sheet, [900, 600], [0, 0, 300, 200]);
  check(part.width === 900 && part.sum !== whole.sum, `picture: and a part of it: ${JSON.stringify(part)}`);
  check((await taken(tab, sheet, [900, 600])).sum === whole.sum, 'picture: then all of it again');
  check((await on(tab, mode)) === was, 'picture: the window stays where it was');
  check((await taken(tab, 'Top', [900, 600], [0, 0, 1, 1])).refused?.code === 'bad_arguments', 'picture: a part of a view of 3D has z too');
  check((await taken(tab, sheet, [900, 600], [0, 0, 0, 1, 1, 1])).refused?.code === 'bad_arguments', 'picture: and that of a sheet has none');
  // One solid alone, by its name or by the box it fills.
  const post = await taken(tab, 'Perspective', [900, 600], null, 'Post');
  check(post.width === 900 && post.sum !== first.sum, `picture: near one solid: ${JSON.stringify(post)}`);
  check((await taken(tab, 'Perspective', [900, 600], [0, 0, 0, 300, 2000, 2700])).sum === post.sum, 'picture: or near the box it fills');
  check((await taken(tab, 'Perspective', [900, 600], null, 'Roof')).refused?.code === 'no_part', 'picture: of what is not there is none');
  check((await taken(tab, 'Left', [900, 600])).refused?.code === 'no_view', 'picture: nothing of that name');
  check((await taken(tab, 'Top', [9000, 9000])).refused?.code === 'no_picture', 'picture: one too large is refused');

  // In sight it is what the person looks at; a pick is not in it, and the screen is as before.
  await hands(tab, '3d');
  await until(tab, () => window.pad.solids.eye?.looks?.length, (n) => n > 0, 'picture: 3D is open');
  await on(tab, () => window.pad.solids.move(7, 40, 10));
  const plain = await taken(tab, 'Perspective', [900, 600]);
  const red = await on(tab, crossed);
  check(red > 20 && plain.red === 0, `picture: the cross at 0,0,0 is on the screen and not in it: ${red} ${plain.red}`);
  check(plain.sum !== first.sum, 'picture: turned by hand it is taken as it stands');
  await on(tab, () => window.pad.send({ do: 'parts', parts: [{ part: window.pad.solids.rows[0].id }], more: false }));
  await until(tab, () => window.pad.solids.lit.length, (n) => n === 1, 'picture: a wall is picked');
  const before = await on(tab, screen);
  const picked = await taken(tab, 'Perspective', [900, 600]);
  check(picked.sum === plain.sum, `picture: a pick is not in it: ${JSON.stringify([picked, plain])}`);
  check((await on(tab, screen)) === before, `picture: the screen is as before: ${before} ${await on(tab, screen)}`);
  const near = await taken(tab, 'Perspective', [900, 600], null, 'Post');
  check(near.sum !== plain.sum && near.sum !== post.sum, 'picture: near a solid as the person has it turned');
  check((await on(tab, screen)) === before, `picture: and they still stand where they stood: ${before} ${await on(tab, screen)}`);
  // The names of the grid's lines are in it, for who asked reads them; near one solid they are not.
  await on(tab, call, 'grid', { steps_across: '4000', steps_up: '2000' });
  await on(tab, async () => (window.pad.solids.changed(), window.pad.solids.ready())); // what is called here past the page is not told to it
  const named = await taken(tab, 'Perspective', [900, 600]);
  await on(tab, () => (window.pad.pad.groundEnds = () => ({ ends: [], shift: null })));
  const bare = await taken(tab, 'Perspective', [900, 600]);
  await on(tab, () => delete window.pad.pad.groundEnds);
  check(named.sum !== bare.sum, `picture: the grid's names are in it: ${named.all} ${bare.all}`);
  if (process.env.SHOT) writeFileSync(`${process.env.SHOT}-names.png`, Buffer.from((await on(tab, () => window.pad.windows.picture('Perspective', [900, 600]))).picture, 'base64'));
  await on(tab, send, { do: 'undo' });
  const large = await taken(tab, 'Perspective', [3600, 2400]);
  check(large.width === 3600 && Math.abs(large.all / plain.all - 1) < 0.03, `picture: four times as large it shows the same: ${large.all} ${plain.all}`);

  // By hand: the image of the export window, as wide as asked: wider than the window. Without a graphics card 3000 px take over a minute.
  const wide = (await painted(tab)) ? 3000 : 1500;
  await on(tab, (wide) => {
    HTMLAnchorElement.prototype.click = function () { window.saved = this.href; };
    window.pad.chrome.file.wide = wide;
  }, wide);
  await on(tab, exported, 'Image');
  await inTime(tab, () => Boolean(window.saved), (is) => is, 'picture: the image is made');
  const made = await on(tab, async () => {
    const image = await createImageBitmap(await (await fetch(window.saved)).blob());
    return [image.width, image.height].join();
  });
  check(made === `${wide},${(wide * 2) / 3}`, `picture: the export is as wide as asked: ${made}`);
  await on(tab, () => (window.pad.chrome.file.toggle(), window.pad.chrome.file.ways || window.pad.chrome.file.out()));
  check(await on(tab, (wide) => [...document.querySelectorAll('.field')].some((f) => /Width/.test(f.textContent) && f.querySelector('input').value === `${wide}`), wide), 'picture: and the window asks how wide');
} finally {
  await close();
}
