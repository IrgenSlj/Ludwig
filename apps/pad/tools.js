// The tool keys: one big key per group, washed in the group's colour and showing its last used tool. A tap picks
// that tool; holding opens the group's tools beside the rail. An instrument picked is laid on the desk (picked again,
// put away) and the tool stays in hand; its key stays lit while it is out, and so does its group's.

import { esc } from './dom.js';
import { icon } from './icons.js';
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
      const on = g.id === s.group;
      k.setAttribute('aria-pressed', String(on));
      k.classList.toggle('latched', on && s.latched);
      k.classList.toggle('out', g.entries.some((e) => s.desk.includes(e.id)));
      k.setAttribute('aria-label', `${g.name}: ${entry.name}`);
      k.title = `${entry.name} · hold for ${g.name.toLowerCase()}`;
      if (k.dataset.shows !== g.last) {
        k.dataset.shows = g.last;
        k.innerHTML = icon(g.last, 30);
      }
      if (this.column.shows(k)) this.column.mark((b) => this.lit(b.dataset.pick));
    }
  }

  build(s, ids) {
    this.ids = ids;
    this.keys.clear();
    this.tray.replaceChildren(
      ...s.groups.map((g) => {
        const k = key(true, { 'data-hue': g.id, 'aria-haspopup': 'true', 'aria-expanded': 'false' });
        bind(k, this.column, {
          tap: () => this.pick(g.id),
          open: (focus) => this.open(g.id, focus),
        });
        this.keys.set(g.id, k);
        return k;
      }),
    );
  }

  open(id, focus) {
    const g = this.state.groups.find((x) => x.id === id);
    const items = g.entries.map((e) =>
      key(
        false,
        {
          'data-hue': g.id,
          'data-pick': e.id,
          'aria-label': e.name,
          'aria-pressed': String(this.lit(e.id)),
          onclick: () => this.pick(e.id),
        },
        `${icon(e.id, 22)}<span class="name">${esc(e.name)}</span>`,
      ),
    );
    this.column.show(this.keys.get(id), items, { focus, label: g.name });
  }

  /** The tool in hand, or an aid out on the desk. */
  lit(id) {
    return id === this.state.tool || this.state.desk.includes(id);
  }

  pick(tool) {
    this.column.close();
    this.send({ do: 'pick', tool });
  }

  /** The key of the active group, for what sits beside it. */
  active() {
    return this.state && this.keys.get(this.state.group);
  }
}
