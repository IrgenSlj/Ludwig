// The project's recipes, a part of the list of its drawings (sheetlist.js). A row takes its recipe in hand, to be placed; the one in
// hand is renamed. EDIT opens its window: what it makes, and what each of its values can be. Every change is the row a program calls.

import { h, esc, rename } from './dom.js';
import { cell, number, shown, tableRow } from './family.js';
import { Popup, actions, field, note } from './popup.js';

/** The name of the recipe that is in hand, if one is. */
const inHand = (s) => {
  const which = s.tool === 'recipe' && s.talk.settings.find((x) => x.name === 'Recipe');
  return which ? which.ways[which.on]?.name : undefined;
};

export class Recipes {
  /** `again()` draws the list anew. */
  constructor(send, again) {
    Object.assign(this, { send, again, state: null, name: null });
    this.popup = new Popup('recipe-settings', 'Recipe');
  }

  /** What the list shows of them: it is drawn anew when this differs. */
  static told(s) {
    return [s.recipes, inHand(s)];
  }

  render(s) {
    this.state = s;
    if (!document.activeElement?.matches('.field input, .family input')) this.popup.fill();
  }

  get all() {
    return this.state.recipes ?? [];
  }

  /** Keeps one otherwise than it was; says whether the pad took it. */
  keep(name, args) {
    return this.send({ do: 'row', id: 'keep_recipe', sheet: this.state.sheet, args: { name, ...args } }) !== false;
  }

  /** The window goes along with its recipe to another name. */
  called(name, to) {
    const own = this.name === name;
    if (own) this.name = to;
    if (!this.keep(name, { rename: to }) && own) this.name = name;
  }

  /** A row for each, the newest first as the drawings are; `inside` is the window of the list. */
  rows(inside) {
    const held = inHand(this.state);
    return this.all.map((r) => this.row(r, r.name === held, inside)).reverse();
  }

  row(r, on, inside) {
    const row = h('div', { class: `sheet${on ? ' on' : ''}`, role: 'listitem', 'data-recipe': r.name });
    const name = h('button', {
      class: 'name', title: `${r.name} · ${on ? 'press to rename' : r.text || 'place it'}`, 'aria-current': on ? 'true' : null,
      onclick: () => (on ? rename(name, r.name, 'Name', (to) => this.called(r.name, to), this.again) : this.send({ do: 'pick', tool: 'recipe', of: r.name })),
    }, `<span>${esc(r.name)}</span>`);
    const edit = h('button', { class: 'edit', title: 'What it makes and what its values can be', 'aria-haspopup': 'dialog' }, 'Edit');
    edit.addEventListener('click', () => {
      this.name = r.name;
      this.popup.show(edit, () => this.name, () => this.settings(), [inside]);
    });
    row.append(name, edit);
    return row;
  }

  settings() {
    const r = this.all.find((x) => x.name === this.name);
    if (!r) return null;
    return [
      field('Makes', { value: r.text, hint: 'In a sentence', name: 'text' }, (text) => text !== r.text && this.keep(r.name, { text })),
      r.values.length ? this.values(r) : note('No value of it may change yet: ask the agent for one.'),
      actions([
        { text: 'Place', title: 'Then pick where its base goes', run: () => this.send({ do: 'pick', tool: 'recipe', of: r.name }) },
        { text: 'Remove', icon: 'remove', danger: true, title: 'What it made stays', run: () => this.keep(r.name, { remove: true }) },
      ]),
    ];
  }

  /** A row for each value: what it is drawn at, its least and its most. */
  values(r) {
    const range = ({ name, least, most }) => ({ name, least, most });
    const set = (i, end) => (text) => number(text, (n) => this.keep(r.name, { varies: r.values.map((v, j) => range(i === j ? { ...v, [end]: n } : v)) }));
    const table = h('table', { class: 'family', 'aria-label': 'Values' });
    const ends = (v, i) => [['least', 'Least'], ['most', 'Most']].map(([end, text]) => cell(`${text} ${v.name}`, shown(v[end]), 'any', set(i, end)));
    table.append(tableRow('', ['As drawn', 'Least', 'Most']), ...r.values.map((v, i) => tableRow(v.name, [shown(v.drawn), ...ends(v, i)])));
    return table;
  }

  close() {
    return this.popup.close();
  }
}
