// An export by hand (10.10, V583): px and mm on paper go together, a finer one is as large, its file says so, and each setting does what it
// says, in 3D and for a drawing with the model under it, which is painted as fine as its lines.

import { writeFileSync } from 'node:fs';
import { check } from './common.mjs';
import { hands, on, painted, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const call = (id, args) => {
  const { pad } = window.pad;
  window.pad.chrome.on.fx(pad.commit(pad.call({ id, args }))); // as the page does it for an agent
};
const fields = () => Object.fromEntries([...document.querySelectorAll('#file .field')].map((f) => [f.querySelector('span').textContent, f.querySelector('input').value]));

try {
  const tab = await browser.tab();
  await tab.size(1000, 700);
  await tab.still();
  await tab.open(url());
  await ready(tab);
  await hands(tab, '3d');
  await until(tab, () => Boolean(window.pad.solids.gl), Boolean, 'export-hand: 3D has its painter');
  // Without a graphics card a picture as large as a page takes minutes: there they are small, and none goes to the printer.
  const card = await painted(tab);
  const [wide, times] = card ? [3000, 4] : [600, 2];
  await hands(tab, 'design');
  await on(tab, call, 'box', { corners: [[0, 0], [4000, 3000]], height: 2500 });
  await tab.key('Escape');
  await on(tab, () => {
    window.saved = [];
    HTMLAnchorElement.prototype.click = function () { window.saved.push(fetch(this.href).then((r) => r.arrayBuffer())); };
    window.print = () => { const { width, height } = document.getElementById('plot'); (window.printed ??= []).push([width, height]); };
  });
  const press = (text) => on(tab, (text) => [...document.querySelectorAll('#file button')].find((b) => b.textContent.startsWith(text)).click(), text);
  const type = (name, text) => on(tab, (name, text) => {
    const input = [...document.querySelectorAll('#file .field')].find((f) => f.querySelector('span').textContent === name).querySelector('input');
    input.focus();
    input.value = text;
    input.blur();
  }, name, text);
  let count = 0;
  /** What the export key gives: how wide it is, the px to the metre its file says, and the share of it with nothing behind. */
  const exported = async (keeps) => {
    await press('Export Image');
    await until(tab, () => window.saved.length, (n) => n === count + 1, 'export-hand: the image is made');
    const got = await on(tab, async (nth) => {
      const bytes = await window.saved[nth];
      const image = await createImageBitmap(new Blob([bytes], { type: 'image/png' }));
      const g = new OffscreenCanvas(image.width, image.height).getContext('2d');
      g.drawImage(image, 0, 0);
      const px = g.getImageData(0, 0, image.width, image.height).data;
      let clear = 0;
      for (let i = 3; i < px.length; i += 4) clear += px[i] === 0;
      const view = new DataView(bytes);
      return { wide: image.width, high: image.height, name: String.fromCharCode(...new Uint8Array(bytes, 37, 4)), metre: view.getUint32(41), clear: clear / (px.length / 4) };
    }, count++);
    if (process.env.SHOT && keeps) {
      const text = await on(tab, async (nth) => btoa(new Uint8Array(await window.saved[nth]).reduce((s, n) => s + String.fromCharCode(n), '')), count - 1);
      writeFileSync(`${process.env.SHOT}-${keeps}.png`, Buffer.from(text, 'base64'));
    }
    return got;
  };

  // A drawing: the box from straight above, its model under its lines.
  await on(tab, () => {
    window.pad.windows.zoomEach('zoom_all');
    document.querySelector('.view-key').click();
    [...document.querySelectorAll('#views [aria-label=Look] button')].find((b) => b.textContent === 'White').click();
  });
  const beneath = () => [...window.pad.windows.beneath.places.values()].some((p) => p.seen && !p.wants);
  await until(tab, beneath, Boolean, 'export-hand: the model stands under the drawing');
  await on(tab, () => (window.pad.chrome.file.wide = 1200, window.pad.chrome.file.shows()));
  await press('Image');
  const before = await on(tab, fields);
  await press('600');
  const finer = await on(tab, fields);
  check(before.Width === '1200' && before['On paper'] === '102' && finer.Width === '2400' && finer['On paper'] === '102', `export-hand: finer, and as large on paper: ${JSON.stringify([before, finer])}`);
  await type('On paper', '254');
  const larger = await on(tab, fields);
  check(larger.Width === '6000', `export-hand: so many mm are so many px: ${JSON.stringify(larger)}`);
  await type('Width', String(wide));
  check((await on(tab, fields))['On paper'] === String(Math.round((wide / 600) * 25.4)), 'export-hand: and back');
  const drawn = await exported('drawing');
  check(drawn.wide === wide && drawn.name === 'pHYs' && drawn.metre === 23622, `export-hand: a drawing as wide as asked, and its file says how fine: ${JSON.stringify(drawn)}`);
  // As many px as the screen has give what the screen shows, and more of them show the same, finer.
  const same = await on(tab, async (times) => {
    const { painter } = window.pad;
    const { clientWidth: w, clientHeight: h } = painter.canvas;
    const once = document.createElement('canvas');
    painter.plot(once);
    const px = (from) => {
      const g = new OffscreenCanvas(once.width, once.height).getContext('2d');
      g.imageSmoothingQuality = 'high';
      g.drawImage(from, 0, 0, once.width, once.height);
      return g.getImageData(0, 0, once.width, once.height).data;
    };
    const seen = px(once);
    const off = async (wide) => px(await painter.full([0, 0, w, h], wide)).reduce((sum, n, i) => sum + Math.abs(n - seen[i]), 0) / seen.length;
    const grey = seen.filter((n, i) => i % 4 === 0 && n > 128 && n < 235).length;
    return { grey, inked: seen.filter((n, i) => i % 4 === 0 && n < 128).length, screen: await off(once.width), finer: await off(times * once.width) };
  }, times);
  if (process.env.SHOWN) console.log(JSON.stringify(same));
  check(same.grey > 5000 && same.inked > 500 && same.screen < 1 && same.finer < 1.5, `export-hand: the drawing as the screen has it: ${JSON.stringify(same)}`);
  const prints = async (nth, what) => {
    await press('Plot this view');
    await until(tab, () => window.printed?.length ?? 0, (n) => n === nth, `export-hand: ${what} goes to the printer`);
  };
  if (card) await prints(1, 'a drawing');

  // The same in 3D, and there without paper too.
  await hands(tab, '3d');
  await until(tab, () => Boolean(window.pad.solids.near && window.pad.solids.rows.length), Boolean, 'export-hand: 3D is open');
  await on(tab, () => window.pad.chrome.file.shows());
  await press('Image');
  const solid = await exported('paper');
  await press('None');
  const bare = await exported('none');
  check(solid.wide === wide && solid.clear === 0 && bare.clear > 0.1 && bare.clear < 0.95, `export-hand: with paper or none: ${JSON.stringify([solid, bare])}`);
  if (card) {
    await prints(2, '3D');
    const printed = await on(tab, () => window.printed);
    check(printed.every(([across]) => across === 4772) && Math.abs(printed[1][1] / printed[1][0] - solid.high / solid.wide) < 0.001, `export-hand: with 300 px to the inch on A3: ${JSON.stringify(printed)}`);
  }

  // Stopped, it gives nothing, and the next one is whole.
  await press('Export Image');
  await press('Stop');
  const next = await exported();
  check(next.wide === wide && (await on(tab, () => window.saved.length)) === count, 'export-hand: a stopped one gives no file');
  check((await on(tab, () => document.querySelector('#file .note')?.textContent ?? '')).startsWith('Painting') === false, 'export-hand: and no word of it stays');
} finally {
  await close();
}
