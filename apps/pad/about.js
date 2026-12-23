// What the part picked in 3D is called, what it is and what is known of it (K2e). Every change is the row `describe`, which
// a program calls with the same fields.

import { h, esc } from './dom.js';
import { icon } from './icons.js';
import { choose, field } from './popup.js';

const ROLES = ['wall', 'slab', 'roof', 'column', 'beam', 'stair', 'railing', 'door', 'window', 'opening', 'covering', 'furniture'];
const called = (role) => role[0].toUpperCase() + role.slice(1);

/** What is typed for a property: nothing takes it away, a number is a number, yes and no are what they say. */
const read = (text) => {
  if (text === '') return null;
  if (/^(yes|no)$/i.test(text)) return /^yes$/i.test(text);
  return Number.isFinite(Number(text)) ? Number(text) : text;
};
const shown = (said) => (said === true ? 'yes' : said === false ? 'no' : String(said));

export class PartAbout {
  /** `call(args)` runs the row. */
  constructor(call) {
    this.call = call;
    this.key = '';
    this.shut = null; // the part whose panel was closed, until another is picked
    this.el = h('div', { id: 'part-about', class: 'panel popup', role: 'group', 'aria-label': 'The part that is picked' });
    // A key typed in a field is not a tool's.
    this.el.addEventListener('keydown', (e) => e.stopPropagation());
    document.body.append(this.el);
  }

  /** Shows a part's row, as the module of the solids tells it; null when none is picked. */
  show(row) {
    if (row?.id !== this.shut) this.shut = null;
    const on = Boolean(row) && !this.shut;
    this.el.classList.toggle('on', on);
    if (!on) return void (this.key = '');
    const { id, name, role = '', props = {} } = row;
    const key = JSON.stringify([id, name, role, props]);
    if (key === this.key) return;
    this.key = key;
    const set = (args) => this.call({ part: id, ...args });
    const about = (prop, to) => set({ about: [{ name: prop, to }] });
    const shut = () => ((this.shut = id), this.show(row));
    const head = h('div', { class: 'head' });
    head.append(h('span', { class: 'title' }, esc(name)), h('button', { class: 'ib', title: 'Close', 'aria-label': 'Close', onclick: shut }, icon('close', 16)));
    const kind = h('label', { class: 'field' }, '<span>Is a</span>');
    kind.append(choose('What the part is', [['', 'Not said'], ...ROLES.map((r) => [r, called(r)])], role, (r) => set({ role: r || null })));
    const known = Object.entries(props).map(([prop, said]) => field(prop, { value: shown(said), hint: 'empty takes it away' }, (text) => {
      if (text !== shown(said)) about(prop, read(text));
    }));
    // A new one in one line: its name, a colon and what it says.
    const add = field('Add', { value: '', hint: 'Fire rating: EI 30' }, (text) => {
      const [, prop, said] = /^([^:]+):(.+)$/.exec(text) ?? [];
      if (prop) about(prop.trim(), read(said.trim()));
    });
    const title = field('Name', { value: name }, (text) => text && text !== name && set({ name: text }));
    this.el.replaceChildren(head, title, kind, ...known, add);
  }
}
