// The project's layers in Ludwig's list, in a real browser (PLAN R2b): made, picked, given a look, renamed, hidden,
// removed and left out of one view with the keys of the list; the pad's list has none.

import { check } from './common.mjs';
import { on, ready, served, until, wait } from './page.mjs';

const { url, browser, close } = await served();
const open = () => document.querySelector('#layers.on') || document.querySelector('#foot [title^=Layers]').click();
const press = (text, within = '#layers') => [...document.querySelectorAll(`${within} button`)].find((b) => b.textContent === text).click();
const title = (name, title) => {
  const row = [...document.querySelectorAll('.strata .layer')].find((r) => r.querySelector('.name').textContent === name);
  row.querySelector(`[title^="${title}"]`).click();
};
const pick = (label, value) => {
  const el = document.querySelector(`#layer-settings select[aria-label=${label}]`);
  el.value = value;
  el.dispatchEvent(new Event('change'));
};
const shown = () => ({
  rows: [...document.querySelectorAll('.strata .layer')].map((r) => r.querySelector('.name, input').textContent),
  on: document.querySelector('.strata .on .name')?.textContent,
  line: document.querySelector('.strata .on .look path')?.outerHTML ?? null,
});
const list = () => window.pad.pad.chrome().layers;

try {
  const tab = await browser.tab();
  await tab.size(1200, 900);
  await tab.open(url('ludwig'));
  await ready(tab);
  await on(tab, open);
  await until(tab, shown, (s) => s.rows.join() === 'No layer' && s.on === 'No layer', 'a new Ludwig draws on no layer');
  await on(tab, press, 'New layer');
  await until(tab, shown, (s) => s.rows.join() === 'No layer,Layer 1' && s.on === 'Layer 1', 'a new layer is picked');
  await on(tab, title, 'Layer 1', 'Kind and look');
  await on(tab, () => document.querySelector('#layer-settings input[aria-label=Weight]').focus());
  await tab.type('0.5');
  await tab.key('Enter');
  await until(tab, list, (l) => l.list[0].weight === 50, 'its weight');
  await on(tab, pick, 'Kind', 'wall');
  await until(tab, list, (l) => l.list[0].kind === 'wall', 'its kind');
  await on(tab, () => document.querySelector('#layer-settings [title=Dashed]').click());
  await until(tab, list, (l) => l.list[0].dash === 'dashed', 'its line');
  await on(tab, () => document.querySelectorAll('#layer-settings .stock')[2].click());
  const colour = (await until(tab, list, (l) => l.list[0].colour !== null, 'its colour')).list[0].colour;
  await until(tab, shown, (s) => s.line?.includes('stroke-dasharray') && s.line.includes(colour), 'the row shows a line in that look');
  await on(tab, title, 'Layer 1', 'Drawing on it');
  await on(tab, () => {
    const input = document.querySelector('.strata input');
    input.value = 'Walls';
    input.blur();
  });
  await until(tab, shown, (s) => s.on === 'Walls', 'a tap on the picked one renames it');
  await on(tab, title, 'Walls', 'Hide');
  await until(tab, list, (l) => l.list[0].hidden, 'hidden');
  await on(tab, press, 'New layer');
  await until(tab, shown, (s) => s.rows.join() === 'No layer,Walls,Layer 1', 'a second layer');
  await on(tab, title, 'Layer 1', 'Kind and look');
  await on(tab, press, 'Show all');
  await until(tab, list, (l) => l.list.every((x) => !x.hidden), 'all are shown again');
  await on(tab, press, 'Alone', '#layer-settings');
  await until(tab, list, (l) => l.list[0].hidden && !l.list[1].hidden, 'one alone hides the other');
  await on(tab, press, 'Alone', '#layer-settings');
  await until(tab, list, (l) => l.list.every((x) => !x.hidden), 'and once more brings it back');
  await on(tab, press, 'Remove', '#layer-settings');
  await until(tab, shown, (s) => s.rows.join() === 'No layer,Walls', 'one of the two removed');
  await on(tab, title, 'Walls', 'Draw on');
  await until(tab, shown, (s) => s.on === 'Walls', 'the other is picked');
  await on(tab, title, 'No layer', 'Draw on');
  await until(tab, shown, (s) => s.on === 'No layer', 'and let go');
  await on(tab, title, 'Walls', 'Kind and look');
  await on(tab, press, 'Remove', '#layer-settings');
  await until(tab, shown, (s) => s.rows.join() === 'No layer', 'removed');
  await until(tab, () => document.querySelector('#layer-settings').classList.contains('on'), (o) => !o, 'and its window closes');

  // One view selected: the eyes are for that view alone.
  await on(tab, press, 'New layer');
  await on(tab, () => {
    const { pad, send } = window.pad;
    const call = (id, args) => pad.commit(pad.call({ id, args }));
    call('line', { refs: [[0, 0], [2000, 0]] });
    const plan = pad.chrome().sheet;
    send({ do: 'new_sheet', kind: 'paper', name: 'Sheet 1' });
    call('place_view', { figure: plan, scale: 50, middle: [200, 150] });
    send({ do: 'pick', tool: 'select' });
    document.querySelector('#foot [title^=Layers]').click();
    // Where the middle of the line is on screen: well inside the page, whose corner is 0, 0.
    window.middle = () => {
      const [a, , , d, e, f] = window.pad.pad.view();
      return [a * 200 + e, d * 150 + f];
    };
  });
  await wait(60);
  // A view of the left half of its line: the painter shows no ink past the middle of the line, and all of it again after.
  const part = (within) => {
    const { pad, send } = window.pad;
    pad.commit(pad.call({ id: 'place_view', args: { view: JSON.parse(pad.book()).sheets.at(-1).items[0].meta.id, within } }));
    send({ do: 'cancel' }); // paints what the call changed; at rest Enter would start the last command again
  };
  const halves = () => {
    const canvas = document.querySelector('canvas'), k = canvas.width / canvas.clientWidth;
    const [x, y] = window.middle();
    const dark = (from) => {
      const { data } = canvas.getContext('2d').getImageData((x + from) * k, (y - 3) * k, 40 * k, 6 * k);
      return data.some((v, i) => i % 4 === 0 && v < 200); // a 0.25 mm line is under a pixel wide, so grey
    };
    return [dark(-50), dark(10)];
  };
  await until(tab, halves, (h) => h.join() === 'true,true', 'the whole line is painted');
  await on(tab, part, [0, -100, 1000, 100]);
  await until(tab, halves, (h) => h.join() === 'true,false', 'only the part the view shows is painted');
  await on(tab, part, null);
  await until(tab, halves, (h) => h.join() === 'true,true', 'and all of it again');

  // A new page prints in black, whatever its layer's colour, and as drawn once it is told so: on screen what prints.
  const red = () => {
    const canvas = document.querySelector('canvas'), k = canvas.width / canvas.clientWidth;
    const [x, y] = window.middle();
    const { data } = canvas.getContext('2d').getImageData((x + 10) * k, (y - 3) * k, 40 * k, 6 * k);
    return data.some((v, i) => i % 4 === 0 && v - data[i + 2] > 60);
  };
  const call = (id, args) => {
    const { pad, send } = window.pad;
    pad.commit(pad.call({ id, args }));
    send({ do: 'cancel' });
  };
  const layer = (await on(tab, list)).list[0].name;
  await on(tab, call, 'layer', { layer, colour: '#d02020' });
  await wait(100);
  check(!(await on(tab, red)), 'a red layer prints black on a new page');
  await on(tab, call, 'print_look', { look: null });
  await until(tab, red, (r) => r, 'and red on a page as drawn');
  await on(tab, call, 'print_look', { look: 'Black' });
  await until(tab, red, (r) => !r, 'and black again');

  // By hand: the key in the sheet's settings, a press on the line in the view, and its layer has a line to print by.
  const settings = () => [...document.querySelectorAll('#sheet-settings .row')].map((r) => r.getAttribute('aria-label'));
  const choose = (label, value) => {
    const el = document.querySelector(`#sheet-settings select[aria-label="${label}"]`);
    el.value = value;
    el.dispatchEvent(new Event('change'));
  };
  await on(tab, open);
  await until(tab, () => document.querySelector('.sheet.on .edit') !== null, (x) => x, 'the page is listed');
  await on(tab, () => document.querySelector('.sheet:not(.layer).on .edit').click());
  await until(tab, settings, (rows) => rows.includes('Prints') && rows.includes('The rest'), 'the settings say how it prints');
  await on(tab, press, 'Touch a thing', '#sheet-settings');
  const [lineX, lineY] = await on(tab, () => {
    const r = document.querySelector('#pad').getBoundingClientRect(), [x, y] = window.middle();
    return [r.left + x + 20, r.top + y];
  });
  await tab.click(lineX, lineY);
  const said = () => [...document.querySelectorAll('#sheet-settings .note')].map((n) => n.textContent).join(' ');
  await until(tab, said, (t) => t.includes(`${layer} prints in black, as the rest does`), 'the press says why it prints so');
  check(await on(tab, () => document.querySelector('#touch') === null), 'and one press is asked for, not more');
  await on(tab, choose, layer, 'drawn');
  await until(tab, red, (r) => r, 'its line prints it as drawn');
  // The legend explains that line, and stands on the page as it prints.
  const legend = () => JSON.parse(window.pad.pad.book()).sheets.at(-1).head.legend === true;
  await on(tab, () => document.querySelector('#sheet-settings [aria-label=Legend] button:last-child').click());
  await until(tab, legend, (l) => l, 'the page has a legend');
  await on(tab, () => window.pad.send({ do: 'undo' }));
  await until(tab, legend, (l) => !l, 'and one undo takes it off');
  await on(tab, choose, 'Prints', 'Grey');
  await until(tab, red, (r) => !r, 'and another look has no such line');
  // As drawn, the page needs no look: one that no page prints in is taken off the project.
  const looks = () => [...document.querySelectorAll('#sheet-settings [aria-label=Looks] button')].map((b) => b.textContent);
  await on(tab, choose, 'Prints', '');
  await until(tab, looks, (l) => l.includes('Remove Grey'), 'as drawn, its settings offer to remove a look');
  await on(tab, press, 'Remove Grey', '#sheet-settings');
  await until(tab, looks, (l) => !l.includes('Remove Grey'), 'and one press removes it');
  await on(tab, () => window.pad.send({ do: 'undo' }));
  await on(tab, () => window.pad.send({ do: 'undo' }));
  await on(tab, () => window.pad.send({ do: 'undo' }));
  await on(tab, () => window.pad.send({ do: 'undo' }));
  await on(tab, () => document.querySelector('#foot [title^=Layers]').click());

  const [x, y] = await on(tab, () => window.middle());
  await tab.click(x, y);
  await on(tab, open);
  const heading = () => document.querySelector('.strata').previousElementSibling.textContent;
  await until(tab, heading, (t) => t === 'Layers in the view of Plan', 'the heading names the view');
  // A new view has its name and scale under it, until the key over the list takes them off.
  const titled = () => document.querySelector('.strata [title^="Its name and scale"]')?.getAttribute('aria-pressed');
  check((await on(tab, titled)) === 'true', 'a new view has its title');
  await on(tab, () => document.querySelector('.strata [title^="Its name and scale"]').click());
  await until(tab, titled, (t) => t === 'false', 'and a tap takes it off');
  await on(tab, title, 'Layer 1', 'Hide in this view');
  await until(tab, list, (l) => l.list[0].out && !l.list[0].hidden, 'left out of the view, shown in the model');

  const pad = await browser.tab();
  await pad.open(url('pad'));
  await ready(pad);
  await on(pad, open);
  await until(pad, () => [document.querySelectorAll('#layers .strata, #layers .section').length, document.querySelectorAll('#layers .sheet').length], (n) => n.join() === '0,1', 'the pad lists its paper alone');
} finally {
  await close();
}
