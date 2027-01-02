// Recipes in the page (3.3): what is picked is kept, the list of drawings has it, its window names it and sets what its values can be,
// and a row takes it in hand to be placed.

import { check } from './common.mjs';
import { hands, on, ready, served, until } from './page.mjs';

const { url, browser, close } = await served();
const at = (x, y) => {
  const r = document.querySelector('#pad').getBoundingClientRect(), v = window.pad.pad.view();
  return [r.left + v[4] + (v[0] * x + v[2] * y), r.top + v[5] + (v[1] * x + v[3] * y)];
};
const recipes = () => window.pad.pad.chrome().recipes ?? [];
const solids = () => JSON.parse(window.pad.pad.book()).parts.filter((p) => !p.meta.deleted).length;
const rows = () => [...document.querySelectorAll('#layers [data-recipe]')].map((r) => `${r.dataset.recipe}${r.classList.contains('on') ? ' in hand' : ''}`).join();
const press = (tab, css) => on(tab, (css) => document.querySelector(css).click(), css);
/** Types into the field that `css` finds and leaves it, as Enter does. */
const type = (tab, css, text) => on(tab, (css, text) => {
  const input = document.querySelector(css);
  input.focus();
  input.value = text;
  input.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
}, css, text);
const shot = async (tab, name) => process.env.SHOT && (await import('node:fs')).writeFileSync(`${process.env.SHOT}-${name}.png`, Buffer.from(await tab.shot(), 'base64'));

