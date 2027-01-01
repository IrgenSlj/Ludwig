// What only a phone's browser does (V493, V494): it enlarges a page whatever the page says of its scale, by two fingers or for a
// small text field, and it sends a press a third of a second after the finger has left.

import { readFile } from 'node:fs/promises';
import { check } from './common.mjs';
import { drawn, files, on, ready, served, until } from './page.mjs';

// The line about the scale is one that phones pass over: here the page comes without its limits.
const { url, browser, close } = await served(async (name, q, a) => {
  if (name !== 'index.html') return false;
  const page = await readFile(new URL('index.html', files), 'utf8');
  a.writeHead(200, { 'Content-Type': 'text/html' }).end(page.replace(',maximum-scale=1,user-scalable=no', ',minimum-scale=1'));
  return true;
});
const scale = () => Math.round(visualViewport.scale * 100) / 100;
/** The middle of what shows, where it is the one on top. */
const spot = (css) => {
  const r = document.querySelector(css)?.getBoundingClientRect();
  return r?.width ? [r.x + r.width / 2, r.y + r.height / 2] : null;
};
/** Presses `text` in the window `id` as a phone does: the finger comes and goes, and the click follows late, to the key that was touched. */
const late = async (id, text, clicks = true) => {
  const key = [...document.querySelectorAll(`#${id} button`)].find((b) => b.textContent === text);
  if (!key) return 'not there';
  for (const type of ['pointerdown', 'pointerup']) key.dispatchEvent(new PointerEvent(type, { bubbles: true, pointerType: 'touch', isPrimary: true }));
  await new Promise((r) => setTimeout(r, 350));
  if (!key.isConnected) return 'built anew before its click came';
  if (clicks) key.click();
  return 'pressed';
};
/** The fields that are too small. The note's own letters are as large as the drawing has them (2.51). */
const small = () => [...document.querySelectorAll(':is(input,select,textarea):not(#note)')]
  .filter((el) => !['range', 'checkbox', 'radio', 'color', 'file'].includes(el.type) && parseFloat(getComputedStyle(el).fontSize) < 16)
  .map((el) => `${el.closest('[id]').id} ${el.ariaLabel ?? el.type}`);

try {
  const tab = await browser.tab();
  await tab.handheld(390, 844);
  await tab.open(url());
  await ready(tab);
  await on(tab, () => {
    const { pad } = window.pad;
    pad.commit(pad.call({ id: 'line', args: { refs: [[0, 0], [5000, 0]] } }));
    window.pad.send({ do: 'home' });
    window.pad.chrome.file.toggle();
  });
  await until(tab, () => document.querySelector('#file.on .sub')?.textContent, (s) => s === 'Not saved yet', 'phone: the File window is open');

  // Every key of a window hears a click that comes late.
  check((await on(tab, late, 'file', 'New')) === 'pressed', `phone: New is ${await on(tab, late, 'file', 'New')}`);
  await until(tab, () => document.getElementById('file').textContent, (s) => s.includes('what is it called?'), 'phone: New asks for the name of what is open');
  check((await on(tab, small)).length === 0, `phone: a field under 16 px makes the browser enlarge the page: ${await on(tab, small)}`);
  check((await on(tab, late, 'file', 'Cancel')) === 'pressed', 'phone: Cancel is heard');
  await on(tab, () => {
    HTMLInputElement.prototype.click = function () {
      window.chooser = { kind: this.type, stands: this.isConnected };
    };
  });
  check((await on(tab, late, 'file', 'Open')) === 'pressed', 'phone: Open is heard');
  const chooser = await on(tab, () => window.chooser);
  check(chooser?.kind === 'file' && chooser.stands, `phone: the field behind Open stands in the page, or a phone forgets it: ${JSON.stringify(chooser)}`);
  // A finger that slides off a key clicks nothing: the window goes on all the same.
  await on(tab, late, 'file', 'New', false);
  await until(tab, () => window.pad.chrome.file.held, (held) => held === false, 'phone: a press without a click lets the window go');

  // Two fingers on a window, on the modes and on a key leave the page as it is.
  for (const css of ['#file .note', '#file .title', '#modes', '#foot .key']) {
    const at = await on(tab, spot, css);
    if (!check(at !== null, `phone: ${css} is there`)) continue;
    await tab.pinch(...at, 2);
    check((await on(tab, scale)) === 1, `phone: two fingers on ${css} enlarge the page to ${await on(tab, scale)}`);
    await tab.enlarged(1);
  }

  // Enlarged after all, as a phone does by itself: two fingers on the drawing bring it back.
  await on(tab, () => window.pad.chrome.file.close());
  await tab.enlarged(1.6);
  await until(tab, scale, (s) => s === 1.6, 'phone: the page is enlarged');
  await until(tab, () => getComputedStyle(document.getElementById('pad')).touchAction, (t) => t === 'auto', 'phone: and its fingers are the browser\'s');
  // The browser learns that with a frame that it paints, late where there is no graphics card: a person then pinches once more.
  for (let i = 0; i < 5 && (await on(tab, scale)) > 1; i++) {
    await drawn(tab);
    await tab.pinch(120, 300, 0.4);
  }
  await until(tab, scale, (s) => s === 1, 'phone: two fingers on the drawing make the page small again');
  await until(tab, () => getComputedStyle(document.getElementById('pad')).touchAction, (t) => t === 'none', 'phone: and the drawing has them again');
} finally {
  await close();
}
