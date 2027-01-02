// A picture that leaves the program is as fine as the view at rest (10.10): of Villa Vergon in the sun within 1 of 255 in the mean, the same to the bit from a
// phone's screen as from a desk's, whether painted whole or in parts; and what it took is free again after it, while the window answered all along.

import { check } from './common.mjs';
import { painted as carded, hands, on, patient, ready, served, until } from './page.mjs';

// Each in a browser of its own: a tab that is not in front has no frames.
const [{ url, browser, close }, hand] = [await served(), await served()];
/** The view in sight as it is painted now, over paper, kept in the page as `rest`. */
const resting = () => {
  const { solids } = window.pad;
  const { gl } = solids;
  solids.paint();
  const [x, y, w, h] = solids.brush.lies(solids.eye.box);
  const px = new Uint8Array(w * h * 4);
  gl.readPixels(x, y, w, h, gl.RGBA, gl.UNSIGNED_BYTE, px);
  self.rest = { w, h, at: (i, j, k) => px[((h - 1 - j) * w + i) * 4 + k] + [0xfb, 0xfc, 0xfe][k] * (1 - px[((h - 1 - j) * w + i) * 4 + 3] / 255) };
  return [w, h];
};
/** A picture in full: how far it is from `rest` in the mean and how many px by more than 8, a number made of all of it, the longest hold of the window, and what the graphics hold more than before. */
const painted = async ([w, h], how = {}) => {
  const { full } = await import('./picture3d.js');
  const { solids } = window.pad;
  const held = () => Object.keys(solids.brush.sees).length;
  const before = held();
  let [last, hold, steps] = [performance.now(), 0, 0];
  const told = () => {
    const now = performance.now();
    hold = Math.max(hold, now - last);
    last = now;
    steps++;
  };
  const seen = await full(solids, { view: solids.eye }, w, h, { told, ...how });
  const px = seen.getContext('2d').getImageData(0, 0, w, h).data;
  let [sum, far, hash, clear] = [0, 0, 7, 0];
  for (const n of px) hash = (Math.imul(hash, 31) + n) | 0;
  for (let i = 3; i < px.length; i += 4) clear += px[i] === 0;
  const { rest } = self;
  if (rest?.w === w && rest.h === h)
    for (let j = 0; j < h; j++)
      for (let i = 0; i < w; i++) {
        const off = [0, 1, 2].map((k) => Math.abs(px[(j * w + i) * 4 + k] - rest.at(i, j, k)));
        sum += off[0] + off[1] + off[2];
        far += Math.max(...off) > 8;
      }
  return { mean: sum / (3 * w * h), far: far / (w * h), hash, clear: clear / (w * h), hold, steps, more: held() - before, error: solids.gl.getError() };
};
/** Opens the villa; or `small`, for a computer without a graphics card, which paints that once in seconds, a few boxes. */
const opened = async (tab, small, size) => {
  await tab.open(`${url()}${small ? '' : '&book=villa-vergon'}`);
  await ready(tab);
  if (small) {
    await on(tab, () => {
      const { pad, chrome } = window.pad;
      for (const [corners, height] of [[[[0, 0], [4000, 3000]], 2500], [[[5000, -2000], [6000, -1000]], 1200], [[[-2500, 500], [-500, 2500]], 4000]]) chrome.on.fx(pad.commit(pad.call({ id: 'box', args: { corners, height } })));
    });
    await hands(tab, '3d');
  }
  await until(tab, () => document.getElementById('solid-facts').textContent, (s) => s.includes('all passed'), 'export-full: the solids stand');
  await on(tab, () => window.pad.solids.arriving);
  await patient(tab);
  // The same view on both, whatever room the keys leave it.
  await on(tab, ([w, h]) => {
    const { solids } = window.pad;
    solids.eye.box = [0, 0, w, h];
    solids.stand(solids.eye);
    solids.dress(solids.eye, { style: 'white', light: 'sun', sun: [-150, 42] });
    solids.draw();
  }, size);
};
// A phone keeps the sun back on its own screen, and there nothing grows finer (10.11): what leaves it has the sun all the same.
const fine = async (tab) => (await on(tab, () => window.pad.solids.sunny)) && until(tab, () => window.pad.solids.settle.says, (s) => s.startsWith('Fine'), 'export-full: the view rests');

try {
  const [desk, pocket] = [await browser.tab(), await hand.browser.tab()];
  await desk.open(url());
  await ready(desk);
  await hands(desk, '3d');
  await until(desk, () => Boolean(window.pad.solids.gl), Boolean, 'export-full: 3D has its painter');
  const small = !(await carded(desk));
  const room = small ? [320, 224] : [1000, 700];
  await desk.size(...room);
  await pocket.handheld(...room);
  const stands = async (tab) => (await opened(tab, small, room), fine(tab));
  const beside = stands(pocket);
  await stands(desk);
  const size = await on(desk, resting);
  const one = await on(desk, painted, size);
  if (process.env.SHOWN) console.log(JSON.stringify({ size, one }));
  check(one.error === 0 && one.mean <= 1 && one.far < 0.02, `export-full: as the view at rest: ${JSON.stringify(one)}`);
  check(one.steps === 64 && one.more === 0, `export-full: painted 64 times, and nothing more is held: ${JSON.stringify(one)}`);

  // In parts it is the same picture: nothing is seen where two meet.
  const seams = await on(desk, async ([w, h]) => {
    const { full, picture } = await import('./picture3d.js');
    const { solids } = window.pad;
    const px = (seen) => seen.getContext('2d').getImageData(0, 0, w, h).data;
    const [fine, once] = [px(await full(solids, { view: solids.eye }, w, h)), px(picture(solids, { view: solids.eye }, w, h))];
    const off = (x) => Array.from({ length: h }, (_, j) => Math.abs(fine[(j * w + x) * 4] - once[(j * w + x) * 4])).reduce((a, b) => a + b) / h;
    const all = Array.from({ length: w }, (_, x) => off(x));
    return { at: Math.max(...all.slice(2046, 2050)), most: Math.max(...all) };
  }, small ? [2100, 100] : [2400, 300]);
  check(seams.at <= seams.most && seams.most > 0, `export-full: no seam where two parts meet: ${JSON.stringify(seams)}`);
  // With nothing behind it the solids stand there alone, and a turn meanwhile changes nothing.
  const bare = await on(desk, painted, size, { paper: false });
  check(bare.clear > 0.05 && bare.clear < 0.9, `export-full: without paper there is none: ${bare.clear}`);
  const turned = await on(desk, async ([w, h]) => {
    const { full } = await import('./picture3d.js');
    const { solids } = window.pad;
    const made = full(solids, { view: solids.eye }, w, h, { told: (share) => void (share < 0.5 && solids.move(7, 3, 0)) });
    const px = (await made).getContext('2d').getImageData(0, 0, w, h).data;
    return px.reduce((hash, n) => (Math.imul(hash, 31) + n) | 0, 7);
  }, size);
  check(turned === one.hash, `export-full: who turns the view meanwhile turns another: ${turned}, ${one.hash}`);

  await beside;
  const other = await on(pocket, painted, size);
  if (process.env.SHOWN) console.log(JSON.stringify({ other }));
  check(other.hash === one.hash, `export-full: a phone gives the same as a desk: ${JSON.stringify([one, other])}`);
  check(other.more === 0, `export-full: and gives the finer map back: ${other.more}`);
} finally {
  await hand.close();
  await close();
}
