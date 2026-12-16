// The mode switch beside the mark (ludwig_ops::modes; board "Modes", option B): one switch with a word for each mode
// the program offers; the inked thumb slides to the chosen one. The pad sends only the modes that do something, and
// none under two, so a lone mode shows no switch. This file draws them and passes a press on.

import { esc } from './dom.js';

export class Modes {
  /** `press(mode)` acts on a mode the pad sent: `{id, name, on, state}`. */
  constructor(el, press) {
    this.el = el;
    this.press = press;
    this.shown = null; // so that no modes, the first time, still hides the switch
    this.thumb = document.createElement('span');
    this.thumb.className = 'thumb';
  }

  render(modes) {
    // Rebuilt only when the words change, so the thumb is kept and slides.
    const sig = modes.map((m) => `${m.id}:${m.name}:${m.state}`).join();
    if (sig !== this.shown) {
      this.shown = sig;
      this.el.hidden = modes.length === 0;
      this.el.style.setProperty('--n', String(modes.length));
      this.el.replaceChildren(this.thumb, ...modes.map((m) => {
        const b = document.createElement('button');
        b.title = m.name;
        b.innerHTML = `<span>${esc(m.name)}</span>`;
        return b;
      }));
    }
    modes.forEach((m, i) => {
      const b = this.el.children[i + 1];
      b.setAttribute('aria-pressed', String(m.on));
      b.onclick = () => m.on || this.press(m);
      if (m.on) this.el.style.setProperty('--i', String(i));
    });
  }

  /** Beside the rail's last column, which a short window wraps into two. */
  place(left) {
    this.el.style.left = `${left}px`;
  }
}
