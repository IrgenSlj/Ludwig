// What only a phone's browser does (V493, V494): it enlarges a page whatever the page says of its scale, by two fingers or for a
// small text field, and it sends a press a third of a second after the finger has left. And what its narrow screen has room for (2.51).

import { writeFileSync } from 'node:fs';
import { readFile } from 'node:fs/promises';
import { check } from './common.mjs';
import { drawn, files, hands, on, ready, served, until } from './page.mjs';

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
/** The fields that are too small. The note's own is looked at below: it is scaled. */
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

  // The question of a file that is dropped stands alone, over nothing that would take it along.
  await on(tab, () => {
    window.pad.chrome.file.toggle();
    window.pad.chrome.file.given(new File(['{}'], 'House.mies'));
  });
  await until(tab, () => document.querySelector('#instead.on')?.textContent ?? '', (s) => s.includes('takes the place'), 'phone: a dropped file asks first');
  check(await on(tab, () => !document.querySelector('#file.on')), 'phone: and the File window is closed');
  const over = () => {
    const key = [...document.querySelectorAll('#instead button')].find((b) => b.textContent === 'Cancel');
    const r = key.getBoundingClientRect();
    return document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2).closest('button') === key;
  };
  await until(tab, over, Boolean, 'phone: its keys can be pressed');
  await on(tab, late, 'instead', 'Cancel');

  // A note in letters that are small on the screen: the browser sees a field of 16 px, a person the letters as drawn.
  const field = () => {
    const el = document.getElementById('note');
    const { editing, m } = window.pad.chrome.writer;
    return editing && [parseFloat(getComputedStyle(el).fontSize), el.getBoundingClientRect().height, editing.em * Math.hypot(m[0], m[1]) * 1.3];
  };
  await on(tab, () => {
    window.pad.send({ do: 'zoom', k: 0.3 });
    window.pad.send({ do: 'pick', tool: 'leader' });
  });
  for (const [x, y] of [[150, 400], [200, 300]]) await tab.tap(x, y);
  const [px, high, drew] = (await until(tab, field, Boolean, 'phone: a note is typed')) ?? [];
  check(px >= 16 && drew < 20 && Math.abs(high - drew) < 0.5, `phone: its field is ${px} px for the browser, and as high as it is drawn: ${high}, ${drew}`);
  await on(tab, () => window.pad.send({ do: 'cancel' }));

  // What 3D says of the parts stands between the keys, on none of them.
  await on(tab, () => {
    const { pad, send } = window.pad;
    send({ do: 'pick', tool: 'select' });
    pad.commit(pad.call({ id: 'rectangle', args: { corners: [[0, 1000], [4000, 1200]] } }));
    const outline = JSON.parse(pad.book()).sheets.flatMap((s) => s.items).filter((i) => !i.meta.deleted && i.body.kind === 'path').at(-1).meta.id;
    pad.commit(pad.call({ id: 'extrude', args: { outline, depth: 2700, holes: [], name: 'Wall' } }));
  });
  await hands(tab, '3d');
  const facts = () => document.getElementById('solid-facts').textContent;
  await until(tab, facts, (s) => s.includes('1 part'), 'phone: 3D says what stands');
  await on(tab, () => (document.querySelector('#solid-facts :is(span,button)').textContent = '185 parts · all passed · pick one to read it'));
  const under = () => {
    const a = document.getElementById('solid-facts').getBoundingClientRect();
    const keys = [...document.querySelectorAll('.key,#modes,.view-key')].filter((k) => k.checkVisibility({ visibilityProperty: true, opacityProperty: true }));
    const on = keys.filter((k) => {
      const b = k.getBoundingClientRect();
      return a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top;
    });
    const said = document.querySelector('#solid-facts :is(span,button)');
    return { keys: keys.length, on: on.map((k) => k.id || k.title || k.outerHTML.slice(0, 200)), wide: a.width, cut: said.scrollWidth > said.clientWidth + 1 };
  };
  const stands = await on(tab, under);
  check(stands.keys > 4 && stands.wide > 100 && !stands.on.length && !stands.cut, `phone: the words of 3D leave every key free, and are whole: ${JSON.stringify(stands)}`);
  // A screen of three px to a point: the solids are painted with two (V576), what is drawn with all.
  await tab.raw('Emulation.setDeviceMetricsOverride', { width: 400, height: 844, deviceScaleFactor: 3, mobile: true });
  const fine = () => ['solid', 'pad'].map((id) => document.getElementById(id)).map((c) => Math.round(c.width / c.clientWidth)).join();
  await until(tab, fine, (s) => s === '2,3', 'phone: how finely 3D and the paper are painted');
  if (process.env.SHOT) writeFileSync(`${process.env.SHOT}-phone.png`, Buffer.from(await tab.shot(), 'base64'));
} finally {
  await close();
}
