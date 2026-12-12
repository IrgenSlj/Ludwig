// A panel beside the rail, opened by a rail key. It closes on its key again, on a press outside it and on Escape.

import { onPressOutside, beside } from './dom.js';

export class Panel {
  constructor(el) {
    this.panel = el;
    this.anchor = null;
    this.unlisten = null;
    el.addEventListener('keydown', (e) => {
      if (e.key !== 'Escape') return;
      e.stopPropagation();
      this.close();
    });
  }

  get open() {
    return this.anchor !== null;
  }

  toggle(anchor) {
    if (this.anchor) return this.close();
    this.anchor = anchor;
    anchor.setAttribute('aria-expanded', 'true');
    this.panel.classList.add('on');
    this.fill();
    this.unlisten = onPressOutside([this.panel, anchor, ...this.inside()], () => this.close());
    return true;
  }

  /** Elements beside the panel that belong to it: a press in them keeps it open. */
  inside() {
    return [];
  }

  /** Builds the panel's contents as it opens, then places it; a panel kept up to date by `render` only places. */
  fill() {
    this.place();
  }

  place() {
    if (this.anchor) beside(this.panel, this.anchor);
  }

  close() {
    if (!this.anchor) return false;
    this.panel.classList.remove('on');
    this.anchor.setAttribute('aria-expanded', 'false');
    this.anchor = null;
    this.unlisten?.();
    this.unlisten = null;
    return true;
  }
}
