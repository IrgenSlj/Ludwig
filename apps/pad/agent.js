// The panel at the side for a program that works beside the hand (docs/AGENT-MODEL.md "The open drawing"): what it proposes
// now, which the drawing shows in the same colour, with the person's yes or no and a word back to it, over what became of
// the ones before. The pad keeps the list and decides what a yes does; this file only shows it and sends the answer.

import { esc, h } from './dom.js';

/** How one before ended, as the list says it. */
const ENDED = {
  saved: () => 'Saved',
  declined: (s) => (s.words ? `No: ${esc(s.words)}` : 'No'),
  gone: () => 'The drawing changed first',
};

export class Agent {
  constructor(el, send) {
    Object.assign(this, { el, send });
    this.shown = '';
  }

  /** Shows the pad's list; what is being typed stays while the list does. */
  render(s) {
    const all = s.agent ?? [];
    const now = JSON.stringify([all, s.sheet]);
    if (now === this.shown) return;
    this.shown = now;
    const last = all.at(-1);
    const open = last?.stand === 'open' ? last : null;
    const before = all.filter((one) => one !== open).reverse();
    const kept = this.el.querySelector('details')?.open;
    this.el.style.setProperty('--agent', s.accent);
    this.el.replaceChildren(h('span', { class: 'label' }, open ? 'The agent proposes' : 'The agent'));
    if (open) this.el.append(...this.asks(open, s.sheet));
    if (before.length) {
      const list = before.map((one) => `<li>${esc(one.summary)}<small>${ENDED[one.stand](one)}</small></li>`).join('');
      const old = h('details', {}, `<summary>${open ? 'Before' : ENDED[before[0].stand](before[0])}</summary><ul>${list}</ul>`);
      old.open = !!kept;
      this.el.append(old);
    }
    this.el.classList.toggle('on', all.length > 0);
  }

  asks({ proposal, summary, ok, on }, sheet) {
    const words = h('input', {
      type: 'text', maxlength: '500', placeholder: 'What should change?', 'aria-label': 'What should change, for the agent',
      onkeydown: (e) => {
        // The keys of the drawing are not for what is typed here.
        e.stopPropagation();
        if (e.key === 'Escape') words.blur();
        if (e.key === 'Enter' && words.value.trim()) answer(false);
      },
    });
    const answer = (yes) => this.send({ do: 'answer', proposal, yes, words: yes ? '' : words.value });
    const row = h('div', { class: 'row' });
    // One whose checks failed cannot be saved.
    if (ok) row.append(h('button', { type: 'button', class: 'yes', onclick: () => answer(true) }, 'Yes'));
    row.append(h('button', { type: 'button', class: 'no', onclick: () => answer(false) }, 'No'), words);
    // It may be on a sheet that is not open: the person can go there to look, which is no yes.
    if (on !== sheet) {
      const go = () => this.send({ do: 'select', sheet: on });
      row.append(h('button', { type: 'button', class: 'there', onclick: go }, 'Go to its sheet'));
    }
    return [h('p', { class: 'asks', role: 'status' }, esc(summary)), row];
  }
}
