// The views that every project has, in a real browser (V395): four elevations and four sections stand in the list of an empty
// project; one is made when it is opened, shows the solids whole, goes with them when a layer is hidden, and is not deleted.

import { writeFileSync } from 'node:fs';
import { check } from './common.mjs';
import { drawing, listed, on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const send = (cmd) => window.pad.send(cmd);
const call = (id, args) => {
  const { pad } = window.pad;
  return pad.commit(pad.call({ id, args }));
};
const press = (text) => [...document.querySelectorAll('#views.on button')].find((b) => b.textContent.trim().startsWith(text)).click();
/** Opens the menu of the view, if it is not. The press elsewhere keeps two quick taps from being a double one. */
const menu = (tab) => on(tab, () => {
  if (document.querySelector('#views.on')) return;
  document.body.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true }));
  document.querySelector('.view-key').click();
});
/** The view in hand: its name, where its plane stands, and from where to where its lines go across the window, in hundredths of it. */
const stands = () => {
  const { pad } = window.pad;
  const { head, items } = JSON.parse(pad.book()).sheets.find((s) => s.head.meta.id === window.pad.chrome.state.sheet);
  const [a, , c, , e] = pad.view();
  const at = items.filter((i) => !i.meta.deleted && i.body.start).flatMap(({ body: { start, spans } }) => [start, ...spans.map((s) => s.to)]).map(([x, y]) => a * x + c * y + e);
  const { width } = document.getElementById('pad').getBoundingClientRect();
  const [x, y, z] = head.anchor.origin ?? head.anchor.frame?.origin ?? [JSON.stringify(head.anchor)];
  return `${head.name}: ${[x, y, z]}; ${[Math.min(...at), Math.max(...at)].map((x) => Math.round((100 * x) / width)).join()}`;
};
const shot = async (tab, name) => {
  if (process.env.SHOT) writeFileSync(`${process.env.SHOT}-${name}.png`, Buffer.from(await tab.shot(), 'base64'));
};

try {
  const tab = await browser.tab();
  await tab.size(1200, 900);
  await tab.open(url());
  await ready(tab);
  await on(tab, send, { do: 'new_figure', name: 'Ground' });
  await menu(tab);
  await until(tab, () => [...document.querySelectorAll('#views.on [aria-label=Drawing] button')].map((b) => b.textContent).join(), (t) => t.includes('Sections 4') && t.includes('Elevations 4'), 'standing: a new project has them all');
  await on(tab, press, 'Elevations');
  await until(tab, listed, (t) => /Front.*Back.*Left.*Right/.test(t), 'standing: by their names');
  await new Promise((r) => setTimeout(r, process.env.SHOT ? 600 : 0));
  await shot(tab, 'list');

  await on(tab, call, 'rectangle', { corners: [[0, 0], [4000, 3000]] });
  await on(tab, call, 'rectangle', { corners: [[10000, 6000], [11000, 7000]] });
  await on(tab, () => {
    const { pad } = window.pad;
    const { items } = JSON.parse(pad.book()).sheets.find((s) => s.head.name === 'Ground');
    ['House', 'Shed'].forEach((name, i) => pad.commit(pad.call({ id: 'extrude', args: { outline: items[i].meta.id, depth: 2500, holes: [], name } })));
    pad.commit(pad.call({ id: 'layer', args: { layer: 'Shed', items: [items[1].meta.id] } }));
  });
  await menu(tab);
  await on(tab, press, 'Elevations');
  await on(tab, press, 'Front');
  await until(tab, stands, (t) => t === 'Front: 0,-1000,0; 10,90', 'standing: the front shows the whole model');
  await shot(tab, 'front');
  const hide = (hidden) => {
    const layer = JSON.parse(window.pad.pad.book()).layers.find((l) => l.name === 'Shed');
    window.pad.send({ do: 'set_layer', layers: [layer.meta.id], hidden });
  };
  await on(tab, hide, true);
  await until(tab, stands, (t) => t === 'Front: 0,-1000,0; 10,90', 'standing: and what is left of it, whole');
  await menu(tab);
  await on(tab, drawing, 'Ground');
  await menu(tab);
  await on(tab, press, 'Sections');
  await on(tab, press, 'Section, front');
  await until(tab, stands, (t) => t === 'Section, front: 0,1500,0; 10,90', 'standing: a cut goes through the middle of what is seen');
  await shot(tab, 'section');
  await on(tab, hide, false);
  await until(tab, stands, (t) => t === 'Section, front: 0,3500,0; 38,62', 'standing: and moves with it: behind it is the shed alone, higher than wide');
  const said = await on(tab, () => {
    try {
      window.pad.send({ do: 'delete_sheet', sheet: window.pad.chrome.state.sheet });
    } catch (e) { return e.message; }
    return document.getElementById('toast').textContent;
  });
  check(/every project has this view/.test(said), `standing: it is not deleted: ${said}`);
} finally {
  await close();
}
