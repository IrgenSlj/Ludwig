// Answers to the last line of a program or a model, to press (V529): the first is the one it would take. A press is the person's own line,
// sent as if they had typed it, and no yes to a proposal. They go when either writes again; this shows them.

import { esc, h } from './dom.js';

export class ChoicesView {
  /** `press(words)` hears which one the person takes. */
  constructor(press) {
    Object.assign(this, { press, shown: '[]' });
    this.el = h('div', { class: 'choices', role: 'group', 'aria-label': 'Answers to press', hidden: '' });
  }

  /** The answers there are now. True when there are others than before. */
  render(choices) {
    const now = JSON.stringify(choices);
    if (now === this.shown) return false;
    this.shown = now;
    this.el.hidden = !choices.length;
    this.el.replaceChildren(...choices.map((words) => h('button', {
      type: 'button', class: 'does', onclick: () => this.press(words),
    }, esc(words))));
    return !this.el.hidden;
  }
}
