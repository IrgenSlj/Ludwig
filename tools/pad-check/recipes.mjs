// Recipes in the page (3.3): what is picked is kept, the list of drawings has it, its window names it and sets what its values can be,
// and a row takes it in hand to be placed.

import { check } from './common.mjs';
import { on, ready, served, until } from './page.mjs';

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
} finally {
  await close();
}