try {
  const tab = await browser.tab();
  await tab.size(1200, 900);
  await tab.open(url());
  await ready(tab);
  const part = await on(tab, () => {
    const { pad, send } = window.pad;
    const call = (id, args) => pad.commit(pad.call({ id, args }));
    call('box', { corners: [[0, 0], [300, 300]], height: 2500, name: 'Post' });
    const steps = [{ row: 'rectangle', args: { corners: [[0, 0], [300, 300]] } }, { row: 'extrude', args: { outline: 'step:0', depth: 2500, name: 'Post' } }];
    call('keep_recipe', { name: 'Post', text: 'A square post.', steps, varies: [{ name: 'height', least: 2000, goes: [{ step: 1, at: 'depth' }] }] });
    return JSON.parse(pad.book()).parts[0].meta.id;
  });
  await on(tab, (part) => {
    window.pad.send({ do: 'pick', tool: 'keep_recipe' });
    window.pad.send({ do: 'part', part });
    window.pad.send({ do: 'run', id: 'zoom_fit' });
    window.pad.send({ do: 'finish' });
  }, part);
  await tab.click(...(await on(tab, at, 0, 0)));
  await until(tab, recipes, (all) => all.map((r) => r.name).join() === 'Post,Recipe 1', 'what is picked is kept by hand');

  // The list of drawings has them, and a row takes its recipe in hand.
  await press(tab, '#layers-key');
  await press(tab, '[data-list=drawings]');
  await press(tab, '#layers .pin'); // a window that nobody points at folds away, and then no field in it takes the focus
  await until(tab, rows, (all) => all === 'Recipe 1,Post', 'the list of drawings has the recipes');
  await press(tab, '[data-recipe=Post] .name');
  await until(tab, rows, (all) => all === 'Recipe 1,Post in hand', 'a row takes its recipe in hand');
  const before = await on(tab, solids);
  const place = await on(tab, at, 150, 50); // clear of the tool's own strip
  await tab.mouse('mouseMoved', ...place);
  await until(tab, () => window.pad.pad.space()?.edges.length ?? 0, (n) => n >= 12, 'what it makes follows the pointer');
  await shot(tab, 'follows');
  await tab.click(...place);
  await until(tab, solids, (n) => n === before + 1, 'a click places it');

  // Its window: the sentence, the range of a value, and what breaks is refused.
  await press(tab, '[data-recipe=Post] .edit');
  await type(tab, '#recipe-settings [name=text]', 'A post of oak.');
  await until(tab, recipes, (all) => all[0].text === 'A post of oak.', 'it says what it makes');
  await type(tab, '#recipe-settings [aria-label="Most height"]', '4000');
  await until(tab, recipes, (all) => all[0].values[0].most === 4000 && all[0].values[0].least === 2000, 'a value has a range');
  await shot(tab, 'recipe');
  await type(tab, '#recipe-settings [aria-label="Least height"]', '3000');
  await until(tab, () => document.querySelector('#toast').textContent, (t) => t.includes('the range of height'), 'a range that leaves out what is drawn is refused in words');
  await until(tab, () => document.querySelector('#recipe-settings [aria-label="Least height"]').value, (v) => v === '2000', 'the field shows what it was');

  // The one in hand is renamed, and another is removed.
  await press(tab, '[data-recipe=Post] .name');
  await type(tab, '#layers [data-recipe] input', 'Oak post');
  await until(tab, rows, (all) => all === 'Recipe 1,Oak post in hand', 'the one in hand is renamed and stays there');
  await press(tab, '[data-recipe="Recipe 1"] .edit');
  await press(tab, '#recipe-settings .danger');
  await until(tab, rows, (all) => all === 'Oak post in hand', 'another is removed');
  check(!(await on(tab, () => document.querySelector('#recipe-settings').classList.contains('on'))), 'and its window closes');
  check((await on(tab, solids)) === before + 1, 'what it was made of stays');

  // What it made has its values beside the tool, in 3D as on the drawing (3.16).
  const posts = () => JSON.parse(window.pad.pad.book()).parts.filter((p) => !p.meta.deleted).map((p) => p.def?.depth ?? p.depth);
  const fields = () => {
    const el = document.querySelector('#run-fields');
    return el.checkVisibility({ visibilityProperty: true }) ? [...el.querySelectorAll('b,span,button')].map((e) => e.textContent).join() : '';
  };
  const made = await on(tab, () => JSON.parse(window.pad.pad.book()).uses[0].def.made);
  const pick = (ids) => on(tab, (ids) => {
    window.pad.send({ do: 'cancel' });
    const parts = JSON.parse(window.pad.pad.book()).parts.map((p) => p.meta.id);
    window.pad.send({ do: 'part', part: null });
    window.pad.send({ do: 'part', part: parts.find((id) => ids.includes(id)) ?? null });
  }, ids);
  await on(tab, () => window.pad.send({ do: 'pick', tool: 'select' }));
  check((await on(tab, fields)) === '', 'with nothing picked there is no field');
  await pick(made);
  await until(tab, fields, (t) => t === 'Oak post,height,As the recipe', 'what a recipe made shows its values when it is picked');
  await shot(tab, 'fields');
  await hands(tab, '3d');
  await until(tab, () => Boolean(window.pad.solids.x && window.pad.solids.eye), Boolean, '3D stands');
  await until(tab, fields, (t) => t === 'Oak post,height,As the recipe', 'they stay in 3D');
  await new Promise((r) => setTimeout(r, process.env.SHOT ? 900 : 0));
  await shot(tab, 'fields-3d');
  await type(tab, '#run-fields input', '3100');
  await until(tab, posts, (all) => all.includes(3100), 'another value makes it anew');
  await on(tab, (part) => window.pad.send({ do: 'row', id: 'extrude', sheet: window.pad.pad.chrome().sheet, args: { part, depth: 1000 } }), await on(tab, () => window.pad.pad.chrome().made_by.picked[0]));
  await type(tab, '#run-fields input', '3300');
  await until(tab, () => document.querySelector('#toast').textContent, (t) => t.includes('stays as it is'), 'what was changed by hand stays, and that is said');
  check((await on(tab, posts)).includes(1000), 'it is as it was made');
  await press(tab, '#run-fields button');
  await until(tab, posts, (all) => all.includes(3300) && !all.includes(1000), 'the key beside it takes it back');
  await pick([]);
  await until(tab, fields, (t) => t === '', 'they go with what was picked');
} finally {
  await close();
}
