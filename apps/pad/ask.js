// Two keys by a press held on an instrument's centre mark (D21): draw there, or move the mark. The pad says where they are and
// which one is lit (crates/sketchbook/src/pad/ask.rs); the finger stays the sheet's, so they take no press themselves.

import { h } from './dom.js';
import { icon } from './icons.js';

const MARK = '<svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#2F62C8" stroke-width="1.4"><circle cx="12" cy="12" r="5.4"/><path d="M12 1v22M1 12h22"/></svg>';

export class Ask {
  /** `zero()` is where the pad's own px begin on the page. */
  constructor(zero) {
    this.zero = zero;
    this.el = document.body.appendChild(h('div', { id: 'ask', role: 'status' }));
  }

  render(s) {
    const now = s.ask ? JSON.stringify(s.ask) : '';
    if (now === this.shown) return;
    this.shown = now;
    const { left, top } = this.zero();
    const { draw, centre, lit } = s.ask ?? {};
    const key = (id, at, sign, name) =>
      at && h('div', { class: id === lit ? 'mark-key on' : 'mark-key', 'data-ask': id, style: `left:${left + at[0]}px;top:${top + at[1]}px` }, `${sign}<span>${name}</span>`);
    this.el.replaceChildren(...[
      key('draw', draw, icon(s.tool, 24) || icon('pen', 24), 'Draw'), key('centre', centre, MARK, 'Move centre'),
    ].filter(Boolean));
  }
}
