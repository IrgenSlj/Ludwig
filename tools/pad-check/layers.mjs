// The window of the project's layers, in a real browser (design system, `Layers`; R2b, V255): layers made, taken in hand, named,
// given a look, faded, hidden and locked; put in systems by dragging; removed with what lies on them after a yes; left out of one
// view. The sheets are in a window of their own.

import { check } from './common.mjs';
import { on, ready, served, until, wait } from './page.mjs';

const { url, browser, close } = await served();
const open = () => {
  document.querySelector('#layers.on') || document.querySelector('#layers-key').click();
  document.querySelector('#layers [data-list=layers]').click();
};
/** Presses the key that says this, in the window or where `within` says, once the page shows what was done before. */
const press = async (text, within = '#layers') => {
  for (let i = 0; i < 2; i++) await new Promise(requestAnimationFrame);
  [...document.querySelectorAll(`${within} button`)].find((b) => b.offsetParent && (b.textContent.trim() === text || b.title.startsWith(text))).click();
};
/** Presses a key in the row of a layer or a system: its name, or the one whose class or name begins so. */
const row = async (name, key = '.name') => {
  for (let i = 0; i < 2; i++) await new Promise(requestAnimationFrame);
  [...document.querySelectorAll('#layers .layer')].find((r) => r.ariaLabel === name).querySelector(key).click();
};
const pick = (label, value) => {
  const el = document.querySelector(`#layer-settings select[aria-label=${label}]`);
  el.value = value;
  el.dispatchEvent(new Event('change'));
};
const type = async (at, text) => {
  for (let i = 0; i < 3; i++) await new Promise(requestAnimationFrame);
  const input = document.querySelector(at);
  input.focus();
  input.value = text;
  input.blur();
};
/** The rows as they read: `▾Facade 1 of 2`, `*Glass 3`, the one in hand with a star. */
const shown = () => [...document.querySelectorAll('#layers .layer:not(.smart)')].map((r) => {
  const name = r.querySelector('.name');
  return `${r.classList.contains('on') ? '*' : ''}${name.textContent} ${r.querySelector('output').textContent}`;
});
const list = () => window.pad.pad.chrome().layers;
const states = () => window.pad.pad.chrome().layers.list.map((l) => (l.hidden || l.out ? 'hidden' : l.faded ? 'faded' : 'shown'));
/** What the eye of a layer says. */
const eye = (name) => [...document.querySelectorAll('#layers .layer')].find((r) => r.ariaLabel === name).querySelector('.eye').title;
const sub = () => document.querySelector('#layers .f-head span').textContent;
const call = (id, args) => {
  const { pad, send } = window.pad;
  pad.commit(pad.call({ id, args }));
  send({ do: 'cancel' });
};
const middle = async (name) => {
  for (let i = 0; i < 3; i++) await new Promise(requestAnimationFrame);
  const r = [...document.querySelectorAll('#layers .layer')].find((x) => x.ariaLabel === name).querySelector('.name').getBoundingClientRect();
  return [r.left + 12, r.top + r.height / 2];
};
/** Drags the row of one onto the row of another with the mouse. */
const drag = async (tab, from, to) => {
  const [a, b] = [await on(tab, middle, from), await on(tab, middle, to)];
  await tab.drag(a, b);
};

