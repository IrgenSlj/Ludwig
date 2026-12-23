// Modes of one's own (PLAN M1, V134): a copy of one of ours, the tools it shows and its name. The pad keeps the list with the
// settings and says which tools there are (`offer`); this panel shows both, changes the one in hand and sends each change back at once.

import { h, esc } from './dom.js';
import { Popup, actions, field, note } from './popup.js';

export class ModeSets {
  /** `take(mode)` goes to a mode the pad sent; `exact()` brings the module with the exact tools, where it is not there yet. */
  constructor(pad, send, take, exact) {
    Object.assign(this, { pad, send, take, exact });
    this.popup = new Popup('mode-sets', 'Modes');
    const close = this.popup.close.bind(this.popup);
    this.popup.close = () => close() && (send({ do: 'own_modes', offer: false }), true);
  }

  /** The modes a person made, as the settings have them. */
  get own() {
    return this.pad.chrome().prefs.own_modes ?? [];
  }

  /** Opens under the switch, which stays in sight as names change. */
  async show(el) {
    await this.exact();
    // The tools first, so that the panel opens at its full size.
    this.send({ do: 'own_modes', offer: true });
    this.popup.show(el, () => 'Modes', () => this.rows());
    const { left, right, bottom } = el.getBoundingClientRect();
    this.popup.at = { left, right, top: bottom + 8 };
    this.popup.fill();
  }

  render() {
    if (this.popup.open) this.popup.fill();
  }

  /** Sends the list, and goes to the mode of this name. */
  keep(modes, name) {
    this.send({ do: 'own_modes', modes });
    const m = this.pad.chrome().own_modes?.find((o) => o.name === name);
    if (m && !m.on) this.take(m);
    this.popup.fill();
  }

  /** A copy of a mode under a free name: of one of ours all it has, of one's own the tools on its list. */
  copy(name, from, rows) {
    const { own } = this;
    const free = [...Array(own.length + 1).keys()].map((n) => `${name} copy${n ? ` ${n + 1}` : ''}`).find((t) => !own.some((o) => o.name === t));
    this.keep([...own, { name: free, from, rows }], free);
  }

  rows() {
    const { modes, own_modes: views = [], offer = [] } = this.pad.chrome();
    const { own } = this;
    const row = (m, press, copy) => {
      const el = h('div', { class: 'view-set' });
      el.append(
        h('button', { 'aria-pressed': String(m.on), title: m.name, onclick: press }, `<span>${esc(m.name)}</span>`),
        h('button', { class: 'offer', title: `A mode of your own that starts as ${m.name}`, onclick: copy }, 'Copy'),
      );
      return el;
    };
    const list = [
      ...modes.filter((m) => m.id !== '3d').map((m) => row(m, () => m.on || this.take(m), () => this.copy(m.name, m.id))),
      ...views.map((m) => row(m, () => m.on || this.take(m), () => this.copy(m.name, m.from, own.find((o) => o.name === m.name).rows))),
    ];
    const at = own.findIndex((o) => o.name === views.find((m) => m.on)?.name);
    return [...list, ...(at < 0 ? [note('Copy a mode to make your own: put in the tools you use most, and name it.')] : this.change(own, at, offer))];
  }

  /** What there is to change in one's own mode: its name and its tools. */
  change(own, at, offer) {
    const it = own[at];
    const put = (change, name = it.name) => this.keep(own.map((o) => (o === it ? { ...o, ...change } : o)), name);
    const listed = offer.flatMap((g) => g.rows).filter((r) => it.rows.includes(r.id));
    const groups = offer.map((g) => {
      const row = h('div', { class: 'mode-tools', role: 'group', 'aria-label': g.name }, `<span class="label">${esc(g.name)}</span>`);
      for (const r of g.rows) {
        const on = it.rows.includes(r.id);
        // A mode keeps one tool at least.
        const last = on && listed.length === 1;
        row.append(h('button', {
          'aria-pressed': String(on), disabled: last ? '' : null, title: `${on ? 'Take out' : 'Put in'}: ${r.name}`,
          onclick: () => put({ rows: on ? it.rows.filter((id) => id !== r.id) : [...it.rows, r.id] }),
        }, esc(r.name)));
      }
      return row;
    });
    return [
      field('Name', { value: it.name }, (name) => {
        if (name && name !== it.name && !own.some((o) => o.name === name)) put({ name }, name);
      }),
      ...groups,
      actions([{ text: 'Remove', title: `Remove ${it.name}`, danger: true, run: () => this.keep(own.filter((o) => o !== it), null) }]),
    ];
  }
}
