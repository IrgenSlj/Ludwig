// Choosing by what things are (PLAN G7b): the window beside Select's key narrows the choice by one press after the other, and a
// step pressed again widens it.

import { writeFileSync } from 'node:fs';
import { check } from './common.mjs';
import { on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
/** The window as it reads: each row's label and its chips. */
const rows = () => {
  const el = document.getElementById('sift');
  if (!el.checkVisibility()) return null;
  return [...el.querySelectorAll('.row')].map((r) => `${r.querySelector('.label').textContent}: ${[...r.querySelectorAll('.chip')].map((c) => c.textContent).join(', ')}`).join(' | ');
};
const chosen = () => window.pad.pad.chrome().status.selected;
const kept = () => [...document.querySelectorAll('#sift .chip[aria-pressed=true]')].map((c) => `${c.dataset.by} ${c.querySelector('small').textContent}`).join(', ');
/** Presses the first chip of a row that reads so; the window follows a frame after the pad. */
const chip = async (by, text) => {
  for (let i = 0; i < 100; i++) {
    const it = [...document.querySelectorAll(`#sift .chip[data-by="${by}"]`)].find((c) => c.textContent.startsWith(text));
    if (it) return it.click();
    await new Promise((r) => setTimeout(r, 20));
  }
  throw new Error(`no chip ${by} ${text}`);
};
const box = (sel) => {
  const { left, top, right, bottom } = document.querySelector(sel).getBoundingClientRect();
  return { left, top, right, bottom };
};
const shot = async (tab, name) => process.env[name] && writeFileSync(process.env[name], Buffer.from(await tab.shot(), 'base64'));

try {
  const tab = await browser.tab();
  const press = (by, text) => on(tab, chip, by, text);
  await tab.size(1200, 800);
  await tab.open(url('ludwig'));
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Second floor' });
  await on(tab, send, { do: 'mode', mode: 'design' });
  for (const y of [0, 500, 1000]) await on(tab, call, 'line', { refs: [[0, y], [3000, y]] });
  await on(tab, call, 'circle', { center: [1500, 2000], radius: 400 });
  const ids = await on(tab, () => JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.name === 'Second floor').items.map((i) => i.id ?? i.meta.id));
  await on(tab, call, 'restyle', { items: ids.slice(1, 3), colour: '#A84A2C' });
  await on(tab, call, 'restyle', { items: ids.slice(2, 3), dash: 'dashed' });
  await on(tab, send, { do: 'pick', tool: 'select' });
  await on(tab, send, { do: 'run', id: 'zoom_fit' });

  await on(tab, send, { do: 'run', id: 'choose' });
  await until(tab, rows, (t) => t?.includes('Kind: Lines 3, Circles 1'), 'sift: it opens with what is there');
  check((await on(tab, chosen)) === 0, 'sift: opening it chooses nothing');
  await shot(tab, 'SHOT');
  await press('kind', 'Lines');
  await until(tab, kept, (t) => t === 'kind 3', 'sift: the lines');
  await press('colour', '');
  await until(tab, kept, (t) => t === 'kind 3, colour 2', 'sift: of them the red');
  await press('dash', 'Dashed');
  await until(tab, kept, (t) => t === 'kind 3, colour 2, dash 1', 'sift: of them the dashed');
  check((await on(tab, chosen)) === 1, 'sift: the one is chosen');
  await shot(tab, 'SHOT_THREE');
  await press('colour', '');
  await until(tab, kept, (t) => t === 'kind 3, dash 1', 'sift: a step pressed again is taken away');

  // On a small screen it stays inside.
  await tab.size(390, 780);
  const at = await on(tab, box, '#sift');
  check(at.left >= 0 && at.right <= 390 && at.bottom <= 780, `sift: inside a phone's screen: ${JSON.stringify(at)}`);
  await shot(tab, 'SHOT_NARROW');

  // Its cross shuts it, and what is chosen stays.
  await on(tab, () => document.querySelector('#sift [aria-label="Close"]').click());
  await until(tab, rows, (t) => t === null, 'sift: shut');
  check((await on(tab, chosen)) === 1 && (await on(tab, () => window.pad.pad.chrome().choose === undefined)), 'sift: the choice stays, and the pad knows it is shut');
} finally {
  await close();
}
