// The window of the materials (4.6, V291) and its key, under the one of Properties: what the project is made of. A tap gives one
// to the solids that are picked; with none picked it shows where it is. The + opens the library. The pad says what there is
// (crates/sketchbook/src/pad/materials.rs) and the rows `describe` and `material` change it; this file paints it.

import { h, esc } from './dom.js';
import { icon, keyIcon } from './icons.js';
import { key } from './keys.js';
import { PanelFrame } from './panelframe.js';
import { actions, choose, holds, note, slider, typed } from './popup.js';
import { SHAPES, swatch } from './swatch.js';

const TITLE = 'Materials (MAT, Ctrl 5)';
const count = (n) => `${n} solid${n === 1 ? '' : 's'}`;
/** A small picture of it, or a spot of its colour where there are no graphics to paint one. */
function patch(look, shape = 'ball', size = 20) {
  const { colour, clear } = look;
  const picture = swatch(look, shape, size);
  const spot = h('i', { class: picture ? 'patch seen' : 'patch', style: `--c:${colour};--clear:${Number(clear)};width:${size}px;height:${size}px` });
  if (picture) spot.append(picture);
  return spot;
}
/** A row that one taps: the picture, its name and how many solids are of it. */
function named(attrs, look, count = '') {
  const row = h('button', { class: 'one', ...attrs }, `<span>${esc(look.name)}</span>${count}`);
  row.prepend(patch(look));
  return row;
}

export class Materials {
  /** `side` holds the window; `send(cmd)` runs a pad command; `seen()`: 3D is in sight; `alone()`: what is said is of the picked place alone, as Properties has it. */
  constructor(side, send, seen, alone) {
    Object.assign(this, { send, seen, alone, state: null, shown: '', opened: null, library: false, stays: null, lit: null, shape: 'ball', coming: null });
    this.key = key(false, { id: 'materials-key', title: TITLE, 'aria-label': TITLE, 'aria-controls': 'materials', onclick: () => this.toggle() }, keyIcon('materials'));
    this.el = h('div', { id: 'materials', class: 'panel', role: 'dialog', 'aria-label': 'Materials' });
    document.body.append(this.key, this.el);
    this.frame = new PanelFrame(side, this.el, {
      id: 'materials', name: 'Materials', sign: keyIcon('materials'), key: this.key, toggle: () => this.toggle(), thirds: 3,
      at: () => 4, // over the one of the scenes
    });
    holds(this);
    this.says = h('span', { class: 'f-about', role: 'status' });
    this.more = h('button', { class: 'does', onclick: () => this.shelf(!this.library) });
    this.frame.last.append(this.says, this.more);
    const { rows } = this.frame;
    rows.addEventListener('pointerover', (e) => this.light(e.target.closest('[data-is]')?.dataset.is ?? this.stays));
    rows.addEventListener('pointerleave', () => this.light(this.stays));
    this.el.addEventListener('keydown', (e) => {
      if (e.target.matches('input')) e.stopPropagation(); // a key typed in a field is not a tool's
      if (e.key !== 'Escape' || e.defaultPrevented || !(this.library || this.opened)) return;
      e.preventDefault(); // back to the list first
      this.opened = null;
      this.shelf(false);
    });
  }

  toggle() {
    if (!this.frame.bring()) this.send({ do: 'run', id: 'material' });
  }

  /** The solids that are picked, and in sight. */
  get picked() {
    return (this.seen() && this.state.solids) || [];
  }

  light(material) {
    if (material === this.lit) return;
    this.lit = material;
    this.send({ do: 'light_of', material });
  }

  shelf(on) {
    this.library = on;
    this.fill();
  }

  row(id, args) {
    return this.send({ do: 'row', id, sheet: this.state.sheet, args }) !== false;
  }

  /** Gives it to what is picked, as one step; with nothing picked its solids stay lit, till the next press. */
  give(material) {
    if (!this.picked.length) {
      this.stays = this.stays === material ? null : material;
      return this.light(this.stays);
    }
    const one = this.alone();
    const to = new Map(this.picked.map(({ part, place }) => (one && place != null ? [`${part} ${place}`, { part, place }] : [part, { part }])));
    this.row('describe', [...to.values()].map((at) => ({ ...at, material })));
  }

  /** From the library: the project has it then, and what is picked is of it. */
  take(name) {
    if (this.picked.length) this.give(name);
    else this.row('material', { material: name });
    this.shelf(false);
  }

  render(s) {
    this.state = s;
    this.key.disabled = s.modes.some((m) => m.on && m.id === 'sketch'); // a sketch has no materials
    const { materials } = s;
    if (!materials) Object.assign(this, { shown: '', stays: null, lit: null, opened: null, library: false });
    if (this.picked.length) this.stays = null;
    const copy = this.coming && materials?.own.find((one) => one.name === this.coming);
    if (copy) Object.assign(this, { opened: copy.id, coming: null });
    this.frame.show(Boolean(materials));
    this.fill();
  }