try {
  const tab = await browser.tab();
  await tab.size(1200, 900);
  await tab.open(url());
  await ready(tab);
  const early = await on(tab, () => {
    const { lists } = window.pad.chrome;
    const { state } = lists;
    lists.state = null; // as the page stands until its first picture
    try {
      lists.toggle();
      lists.pick('layers');
      return lists.on && lists.now;
    } catch (e) {
      return e.message;
    } finally {
      lists.state = state;
      lists.toggle();
    }
  });
  check(early === 'layers', `layers: a list picked before the first picture waits for it: ${early}`);
  await on(tab, open);
  await until(tab, shown, (s) => s.join() === '*No layer –', 'layers: a new Ludwig draws on no layer');
  check((await on(tab, () => document.querySelector('#layers .f-rows').textContent)).includes('Nothing is drawn yet.'), 'layers: and says that nothing is drawn');
  await on(tab, press, 'A new layer');
  await until(tab, () => document.activeElement.ariaLabel, (l) => l === 'Layer name', 'layers: a new layer waits for its name');
  await on(tab, type, '#layers input', 'Walls');
  await until(tab, shown, (s) => s.join() === 'No layer –,*Walls –', 'layers: it is in hand by that name');
  // Its settings, from its colour.
  await on(tab, row, 'Walls', 'button.ink');
  await on(tab, () => document.querySelector('#layer-settings input[aria-label=Weight]').focus());
  await tab.type('0.5');
  await tab.key('Enter');
  await until(tab, list, (l) => l.list[0].weight === 50, 'layers: its weight');
  await on(tab, pick, 'Kind', 'wall');
  await until(tab, list, (l) => l.list[0].kind === 'wall', 'layers: its kind');
  await on(tab, () => document.querySelector('#layer-settings [title=Dashed]').click());
  await until(tab, list, (l) => l.list[0].dash === 'dashed', 'layers: its line');
  await on(tab, () => document.querySelectorAll('#layer-settings .stock')[2].click());
  const colour = (await until(tab, list, (l) => l.list[0].colour !== null, 'layers: its colour')).list[0].colour;
  await until(tab, () => document.querySelector('#layers .on .ink').getAttribute('style'), (c) => c === `--c:${colour}`, 'layers: the row shows it');
  await on(tab, () => document.querySelector('#layer-settings [aria-label=Close]').click());

  // The eye goes round in three steps, and the lock is one.
  for (const step of ['faded', 'hidden', 'shown']) {
    await on(tab, row, 'Walls', '.eye');
    await until(tab, states, (s) => s.join() === step, `layers: the eye makes it ${step}`);
  }
  // On a view of the model hidden is hidden in the model and all its views; on a page there alone, and with Shift in the model (V555).
  const hides = () => {
    const { sheet, layers } = window.pad.pad.chrome();
    return { model: layers.list[0].hidden, here: JSON.parse(window.pad.pad.book()).sheets.find((s) => s.head.meta.id === sheet).head.without?.length ?? 0 };
  };
  const model = await on(tab, () => window.pad.pad.chrome().sheet);
  await on(tab, row, 'Walls', '.eye');
  await on(tab, row, 'Walls', '.eye');
  await until(tab, hides, (h) => h.model && h.here === 0, 'layers: the eye hides it in the model');
  await until(tab, eye, (t) => t === 'Walls: Hidden in the model and its views. Press to show', 'layers: and says so', 'Walls');
  await on(tab, row, 'Walls', '.eye');
  await until(tab, hides, (h) => !h.model, 'layers: and shows it again');
  await on(tab, () => window.pad.send({ do: 'new_sheet', kind: 'paper', name: 'Page' }));
  await until(tab, eye, (t) => t.startsWith('Walls: Shown.') && t.endsWith('with Shift to hide in the model and its views'), 'layers: on a page its eye is open', 'Walls');
  await on(tab, row, 'Walls', '.eye');
  await on(tab, row, 'Walls', '.eye');
  await until(tab, hides, (h) => !h.model && h.here === 1, 'layers: there it hides on the page alone');
  await until(tab, eye, (t) => t === 'Walls: Hidden in Page. Press to show', 'layers: and says that', 'Walls');
  await on(tab, row, 'Walls', '.eye');
  await until(tab, hides, (h) => !h.model && h.here === 0, 'layers: and shows it there again');
  await until(tab, eye, (t) => t.startsWith('Walls: Shown.'), 'layers: and its eye is open', 'Walls');
  await on(tab, () => [...document.querySelectorAll('#layers .layer')].find((r) => r.ariaLabel === 'Walls').querySelector('.eye').dispatchEvent(new MouseEvent('click', { shiftKey: true, bubbles: true })));
  await until(tab, hides, (h) => h.model && h.here === 0, 'layers: with Shift the model hides it, and the page keeps what it shows');
  await until(tab, eye, (t) => t.startsWith('Walls: Shown.'), 'layers: and its eye there stays open', 'Walls');
  await on(tab, (id) => window.pad.chrome.lists.draw(id), model);
  await until(tab, eye, (t) => t.startsWith('Walls: Hidden in the model'), 'layers: back on the view of the model it is hidden', 'Walls');
  await on(tab, row, 'Walls', '.eye');
  await until(tab, states, (s) => s.join() === 'shown', 'layers: one press shows it');
  await on(tab, row, 'Walls', '.lock');
  await until(tab, list, (l) => l.list[0].locked, 'layers: locked');
  await on(tab, row, 'Walls', '.lock');
  await until(tab, list, (l) => !l.list[0].locked, 'layers: and free');

  // Things on it: counted, chosen, lit.
  await on(tab, call, 'line', { refs: [[0, 0], [2000, 0]], layer: 'Walls' });
  await on(tab, call, 'line', { refs: [[0, 500], [2000, 500]], layer: 'Walls' });
  await until(tab, shown, (s) => s.join() === 'No layer –,*Walls 2', 'layers: what lies on it is counted');
  await on(tab, press, 'Select');
  await until(tab, () => window.pad.pad.chrome().status.selected, (n) => n === 2, 'layers: Select chooses all of it');

  // Two more, dragged into a system that is named from the seven on offer.
  for (const name of ['Glass', 'Frames']) {
    await on(tab, press, 'A new layer');
    await on(tab, type, '#layers input', name);
  }
  await until(tab, shown, (s) => s.join() === 'No layer –,Walls 2,Glass –,*Frames –', 'layers: three');
  await drag(tab, 'Frames', 'Glass');
  await until(tab, () => document.activeElement.ariaLabel, (l) => l === 'System', 'layers: one dragged onto another makes a system, whose name waits');
  check((await on(tab, () => [...document.querySelectorAll('#layers .list li')].map((l) => l.textContent))).length === 8, 'layers: eight names are on offer');
  await on(tab, type, '#layers .naming input', 'Facade');
  await until(tab, shown, (s) => s.join() === 'No layer –,Walls 2,▾Facade 2,Glass –,*Frames –', 'layers: the system has both');
  check((await on(tab, sub)) === 'in Top', 'layers: and the title names the drawing that the eyes work in');
  await on(tab, row, 'Glass', '.eye');
  await on(tab, row, 'Glass', '.eye');
  await until(tab, shown, (s) => s[2] === '▾Facade 1 of 2', 'layers: one of the two is hidden');
  await on(tab, row, 'Facade', '.eye');
  await until(tab, states, (s) => s.join() === 'shown,shown,shown', 'layers: a press on the eye of the system makes them alike');
  await on(tab, row, 'Facade', '.eye');
  await until(tab, states, (s) => s.join() === 'shown,faded,faded', 'layers: and the next one goes on for all');
  await on(tab, row, 'Glass');
  await until(tab, states, (s) => s.join() === 'shown,shown,faded', 'layers: one taken in hand is shown');
  await on(tab, press, 'Show and unlock');
  await until(tab, states, (s) => s.join() === 'shown,shown,shown', 'layers: Show all');

  // A tab for each system: its layers alone, and all of them at once by its row. A layer made there is in it, and one dropped there too.
  const tabs = () => [...document.querySelectorAll('#layers .tab')].map((t) => (t.ariaSelected === 'true' ? '*' : '') + t.textContent).join();
  const to = async (name) => on(tab, (name) => [...document.querySelectorAll('#layers .tab')].find((t) => t.textContent === name).click(), name);
  await until(tab, tabs, (t) => t === '*All,Structure,Facade,Interior,Services', 'layers: four systems are there from the start');
  await to('Facade');
  await until(tab, shown, (s) => s.join() === 'All of Facade 2,*Glass –,Frames –', 'layers: the tab lists the facade alone');
  await on(tab, row, 'Facade', '.eye');
  await on(tab, row, 'Facade', '.eye');
  await until(tab, states, (s) => s.join() === 'shown,hidden,hidden', 'layers: hiding the facade leaves the rest');
  await on(tab, row, 'Facade', '.eye');
  await until(tab, states, (s) => s.join() === 'shown,shown,shown', 'layers: and shows it again');
  await to('Interior');
  await until(tab, () => document.querySelector('#layers .f-rows').textContent, (t) => t.includes('No layer is in Interior yet.'), 'layers: an empty one says so');
  await on(tab, press, 'A new layer in Interior');
  await on(tab, type, '#layers .f-rows input', 'Doors');
  await until(tab, shown, (s) => s.join() === 'All of Interior 1,*Doors –', 'layers: a layer made on a tab is in it');
  await on(tab, () => (window.pad.send({ do: 'undo' }), window.pad.send({ do: 'undo' })));
  await to('All');
  await until(tab, shown, (s) => s.length === 5, 'layers: All lists every layer');
  const [name, onto] = [await on(tab, middle, 'Walls'), await on(tab, () => {
    const r = [...document.querySelectorAll('#layers .tab')].find((t) => t.textContent === 'Structure').getBoundingClientRect();
    return [r.left + r.width / 2, r.top + r.height / 2];
  })];
  await tab.drag(name, onto);
  await until(tab, list, (l) => l.list.find((x) => x.name === 'Walls').system === 'Structure', 'layers: one dropped on a tab goes in that system');
  await on(tab, () => window.pad.send({ do: 'undo' }));
  await until(tab, shown, (s) => s.length === 5, 'layers: as it was');
  await drag(tab, 'Walls', 'Facade');
  await until(tab, list, (l) => l.list.every((x) => x.system === 'Facade'), 'layers: a third is put in');
  // A busy computer runs a timer late: here every one that is due at once waits 300 ms.
  await on(tab, () => {
    const soon = window.setTimeout;
    window.setTimeout = (run, ms, ...rest) => soon(run, ms || 300, ...rest);
    window.timely = () => (window.setTimeout = soon);
  });
  await drag(tab, 'Walls', 'No layer');
  await until(tab, list, (l) => l.list.map((x) => x.system ?? '').join() === ',Facade,Facade', 'layers: and taken out again');
  // The mouse's own press, as it comes right after a drag: the window lets the release of the drag pass, and only that.
  await tab.click(...(await on(tab, middle, 'Walls')));
  await until(tab, shown, (s) => s.some((t) => t.startsWith('*Walls')), 'layers: a press right after a drag counts');
  await on(tab, () => window.timely());
  await on(tab, press, 'Hide all other');
  await until(tab, states, (s) => s.join() === 'shown,hidden,hidden', 'layers: only this');
  await on(tab, press, 'Hide all other');
  await until(tab, states, (s) => s.join() === 'shown,shown,shown', 'layers: and back');
  // The arrows fold a system and unfold it.
  await on(tab, () => [...document.querySelectorAll('#layers .system .name')][0].focus());
  await tab.key('ArrowLeft');
  await until(tab, shown, (s) => s.length === 3 && s.some((t) => t === '▸Facade 2'), 'layers: folded with the arrow');
  await tab.key('ArrowRight');
  await until(tab, shown, (s) => s.length === 5, 'layers: and unfolded');

  // Removed: an empty one at once, one with things after a yes that says what goes.
  await on(tab, row, 'Frames', '.ink');
  await on(tab, press, 'The layer and what', '#layer-settings');
  await until(tab, list, (l) => l.list.map((x) => x.name).join() === 'Walls,Glass', 'layers: an empty one goes at once');
  await on(tab, row, 'Walls', '.ink');
  await on(tab, press, 'The layer and what', '#layer-settings');
  const asks = () => document.querySelector('#layer-settings [role=alert]')?.textContent;
  await until(tab, asks, (t) => t === 'Remove Walls? What lies there goes too: 2 things. Undo brings all of it back.', 'layers: what goes with it is told first');
  await on(tab, press, 'Yes, remove', '#layer-settings');
  await until(tab, list, (l) => l.list.length === 1, 'layers: removed');
  check((await on(tab, () => JSON.parse(window.pad.pad.book()).sheets[0].items.filter((i) => !i.meta.deleted).length)) === 0, 'layers: with its lines');
  await on(tab, () => window.pad.send({ do: 'undo' }));
  await until(tab, shown, (s) => s.some((t) => t.endsWith('Walls 2')), 'layers: one undo brings all of it back');
  await on(tab, row, 'Facade', '.more');
  await on(tab, press, 'Its layers stay', '#layer-settings');
  await until(tab, list, (l) => l.list.every((x) => !x.system), 'layers: a system taken apart leaves its layers');

  // One view selected: the eyes are for that view alone, and a key takes its title off and puts it back.
  await on(tab, () => {
    const { pad, send } = window.pad;
    const call = (id, args) => pad.commit(pad.call({ id, args }));
    const plan = pad.chrome().sheet;
    send({ do: 'new_sheet', kind: 'paper', name: 'Sheet 1' });
    call('place_view', { figure: plan, scale: 50, middle: [200, 150] });
    send({ do: 'pick', tool: 'select' });
  });
  await wait(60);
  const [x, y] = await on(tab, () => {
    const [a, , , d, e, f] = window.pad.pad.view();
    return [a * 200 + e, d * 155 + f]; // on one of its two lines
  });
  await tab.click(x, y);
  await until(tab, sub, (t) => t === 'in the view of Top', 'layers: the title names the view');
  // A new view has its name and scale under it, until the key over the list takes them off.
  const titled = () => document.querySelector('#layers [title^="Its name and scale"]')?.getAttribute('aria-pressed');
  check((await on(tab, titled)) === 'true', 'a new view has its title');
  await on(tab, () => document.querySelector('#layers [title^="Its name and scale"]').click());
  await until(tab, titled, (t) => t === 'false', 'and a tap takes it off');
  await on(tab, row, 'Walls', '.eye');
  await until(tab, list, (l) => l.list.some((x) => x.name === 'Walls' && x.out && !x.hidden), 'left out of the view, shown in the model');
} finally {
  await close();
}
