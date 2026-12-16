// The mode keys beside the mark (ludwig_ops::modes; board "Modes", option A): a word key for each mode the program
// offers, the chosen one inked. The pad says what each key does (`state`); this file only draws them and passes a
// press on. Ludwig's Sketch key opens the pad and stands apart after a rule.

import { esc } from './dom.js';
import { keyIcon } from './icons.js';

export class Modes {
  /** `press(mode)` acts on a key the pad sent: `{id, name, on, state}`. */
  constructor(el, press) {
    this.el = el;
    this.press = press;
    this.shown = '';
  }

  render(modes) {
    const sig = JSON.stringify(modes);
    if (sig === this.shown) return;
    this.shown = sig;
    this.el.replaceChildren(...modes.map((m) => {
      const b = document.createElement('button');
      b.className = m.state;
      b.setAttribute('aria-pressed', String(m.on));
      if (m.state === 'asleep') b.setAttribute('aria-disabled', 'true');
      b.title = m.state === 'opens' ? `${m.name}: opens Ludwig Pad` : m.state === 'asleep' ? `${m.name}: not built yet` : m.name;
      b.innerHTML = (m.state === 'opens' ? keyIcon('free') : '') + `<span>${esc(m.name)}</span>`;
      b.onclick = () => m.on || m.state === 'asleep' || this.press(m);
      return b;
    }));
  }

  /** Beside the rail's last column, which a short window wraps into two. */
  place(left) {
    this.el.style.left = `${left}px`;
  }
}
