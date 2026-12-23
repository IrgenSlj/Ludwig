// Where 3D is looked at from (PLAN W2a): one key for each of the module's places, and under them the views the project
// keeps, by their names. A kept view is kept, renamed and removed by the row `view`, as a program does it.

import { h, rename } from './dom.js';

export class Places {
  /** `go(kind, i)` looks from the place or the kept view at `i`; `stand()` says where the view stands; `row(args)` calls the row. */
  constructor(doc, { go, stand, row }) {
    this.el = doc.getElementById('places');
    this.kept = this.el.querySelector('.kept');
    this.row = row;
    this.stand = stand;
    this.go = go;
    this.names = [];
    this.at = null; // the kept view looked from, until the view is moved
    // In the order of `view::From::ALL`.
    this.el.querySelectorAll('.set [data-place]').forEach((key, i) => key.addEventListener('click', () => go('STAND', i)));
    this.el.querySelector('.keep').addEventListener('click', () => this.keep());
  }

  show(on) {
    this.el.hidden = !on;
  }

  /** The kept views, as the module read them from the book. */
  read(names) {
    this.names = names;
    if (!names.includes(this.at)) this.at = null;
    this.fill();
  }

  fill() {
    if (this.kept.querySelector('input')) return; // a name is being typed
    const key = (text, does, attrs = {}) => {
      const b = h('button', { onclick: does, ...attrs });
      b.textContent = text;
      return b;
    };
    this.kept.replaceChildren(
      ...this.names.flatMap((name, i) => {
        const on = name === this.at;
        const look = () => (this.go('KEPT', i), (this.at = name), this.fill());
        const own = key(name, look, { 'aria-pressed': String(on) });
        if (!on) return [own];
        const again = (to) => ((this.at = to), this.row({ kept: name, name: to }));
        return [
          own,
          key('Rename', () => rename(own, name, 'Name of the view', again, () => this.fill()), { class: 'does' }),
          key('Remove', () => this.row({ kept: name, remove: true }), { class: 'does' }),
        ];
      }),
    );
  }

  /** The view was moved, so it is no longer a kept one. */
  left() {
    if (this.at === null) return;
    this.at = null;
    this.fill();
  }

  /** Asks for a name, a free one already typed, and keeps the view as it stands. */
  keep() {
    let n = 1;
    while (this.names.some((name) => name.toLowerCase() === `view ${n}`)) n++;
    const slot = this.kept.appendChild(h('button'));
    const as = (name) => ((this.at = name), this.row({ kept: name, stand: this.stand() }));
    rename(slot, '', 'Name of the view', as, () => this.fill());
    const input = this.kept.querySelector('input');
    input.value = `View ${n}`;
    input.select();
  }
}
