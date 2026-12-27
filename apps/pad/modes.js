// The mode switch beside the mark (ludwig_ops::modes; board "Modes", option B): one switch with a word for each mode
// the program offers, each as wide as its word (V290); the inked thumb slides to the chosen one. The pad sends only the modes that do something, and
// none under two, so a lone mode shows no switch. The ones a person made come after ours, and a small key at the end opens
// their panel (modesets.js). This file draws them and passes a press on.

import { h, word } from './dom.js';

export class Modes {
  /** `press(mode)` acts on a mode the pad sent: `{id, name, on, state}`; `more(switch)` opens the panel of one's own. */
  constructor(el, press, more) {
    this.el = el;
    this.press = press;
    this.shown = null; // so that no modes, the first time, still hides the switch
    this.thumb = document.createElement('span');
    this.thumb.className = 'thumb';
    new ResizeObserver(() => this.slide()).observe(el); // the letters may come later, and are larger on a phone
    this.more = h('span', { class: 'more' });
    this.more.append(h('button', { title: 'Modes of your own', 'aria-label': 'Modes of your own', 'aria-haspopup': 'dialog', onclick: () => more(this.el) }, '⋯'));
  }

  render(modes) {
    // Rebuilt only when the words change, so the thumb is kept and slides.
    const sig = modes.map((m) => `${m.id}:${m.name}:${m.state}`).join();
    if (sig !== this.shown) {
      this.shown = sig;
      this.el.hidden = modes.length === 0;
      this.el.replaceChildren(this.thumb, ...modes.map((m) => {
        const b = document.createElement('button');
        b.title = m.name;
        b.innerHTML = word(m.name);
        return b;
      }), this.more);
    }
    // A mode of one's own is of 2D, so its panel's key goes with 3D.
    this.more.hidden = modes.some((m) => m.on && m.id === '3d');
    modes.forEach((m, i) => {
      const b = this.el.children[i + 1];
      b.setAttribute('aria-pressed', String(m.on));
      b.onclick = () => m.on || this.press(m);
    });
    this.slide();
  }

  /** The thumb lies under the chosen word. */
  slide() {
    const b = this.el.querySelector('[aria-pressed=true]');
    if (b) Object.assign(this.thumb.style, { left: `${b.offsetLeft}px`, width: `${b.offsetWidth}px` });
  }

  /** Beside the rail's last column, which a short window wraps into two. */
  place(left) {
    this.el.style.left = `${left}px`;
  }
}
