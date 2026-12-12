// The tool keys: one big key per group, washed in the group's colour and showing its last used tool. A tap picks
// that tool; holding opens the group's tools beside the rail, and a pointer resting on it previews them. An
// instrument picked is laid on the desk and has the turn while the tool stays in hand; Escape takes it away, Enter
// hands the turn back. The key of whatever has the turn shows pressed (the pad says which: `current`); a key with
// an instrument out wears a dot. The keys keep their order in the rail by `order`, so the value keys can sit under
// the key of the tool that runs (`slot`).

import { esc } from './dom.js';
import { keyIcon } from './icons.js';
import { key, bind } from './keys.js';

export class Tools {
  /** `tray` holds the group keys; `column` shows a group's tools; `send(cmd)` runs a pad command. */
  constructor(tray, column, send) {
    this.tray = tray;
    this.column = column;
    this.send = send;
    this.keys = new Map(); // group id -> key
    this.state = null;
  }

  render(s) {
    this.state = s;
    const ids = s.groups.map((g) => g.id).join();
    if (ids !== this.ids) this.build(s, ids);
    for (const g of s.groups) {
      const k = this.keys.get(g.id);
      const entry = g.entries.find((e) => e.id === g.last);
      const on = g.on;
      k.setAttribute('aria-pressed', String(on));
      k.classList.toggle('latched', on && s.latched);
      k.classList.toggle('out', g.entries.some((e) => s.desk.includes(e.id)));
      k.setAttribute('aria-label', `${g.name}: ${entry.name}`);
      k.title = `${entry.name} · hold for ${g.name.toLowerCase()}`;
      if (k.dataset.shows !== g.last) {
        k.dataset.shows = g.last;
        k.innerHTML = keyIcon(g.last, true);
      }
      if (this.column.shows(k)) this.mark();
    }
  }

  build(s, ids) {
    this.ids = ids;
    this.keys.clear();
    this.tray.replaceChildren(
      ...s.groups.map((g, i) => {
        const k = key(true, { 'data-hue': g.id, 'aria-haspopup': 'true', 'aria-expanded': 'false' });
        k.style.order = String(2 * i + 2);
        bind(k, this.column, {
          tap: () => this.pick(g.id),
          open: (focus) => this.open(g.id, focus),
          preview: () => this.open(g.id, false, true),
        });
        this.keys.set(g.id, k);
        return k;
      }),
    );
  }

  open(id, focus, preview = false) {
    const s = this.state;
    const g = s.groups.find((x) => x.id === id);
    const items = g.entries.map((e) =>
      key(
        false,
        {
          'data-hue': g.id,
          'data-pick': e.id,
          'aria-label': e.name,
          'aria-pressed': String(e.id === s.current),
          onclick: () => this.pick(e.id),
        },
        `${keyIcon(e.id)}<span class="name">${esc(e.name)}</span>`,
      ),
    );
    this.column.show(this.keys.get(id), items, { focus, label: g.name, preview });
    this.mark();
  }

  /** The open column's keys: pressed for what has the turn, dotted for an instrument out. */
  mark() {
    const s = this.state;
    this.column.mark((b) => b.dataset.pick === s.current);
    for (const b of this.column.el.children) b.classList.toggle('out', s.desk.includes(b.dataset.pick));
  }

  pick(tool) {
    this.column.close();
    this.send({ do: 'pick', tool });
  }

  /** The rail `order` right under group `id`'s key, or after every key when there is none. */
  slot(id) {
    const k = id && this.keys.get(id);
    return k ? Number(k.style.order) + 1 : 1000;
  }

  /** The key of the group in hand, for what sits beside it. */
  active() {
    return this.state && this.keys.get(this.state.group);
  }
}
