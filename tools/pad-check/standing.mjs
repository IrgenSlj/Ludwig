// The views that every project has, in a real browser (V395): Top, where a new project begins, four elevations and two sections
// stand in the list of an empty project; one is made when it is opened, shows the solids whole, goes with them when a layer is hidden, and is not renamed, turned or
// deleted (2.35). With the places of 3D they are in the menu of every project, new or from before.

import { writeFileSync } from 'node:fs';
import { check } from './common.mjs';
import { concrete, drawing, list, listed, on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served(concrete);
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
/** Of the drawing in hand, in the list of them: what a press on its name does, and what its window offers. */
const offered = () => {
  const row = document.querySelector('#layers .sheet.on');
  row?.querySelector('.edit').click();
  const keys = [...document.querySelectorAll('#sheet-settings.on button')].map((b) => b.textContent.trim()).filter((t) => ['Make sketch', 'Edit paper', 'Remove'].includes(t));
  return `${row?.querySelector('.name').title}; ${keys.join(', ')}`;
};
const shot = async (tab, name) => {
  if (process.env.SHOT) writeFileSync(`${process.env.SHOT}-${name}.png`, Buffer.from(await tab.shot(), 'base64'));
};

try {
  const tab = await browser.tab();
  await tab.size(1200, 900);
  await tab.open(url());
  await ready(tab);
  // A new project begins on Top. A box that is drawn there is its own lines seen from above, also when it is raised: all that there is to
  // pick is the solid, and the outline that it was made from stands aside.
  const begun = () => `${window.pad.pad.chrome().sheets.map((s) => s.name)}; ${performance.getEntriesByType('resource').some((e) => e.name.includes('solid.wasm'))}`;
  check((await on(tab, begun)) === 'Top; false', `standing: a new project is Top alone, and needs no solids yet: ${await on(tab, begun)}`);
  await on(tab, call, 'box', { corners: [[0, 0], [4000, 3000]], height: 2500 });
  const drawn = () => {
    const { items } = JSON.parse(window.pad.pad.book()).sheets[0];
    window.pad.send({ do: 'run', id: 'select_all' });
    return `${items.filter((i) => i.meta.id.startsWith('seen/') && !i.meta.deleted).length} lines, ${window.pad.pad.chrome().status.selected} picked`;
  };
  await until(tab, drawn, (t) => t === '4 lines, 4 picked', 'standing: a box on Top is its own four lines');
  await on(tab, () => {
    const { pad } = window.pad;
    pad.commit(pad.call({ id: 'move', args: { parts: [JSON.parse(pad.book()).parts[0].meta.id], rise: 900 } }));
  });
  await until(tab, drawn, (t) => t === '4 lines, 4 picked', 'standing: and so it is raised by 900');
  await tab.key('Delete');
  const there = () => `${JSON.parse(window.pad.pad.book()).parts.filter((p) => !p.meta.deleted).length} solids, ${window.drawn()}`;
  await on(tab, (f) => void (window.drawn = new Function(`return ${f}`)()), drawn.toString());
  await until(tab, there, (t) => t === '0 solids, 0 lines, 0 picked', 'standing: Delete takes all that is picked there, the solid');
  await on(tab, () => window.pad.send({ do: 'undo' }));
  await until(tab, there, (t) => t === '1 solids, 4 lines, 4 picked', 'standing: and one Undo brings it back');
  // A hand on its edge takes it along, as in the elevations, and the outline goes with it: it is the same solid on every drawing.
  const edge = () => {
    const [a, b, c, d, e, f] = window.pad.pad.view();
    const at = (x, y) => [a * x + c * y + e, b * x + d * y + f];
    return [at(4000, 1500), at(5000, 1500)];
  };
  // The least x of what is drawn of it there, and of its outline, to the mm.
  const where = () => {
    const live = JSON.parse(window.pad.pad.book()).sheets[0].items.filter((i) => !i.meta.deleted);
    const least = (all) => Math.round(Math.min(...all.flatMap(({ place, body: { start, spans } }) => [start, ...spans.map((s) => s.to)].map(([x]) => x + (place?.t?.[0] ?? 0)))));
    const seen = live.filter((i) => i.meta.id.startsWith('seen/'));
    return [least(seen), least(live.filter((i) => !seen.includes(i)))].join();
  };
  check((await on(tab, where)) === '0,0', `standing: it stands on its outline: ${await on(tab, where)}`);
  await tab.key('Escape');
  await tab.drag(...(await on(tab, edge)));
  const gone = await until(tab, where, (t) => /^(-?\d+),\1$/.test(t) && t !== '0,0', 'standing: dragged on Top, it goes along with its outline');
  check(Math.abs(parseInt(gone, 10) - 1000) < 60, `standing: as far as the hand went: ${gone}`);
  await shot(tab, 'top');
  // All of it is taken back: what follows begins with an empty project.
  await on(tab, () => {
    for (let n = 0; n < 20 && JSON.parse(window.pad.pad.book()).parts.some((p) => !p.meta.deleted); n++) window.pad.send({ do: 'undo' });
  });

  await on(tab, send, { do: 'new_figure', name: 'Ground' });
  await menu(tab);
  await until(tab, () => [...document.querySelectorAll('#views.on [aria-label=Drawing] button')].map((b) => b.textContent).join(), (t) => t.includes('Plans 2') && t.includes('Sections 2') && t.includes('Elevations 4'), 'standing: a new project has them all');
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
  for (const cmd of [{ do: 'delete_sheet' }, { do: 'rename_sheet', name: 'Street' }, { do: 'look', kind: 'trace' }]) {
    const said = await on(tab, (cmd) => {
      window.pad.send({ ...cmd, sheet: window.pad.chrome.state.sheet });
      return document.getElementById('toast').textContent;
    }, cmd);
    check(said.endsWith('every project has this view: Section, front can be hidden, but not renamed, moved, turned or deleted'), `standing: ${cmd.do} is refused, with why: ${said}`);
  }
  // The list of drawings offers none of it: its name is no key to rename it, and its window has no Remove.
  await list(tab, 'drawings');
  await until(tab, offered, (t) => t === 'Section, front · draw on it; Edit paper', 'standing: nor does the page offer it');
  await on(tab, () => window.pad.send({ do: 'select', sheet: window.pad.chrome.state.sheets.find((s) => s.name === 'Ground').id }));
  await until(tab, offered, (t) => t.startsWith('Ground · press to rename; ') && /Make sketch.*Remove/.test(t), 'standing: as it does for a drawing of one\'s own');

  // Each that is always there is in the menu of a view, in a new project and in one from before, which keeps its own drawings.
  const always = ['Top', 'Top', 'Front', 'Back', 'Left', 'Right', 'Section, front', 'Section, right', 'Axonometric', 'Perspective'];
  const all = async (tab, which) => {
    const names = [];
    for (const [kind, first] of [['Plans', 'Top'], ['Elevations', 'Front'], ['Sections', 'Section, front']]) {
      await menu(tab);
      await on(tab, press, kind);
      names.push(...(await until(tab, () => [...document.querySelectorAll('#views.on .names button')].map((b) => b.title), (n) => n.includes(first), `standing: the ${kind} of ${which}`)));
    }
    await menu(tab);
    await on(tab, press, '3D');
    await menu(tab);
    names.push(...(await until(tab, () => [...document.querySelectorAll('#views.on [aria-label=From] button')].map((b) => b.textContent.trim()), (n) => n.length > 0, `standing: the places of 3D of ${which}`)));
    // Top is there twice: to draw on, and as a place to look at 3D from.
    check(always.every((name, i) => names.filter((n) => n === name).length >= (i < 2 ? 2 : 1)), `standing: all are in the menu of ${which}: ${names}`);
    return names;
  };
  await all(tab, 'a new project');
  const old = await browser.tab();
  await old.size(1200, 900);
  await old.open(`${url()}&book=concrete-house`);
  await ready(old);
  await until(old, () => Boolean(window.pad.chrome.state), (is) => is, 'standing: an older one has its first frame');
  const own = await on(old, () => window.pad.pad.chrome().sheets.filter((s) => s.shows && !s.stands && s.seen !== 'plan').map((s) => s.name));
  await on(old, drawing, own[0]);
  const names = await all(old, 'an older one');
  check(own.length > 0 && own.every((name) => names.includes(name)), `standing: which keeps its own: ${own}`);
} finally {
  await close();
}
