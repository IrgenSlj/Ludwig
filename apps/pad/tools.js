// The tool keys: one big key per group, washed in the group's colour and showing its last used tool. A tap picks
// that tool; holding opens the group's tools beside the rail, and a pointer resting on it previews them. An
// instrument picked is laid on the desk and has the turn while the tool stays in hand; Escape takes it away, Enter
// hands the turn back. The key of whatever has the turn shows pressed (the pad says which: `current`); a key with
// an instrument out wears a dot. The keys keep their order in the rail by `order`; the value keys sit under the last.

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
      k.title = `${entry.name}${entry.by && ` (${entry.by})`} · hold for ${g.name.toLowerCase()}`;
      // The group's own icon (Modify, Issue) until one of its tools is picked, then the tool it gives; the group's
      // icon also where the tool has none.
      const shows = !g.used && keyIcon(g.id, true) ? g.id : g.last;
      if (k.dataset.shows !== shows) {
        k.dataset.shows = shows;
        k.innerHTML = keyIcon(shows, true) || keyIcon(g.id, true);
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
          tap: () => this.pick(this.state.groups.find((x) => x.id === g.id)?.last ?? g.id),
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
        `${keyIcon(e.id)}<span class="name">${esc(e.name)}${e.by && `<kbd>${esc(e.by)}</kbd>`}</span>`,
      ),
    );
    this.column.show(this.keys.get(id), items, { named: true, focus, label: g.name, preview });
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

  /** The key of the group in hand, for what sits beside it. */
  active() {
    return this.state && this.keys.get(this.state.group);
  }
}
