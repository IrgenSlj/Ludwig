// The part picked in 3D and what is known of it (K2e, G2). The book tells the rows, what they say and what there is to choose
// from (crates/book/src/card.rs); this file paints them. Every change is the row `describe`, which a program calls too.

import { h, esc } from './dom.js';
import { icon } from './icons.js';
import { choose, field, keys } from './popup.js';

export class PartAbout {
  /** `call(args)` runs the row; `card({ part, place })` is what the book tells of a part, or of one place of it. */
  constructor(call, card) {
    this.call = call;
    this.card = card;
    this.key = '';
    this.shut = null; // the part whose panel was closed, until another is picked
    this.alone = false; // whether what is said is of the picked place alone
    this.el = h('div', { id: 'part-about', class: 'panel popup', role: 'group', 'aria-label': 'The part that is picked' });
    // A key typed in a field is not a tool's.
    this.el.addEventListener('keydown', (e) => e.stopPropagation());
    document.body.append(this.el);
  }

  /** Shows what was picked, `{ part, place }`; null when nothing is. */
  show(picked) {
    if (picked?.part !== this.shut) this.shut = null;
    const card = picked && !this.shut ? this.card({ part: picked.part, place: this.alone ? picked.place : null }) : null;
    this.el.classList.toggle('on', Boolean(card));
    if (!card) return void (this.key = '');
    const key = JSON.stringify([card, picked.place]);
    if (key === this.key) return;
    this.key = key;
    const set = (args) => {
      this.key = ''; // a field holds what was typed, so it is painted again whatever the book then says
      this.call({ part: card.id, ...(this.alone && { place: picked.place }), ...args });
    };
    const about = (name, to) => set({ about: [{ name, to: to || null }] });
    const shut = () => ((this.shut = card.id), this.show(picked));
    const head = h('div', { class: 'head' });
    head.append(h('span', { class: 'title' }, esc(card.name)), h('button', { class: 'ib', title: 'Close', 'aria-label': 'Close', onclick: shut }, icon('close', 16)));
    const rows = card.rows.map((r) => {
      const say = (said) => said !== r.said && (r.field === 'about' ? about(r.label, said) : set({ [r.field]: said || null }));
      if (!r.choices) return field(r.label, { value: r.said, hint: r.usual || (r.said && 'empty takes it away') }, say);
      const row = h('label', { class: 'field' }, `<span>${esc(r.label)}</span>`);
      row.append(choose(r.label, r.choices, r.said, say));
      return row;
    });
    // A new one in one line: its name, a colon and what it says.
    const add = field('Add', { value: '', hint: 'Fire rating: 30 min' }, (text) => {
      const [, name, said] = /^([^:]+):(.+)$/.exec(text) ?? [];
      if (name) about(name.trim(), said.trim());
    });
    const whole = this.alone ? [] : [field('Name', { value: card.name }, (name) => name && name !== card.name && set({ name }))];
    const of = card.places.length > 1 ? [keys('', [
      { text: `All ${card.places.length}`, value: false, pressed: !this.alone, title: 'What is said is of all its places' },
      { text: `This one, ${picked.place + 1}`, value: true, pressed: this.alone, title: 'What is said is of this place alone' },
    ], (alone) => ((this.alone = alone), this.show(picked)))] : [];
    this.el.replaceChildren(head, ...of, ...whole, ...rows, add);
  }
}
