// Solids under a finger on a phone (V385): a box by three taps and by a typed height, and a tap where a key rests.

import { check } from './common.mjs';
import { on, ready, served, until, wait } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const parts = () => JSON.parse(window.pad.pad.book()).parts?.filter((p) => !p.meta.deleted).length ?? 0;
const hint = () => document.querySelector('#hint span').textContent;
const picks = () => window.pad.solids.sight.marks.space?.picks?.length ?? 0;
const middle = (q) => {
  const r = document.querySelector(q).getBoundingClientRect();
  return [r.x + r.width / 2, r.y + r.height / 2];
};
const done = () => {
  const r = [...document.querySelectorAll('#taps button')].find((b) => b.textContent === 'Done')?.getBoundingClientRect();
  return r?.width ? [r.x + r.width / 2, r.y + r.height / 2] : null;
};

try {
  const tab = await browser.tab();
  await tab.handheld(390, 844);
  await tab.open(url('ludwig'));
  await ready(tab);
  await on(tab, send, { do: 'mode', mode: '3d' });
  await until(tab, () => Boolean(window.pad.solids.x && window.pad.solids.eye), Boolean, 'touch 3D: the view is there');
  const tap = async (x, y) => (await tab.tap(x, y), await wait(600));
  const before = await on(tab, parts);

  await on(tab, send, { do: 'pick', tool: 'box' });
  await tap(150, 480);
  await until(tab, picks, (n) => n === 1, 'touch 3D: the first corner has a mark, as a finger hovers nowhere');
  await tap(260, 560);
  await until(tab, picks, (n) => n === 2, 'touch 3D: and the second');
  await tap(260, 400);
  await until(tab, parts, (n) => n === before + 1, 'touch 3D: three taps make a box');

  await tap(150, 480);
  await tap(260, 560);
  await until(tab, hint, (t) => t.startsWith('Type the height'), 'touch 3D: a height is asked for');
  check(!(await on(tab, done)), 'touch 3D: with no height there is nothing to end');
  // The number pad of a phone has no Enter: the field is left, and a key makes the box.
  await on(tab, () => {
    const field = [...document.querySelectorAll('#hint input[type=number]')].find((f) => !f.hidden);
    field.focus();
    field.value = '900';
    field.dispatchEvent(new Event('input', { bubbles: true }));
    field.blur();
  });
  await tab.tap(...(await until(tab, done, Boolean, 'touch 3D: a typed height has a key that makes the box')));
  await until(tab, parts, (n) => n === before + 2, 'touch 3D: which makes it');

  // A key at rest is not seen. A tap on its place wakes it and draws nothing.
  await on(tab, () => {
    const { chrome } = window.pad;
    chrome.rest.asleep.add('line');
    document.body.classList.add('rest-line');
  });
  await wait(600);
  await tap(...(await on(tab, middle, '#line-key')));
  check(!(await on(tab, () => document.body.classList.contains('rest-line'))), 'touch 3D: a tap where a key rests wakes it');
  check((await on(tab, picks)) === 0, 'touch 3D: and gives the tool no place');
} finally {
  await close();
}
