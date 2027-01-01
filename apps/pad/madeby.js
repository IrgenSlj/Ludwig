// The values of what a recipe made (3.16), in the strip beside the tool: with all that is picked of one run, another value makes that
// run anew where it stands. Every change is the row a program calls.

import { h, esc } from './dom.js';
import { cell, number, shown } from './family.js';

export class RunFields {
  constructor(el, send) {
    this.el = el;
    this.send = send;
    this.key = '';
  }

  /** Whether it shows. Built anew only when something differs, and never under a field being typed in. */
  render(s) {
    const by = s.made_by;
    const recipe = by && s.recipes?.find((r) => r.name === by.recipe);
    this.el.hidden = !recipe;
    if (!recipe) {
      this.key = '';
      return false;
    }
    const key = JSON.stringify([by, recipe, s.sheet]);
    if (key === this.key || (this.el.contains(document.activeElement) && document.activeElement.matches('input'))) return true;
    this.key = key;
    const call = (args) => this.send({ do: 'row', id: 'recipe', sheet: s.sheet, args: { use: by.picked[0], ...args } }) !== false;
    const fields = recipe.values.map((v) => {
      const box = h('label', {}, `<span>${esc(v.name)}</span>`);
      box.append(cell(v.name, shown(by.values[v.name]), shown(v.drawn), (text) => number(text, (to) => call({ values: [{ name: v.name, to }] }))));
      return box;
    });
    const title = 'Takes back what you changed of what is picked';
    const back = h('button', { type: 'button', title, onclick: () => call({ take: by.picked }) }, 'As the recipe');
    this.el.replaceChildren(h('b', {}, esc(recipe.name)), ...fields, back);
    return true;
  }
}