  fill() {
    const m = this.state?.materials;
    if (!m || this.held) return;
    const now = JSON.stringify([m, this.picked, this.library, this.opened]);
    if (now === this.shown) return;
    this.shown = now;
    const { rows, sub } = this.frame;
    const { scrollTop } = rows;
    const at = document.activeElement?.closest?.('#materials [data-is]')?.dataset.is;
    sub.textContent = this.library ? 'Library' : m.own.length ? String(m.own.length) : '';
    const has = m.own.find((one) => one.held); // all that is picked is of it
    const what = count(this.picked.length);
    this.says.textContent = !this.picked.length ? 'Nothing picked' : has ? `${what}: ${has.name}` : `To ${what}`;
    this.more.textContent = this.library ? 'Back' : '+ Library';
    this.more.title = this.library ? 'Back to what the project has' : 'More materials, from the library';
    if (this.library) rows.replaceChildren(...this.shelves(m.library));
    else if (m.own.length) rows.replaceChildren(...m.own.flatMap((one) => this.one(one)));
    else rows.replaceChildren(note('Nothing has a material yet.'), note('Take one from the library, or pick a solid first and it gets it.'));
    rows.scrollTop = scrollTop;
    if (at) rows.querySelector(`[data-is="${CSS.escape(at)}"]`)?.focus({ preventScroll: true });
  }

  shelves(library) {
    if (!library.length) return [note('The project has all of it.')];
    return library.map((k) => named({ title: this.picked.length ? `Give ${k.name} to what is picked` : `Add ${k.name}`, onclick: () => this.take(k.name) }, k));
  }

  one(m) {
    const title = this.picked.length ? `Give ${m.name} to what is picked` : `Show where ${m.name} is`;
    const give = named({ 'data-is': m.id, title, 'aria-pressed': String(m.held), onclick: () => this.give(m.id) }, m, `<b>${m.solids}</b>`);
    const open = this.opened === m.id;
    const says = m.own ? `Change ${m.name}` : `Another in place of ${m.name}`;
    const change = h('button', { class: 'ib', title: says, 'aria-label': says, 'aria-expanded': String(open), onclick: () => ((this.opened = open ? null : m.id), this.fill()) }, icon('settings', 14));
    const row = h('div', { class: 'both' });
    row.append(give, change);
    if (!open) return [row];
    const box = h('div', { class: 'change', role: 'group', 'aria-label': m.name });
    box.append(...(m.own ? this.change(m) : this.instead(m)));
    return [row, box];
  }

  /** What is put wherever it is, as one step: another of the project, or one of the library. */
  instead(m) {
    if (!m.solids) return [];
    const { own, library } = this.state.materials;
    const others = [...own.filter((one) => one.own && one.id !== m.id), ...library].map(({ name }) => [name, name]);
    const field = h('label', { class: 'field', title: `What is put wherever ${m.name} is` }, '<span>Replace by</span>');
    field.append(choose('Replace by', [['', 'Choose…'], ...others], '', (name) => {
      this.opened = null;
      this.row('material', { material: name, replaces: m.id });
    }));
    return [field];
  }

  /** A new one that begins as it, by the next name that is free, with its settings open. */
  copy(m) {
    const { own, library } = this.state.materials;
    const taken = new Set([...own, ...library].map((one) => one.name.toLowerCase()));
    let n = 2;
    while (taken.has(`${m.name} ${n}`.toLowerCase())) n += 1;
    const name = `${m.name} ${n}`;
    if (this.row('material', { material: name, like: m.id })) this.coming = name;
  }

  /** What can be changed of it: its name, its colour, how it shines, how clear it is. All that is of it follows. */
  change(m) {
    const set = (what) => this.row('material', { material: m.id, ...what });
    const name = h('label', { class: 'field' }, '<span>Name</span>');
    name.append(typed({ value: m.name, label: 'Name' }, (to) => to && to !== m.name && set({ rename: to })));
    const now = { ...m }; // as its settings stand while a hand still moves them
    const shapes = Object.keys(SHAPES);
    const next = () => shapes[(shapes.indexOf(this.shape) + 1) % shapes.length];
    const large = h('button', { class: 'large', onclick: () => ((this.shape = next()), shown()) });
    const shown = (what) => {
      large.replaceChildren(patch(Object.assign(now, what), this.shape, 96));
      large.title = `${m.name} as a ${this.shape}. Tap for a ${next()}`;
    };
    shown();
    const colour = h('label', { class: 'field' }, '<span>Colour</span>');
    colour.oninput = (e) => shown({ colour: e.target.value });
    colour.append(h('input', { type: 'color', value: m.colour, 'aria-label': 'Colour', onchange: (e) => set({ colour: e.target.value }) }));
    const clear = slider('See through', { min: 0, max: 95, step: 5, value: Math.round(m.clear * 100) }, (n) => set({ clear: n / 100 }));
    clear.oninput = (e) => shown({ clear: Number(e.target.value) / 100 });
    const gloss = slider('Matt to glossy', { min: 0, max: 100, step: 5, value: Math.round(m.gloss * 100) }, (n) => set({ gloss: n / 100 }));
    gloss.oninput = (e) => shown({ gloss: Number(e.target.value) / 100 });
    gloss.title = 'It shows in a light: see the window of the scenes';
    const metal = h('label', { class: 'field', title: 'It mirrors in its own colour, where the view has a light' }, '<span>Metal</span>');
    metal.append(Object.assign(h('input', { type: 'checkbox', 'aria-label': 'Metal', onchange: (e) => set({ metal: e.target.checked }) }), { checked: m.metal }));
    const why = m.free ? `Remove ${m.name}` : 'Something is of it, so it stays';
    const keys = actions([
      { text: 'Copy', title: `A new material that begins as ${m.name}`, run: () => this.copy(m) },
      { text: 'Remove', title: why, disabled: !m.free, danger: true, run: () => set({ remove: true }) },
    ]);
    return [large, name, colour, gloss, metal, clear, ...this.instead(m), keys];
  }
}
