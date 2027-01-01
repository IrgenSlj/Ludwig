// Answers to the last line of a program, to press (V529): the first is the one it would take. A press is the person's own line, sent as
// if they had typed it, and no yes to a proposal. The pad takes them away when either writes again; this shows them.

import { esc, h } from './dom.js';

export class ChoicesView {
  constructor(send) {
    Object.assign(this, { send, shown: '[]' });
    this.el = h('div', { class: 'choices', role: 'group', 'aria-label': 'Answers to press', hidden: '' });
  }

  /** The answers as the pad has them. True when there are others than before. */
  render(choices) {
    const now = JSON.stringify(choices);
    if (now === this.shown) return false;
    this.shown = now;
    this.el.hidden = !choices.length;
    this.el.replaceChildren(...choices.map((words) => h('button', {
      type: 'button', class: 'does', onclick: () => this.send({ do: 'tell', words }),
    }, esc(words))));
    return !this.el.hidden;
  }
}
