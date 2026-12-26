// The key that a finger has for Enter (design system, `CommandOrder`): left of the command key, and beside it, in a pill, what it
// confirms: the things that are picked for a command, or the place where a slide in a 3D view came to rest (`sight.js`). It
// shows only while there is something to confirm.

import { h } from './dom.js';
import { key } from './keys.js';

const SIGN = '<svg width="24" height="24" viewBox="0 0 24 24" aria-hidden="true"><path fill="#5E6A3C" d="M3.9 13.5L4.1 14L4.4 14.5L4.6 14.9L4.9 15.4L5.2 15.7L5.5 16.1L5.8 16.5L6.2 16.8L6.6 17.1L7 17.4L7.5 17.6L7.9 17.9L8.3 18.1L8.7 18.5L9.1 18.8L9.4 19.1L10.5 18.1L10.1 17.8L9.8 17.4L9.4 17.1L9.2 16.7L8.9 16.3L8.6 15.8L8.3 15.5L8 15.1L7.8 14.6L7.4 14.3L7.1 13.9L6.8 13.5L6.4 13.2L6.1 12.9L5.7 12.5L5.3 12.3ZM10.8 19.2L11.5 18.5L12.3 17.8L13 17L13.7 16.2L14.4 15.4L15.1 14.6L15.7 13.8L16.2 12.9L16.9 12.1L17.4 11.2L18 10.3L18.5 9.4L19 8.4L19.6 7.6L20.2 6.7L20.8 5.9L19.6 4.9L19 5.8L18.4 6.6L17.8 7.5L17.1 8.3L16.4 9L15.7 9.8L15 10.6L14.3 11.4L13.6 12.2L12.9 13L12.3 13.8L11.7 14.6L11 15.4L10.4 16.3L9.8 17.1L9.2 18Z"/></svg>';

export class Confirm {
  constructor() {
    this.things = this.place = null; // what each has to confirm: `{ words, does }`
    this.says = h('span');
    this.key = key(true, { type: 'button', onclick: () => (this.place ?? this.things)?.does() }, SIGN);
    this.el = h('div', { id: 'confirm' });
    this.el.append(this.says, this.key);
    document.body.append(this.el);
  }

  /** A place goes before the things: those were confirmed to get there. */
  has(what) {
    Object.assign(this, what);
    const now = this.place ?? this.things;
    this.el.classList.toggle('on', Boolean(now));
    if (!now) return; // the words stay while it fades
    this.says.textContent = now.words;
    this.says.hidden = !now.words;
    this.key.setAttribute('aria-label', now.words ? `Confirm: ${now.words}` : 'Confirm');
  }
}
