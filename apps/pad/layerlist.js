// The project's layers, one of the lists of the window (lists.js; design system, `Layers`; R2b, V237): each in the system it is listed
// under, with its colour, how much lies on it, an eye of three steps and a lock. The one in hand is dark: what is drawn goes
// there. A layer that is dragged onto another makes a system of both. Every change is a pad command, undone like a stroke.
// While one placed view is selected, the eyes show and hide the layers in that view alone.

import { h, esc, rename } from './dom.js';
import { icon } from './icons.js';
import { LayerSettings } from './layersettings.js';
import { listed } from './listed.js';
import { keys, note } from './popup.js';

/** The layer the lines of a grid lie on: its name opens the window of the grid. */
const GRID = 'Grid';
/** What the eye says of each step, and what a press does. */
const EYES = [['eye', 'Shown', 'fade'], ['eye_faded', 'Faded', 'hide'], ['eye_shut', 'Hidden', 'show']];
const STEPS = [{ hidden: false, faded: false }, { hidden: false, faded: true }, { hidden: true, faded: false }];
/** A pointer that moves this far drags, px; a finger holds as long as this first, ms. */
const DRAGS = 4;
const HOLD = 400;
/** On offer as the name of a system (V256): a person takes one, or types another. */
const SYSTEMS = ['Structure', 'Facade', 'Circulation', 'Electrical', 'Mechanical', 'Landscape', 'Interior'];

const plural = (n, one) => `${n} ${one}${n === 1 ? '' : 's'}`;
/** The first of `Layer 1`, `Layer 2` that is not in use. */
const free = (word, used) => {
  let n = 1;
  while (used.some((name) => name.toLowerCase() === `${word} ${n}`.toLowerCase())) n++;
  return `${word} ${n}`;
};

export class LayerList {
  /** `lists` is the window; `send(cmd)` runs a pad command; `held()` tells how much lies on each layer; `grid()` opens the grid's window. */
  constructor(lists, send, held, grid) {
    Object.assign(this, { lists, frame: lists.frame, el: lists.el, send, held, grid, state: null, spread: new Set(), naming: null, soon: null, drag: null, shown: '' });
    this.settings = new LayerSettings(send, this, SYSTEMS);
    this.el.addEventListener('keydown', (e) => this.pressed(e));
    this.dragged();
  }

  /** Whether it is the list that shows. */
  get on() {
    return this.lists.on && this.lists.now === 'layers';
  }

  get all() {
    return this.state.layers;
  }

  /** How much lies on a layer; `null` is what lies on none. */
  lies(id) {
    return this.much.find((m) => m.id === id) ?? { items: 0, sheets: 0, solids: 0 };
  }

  render(s) {
    this.state = s;
    const { soon } = this;
    this.soon = null;
    soon?.();
    if (soon && this.on) this.fill(true);
    this.settings.popup.fill();
  }

  /** The rows as they are listed: a system where its first layer stands, with all of its layers. */
  rowsOf(list) {
    const rows = [];
    for (const l of list) {
      const system = l.system && rows.find((r) => r.system === l.system);
      if (system) system.layers.push(l);
      else rows.push(l.system ? { system: l.system, layers: [l] } : { layers: [l] });
    }
    return rows;
  }

  fill(anew = false) {
    if (!this.on || this.drag?.moves) return;
    this.much = this.held();
    const { all } = this;
    const now = JSON.stringify([all, this.much, this.naming]);
    if (now === this.shown && !anew) return;
    // What is typed is not taken away under the person's hand.
    if (!anew && this.el.contains(document.activeElement) && document.activeElement.matches('input')) return;
    this.shown = now;
    const rows = this.rowsOf(all.list);
    const systems = rows.filter((r) => r.system);
    const inHand = all.list.find((l) => l.id === (all.picked ?? null)) ?? null;
    const layers = plural(all.list.length, 'layer');
    this.frame.sub.textContent = all.view !== null ? `in the view of ${all.view}` : systems.length ? `${plural(systems.length, 'system')}, ${layers}` : all.list.length ? layers : '';
    const box = this.frame.rows;
    const { scrollTop } = box;
    const stops = [...this.el.querySelectorAll('button')];
    const at = stops.indexOf(document.activeElement);
    const none = this.much.every((m) => m.items + m.solids === 0);
    box.replaceChildren(...[
      all.titled === undefined ? null : this.title(all),
      all.list.some((l) => l.name === GRID) ? null : this.gridless(),
      this.layer({ id: null, name: 'No layer' }, !inHand),
      ...rows.flatMap((r) => (r.system ? this.system(r, inHand) : [this.layer(r.layers[0], r.layers[0] === inHand)])),
      ...(none ? [note('Nothing is drawn yet.'), note('What you draw goes on the dark layer.')] : []),
    ].filter(Boolean));
    box.scrollTop = scrollTop;
    this.frame.last.replaceChildren(...this.foot(inHand));
    if (at >= 0) this.el.querySelectorAll('button')[at]?.focus();
    this.name();
  }

  /** Of the selected view: whether its name and scale are written under it. */
  title({ titled, placed }) {
    const run = () => this.send({ do: 'row', id: 'place_view', sheet: this.state.sheet, args: { view: placed, titled: !titled } });
    return keys('', [{ text: 'Title', title: 'Its name and scale, written under the view', pressed: titled }], run);
  }

  /** The row of a system, and under it those of its layers where it is spread. */
  system({ system, layers }, inHand) {
    const open = this.spread.has(system);
    const all = layers.map((l) => l.id);
    const eyes = layers.map((l) => this.eye(l));
    const alike = eyes.every((e) => e === eyes[0]);
    const seen = eyes.filter((e) => e === 0).length;
    const el = this.row(system, { ids: all, at: alike ? eyes[0] : 0, alike, locked: layers.every((l) => l.locked), much: alike ? layers.length : `${seen} of ${layers.length}` });
    el.classList.add('system');
    el.dataset.system = system;
    const name = h('button', {
      class: 'name', 'aria-expanded': String(open), title: 'Press to unfold, twice to choose all of it',
      onclick: () => this.open(system, !open),
      ondblclick: () => this.send({ do: 'choose_on', layers: all }),
    }, `<i>${open ? '▾' : '▸'}</i><span>${esc(system)}</span>`);
    this.watch(name, all);
    const more = h('button', { class: 'ib more', title: `Name ${system}, take it apart or remove it`, 'aria-label': `More of ${system}`, 'aria-haspopup': 'dialog', onclick: () => this.settings.system(more, system) }, '···');
    el.prepend(name, ...(open ? [more] : []));
    return [el, ...(open ? layers.map((l) => {
      const row = this.layer(l, l === inHand);
      row.classList.add('inside');
      row.classList.toggle('fresh', this.fresh === system);
      return row;
    }) : [])];
  }

  layer(l, on) {
    const much = this.lies(l.id);
    const count = much.items + much.solids;
    const el = this.row(l.name, l.id === null ? { much: count || '–' } : { ids: [l.id], at: this.eye(l), alike: true, locked: l.locked, much: count || '–' });
    if (l.id !== null) el.dataset.layer = l.id;
    el.classList.toggle('on', on);
    const name = h('button', {
      class: 'name', 'aria-current': on ? 'true' : null,
      title: !on ? 'Draw on this layer, and lay what is selected on it' : l.id ? 'Drawing on it · press to rename' : 'Drawing on no layer',
      onclick: () => (!on ? this.send({ do: 'pick_layer', layer: l.id }) : l.id && ((this.naming = { layer: l.id }), this.fill(true))),
    }, `<span>${esc(l.name)}</span>${l.holds ? '<b class="holds" title="Something selected lies on it"></b>' : ''}`);
    if (l.id !== null) this.watch(name, [l.id]);
    const lines = l.name === GRID ? [h('button', { class: 'ib more', title: 'The grid: its lines, the floors and the look', 'aria-label': 'Set up the grid', onclick: this.grid }, icon('grid', 16))] : [];
    el.prepend(this.square(l), name, ...lines);
    return el;
  }

  /** While no grid is drawn, its row opens the window that makes one. */
  gridless() {
    const el = this.row(GRID, { much: '–' });
    el.classList.add('smart');
    el.prepend(h('span', { class: 'sort' }, icon('grid', 16)), h('button', { class: 'name', title: 'Draw a grid: its lines and the floors', onclick: this.grid }, `<span>${GRID}</span>`));
    return el;
  }

  square(l) {
    if (l.id === null) return h('span', { class: 'ink none' });
    const el = h('button', { class: 'ink', style: `--c:${l.colour ?? this.state.own}`, title: `${l.name}: colour, line, system`, 'aria-label': `Settings of ${l.name}`, 'aria-haspopup': 'dialog', onclick: () => this.settings.layer(el, l.id) });
    return el;
  }

  /** The end of a row: how much, the eye and the lock of the layers `ids`. */
  row(name, { ids, at = 0, alike, locked, much }) {
    const el = h('div', { class: `layer ${['', 'faded', 'hidden'][at]}`, role: 'group', 'aria-label': name });
    el.append(h('output', {}, String(much)));
    if (ids) el.append(...this.states(name, ids, at, alike, locked));
    return el;
  }

  states(name, ids, at, alike, locked) {
    const [sign, says, next] = EYES[at];
    const inView = this.all.view !== null;
    const press = inView
      ? () => this.send({ do: 'leave_out', layers: ids, out: alike && at === 0 })
      : () => this.send({ do: 'set_layer', layers: ids, ...STEPS[alike ? (at + 1) % 3 : 0] });
    const does = !alike ? 'show all' : inView ? (at ? 'show it in this view' : 'leave it out of this view') : next;
    const eye = `${name}: ${says}. Press to ${does}`;
    const lock = `${locked ? 'Unlock' : 'Lock'} ${name}`;
    return [
      h('button', { class: 'ib eye', title: eye, 'aria-label': eye, onclick: press }, icon(sign, 18)),
      h('button', { class: 'ib lock', title: lock, 'aria-label': lock, 'aria-pressed': String(locked), onclick: () => this.send({ do: 'set_layer', layers: ids, locked: !locked }) }, icon('lock', 14)),
    ];
  }

  /** The step a layer's eye is at: shown, faded or hidden; in a view, shown or left out. */
  eye(l) {
    if (this.all.view !== null) return l.out ? 2 : 0;
    return l.hidden ? 2 : l.faded ? 1 : 0;
  }

  open(system, on) {
    this.spread[on ? 'add' : 'delete'](system);
    this.fresh = on ? system : null;
    this.fill(true);
    this.fresh = null;
  }

  /** The line of the window: folded the layer in hand, open what is done with it. */
  foot(l) {
    const folded = h('div', { class: 'in-hand' });
    folded.append(l ? this.square(l) : h('span', { class: 'ink none' }), h('b', {}, esc(l?.name ?? 'No layer')));
    if (l) folded.append(...this.states(l.name, [l.id], this.eye(l), true, l.locked));
    const does = h('div', { class: 'does' });
    const run = (text, title, onclick, more) => h('button', { title, onclick, ...more }, text);
    const much = l && this.lies(l.id);
    const idle = !l || much.items + much.solids === 0 ? { disabled: '' } : {};
    does.append(
      run('Select', 'Choose all that lies on the dark layer', () => this.send({ do: 'choose_on', layers: [l.id] }), idle),
      run('Only this', 'Hide all other layers; once more brings them back as they were', () => this.send({ do: 'layer_alone', layer: l.id }), { 'aria-pressed': String(Boolean(this.all.alone)), ...(l && this.all.list.length > 1 ? {} : { disabled: '' }) }),
      run('Add', 'A new layer, in the system of the dark one', () => this.add(), { 'aria-label': 'Add layer' }),
      ...(this.all.list.some((x) => x.hidden || x.faded) && !this.all.alone ? [h('button', { class: 'ib', title: 'Show and unlock every layer', 'aria-label': 'Show all', onclick: () => this.send({ do: 'run', id: 'show_layers' }) }, icon('eye', 18))] : []),
    );
    return [folded, does];
  }

  add() {
    this.send({ do: 'new_layer', name: free('Layer', this.all.list.map((l) => l.name)) });
    // Its name is typed once it is listed.
    this.soon = () => {
      const made = this.all.list.find((l) => l.id === this.all.picked);
      if (made?.system) this.spread.add(made.system);
      this.naming = made ? { layer: made.id } : null;
    };
  }

  /** Puts a field where the name is that is to be typed. */
  name() {
    const { layer, system } = this.naming ?? {};
    if (!this.naming) return;
    const done = () => ((this.naming = null), this.fill(true));
    const find = (what, is) => [...this.frame.rows.children].find((r) => r.dataset[what] === is);
    if (layer !== undefined) {
      const l = this.all.list.find((x) => x.id === layer);
      const name = find('layer', layer)?.querySelector('.name');
      if (!name) return void (this.naming = null);
      return rename(name, l.name, 'Layer name', (to) => this.send({ do: 'set_layer', layer, name: to }), done);
    }
    const row = find('system', system);
    if (!row) return void (this.naming = null);
    const used = this.all.list.map((l) => l.system);
    const field = listed('System', { value: system, texts: SYSTEMS.filter((s) => !used.includes(s)) }, (to) => {
      this.call(system, to);
      done();
    });
    field.classList.add('naming');
    row.replaceWith(field);
    field.querySelector('input').select();
    field.querySelector('input').focus();
  }

  /** Gives a system another name: that of each of its layers. */
  call(system, name) {
    if (name === system) return;
    if (this.spread.delete(system)) this.spread.add(name);
    this.send({ do: 'set_layer', layers: this.all.list.filter((l) => l.system === system).map((l) => l.id), system: name });
  }

  /** What lies there lights up on the drawing, for the pointer or the focus on its name. */
  watch(el, layers) {
    const light = (on) => this.send(on ? { do: 'light_on', layers } : { do: 'light_on' });
    el.addEventListener('pointerenter', (e) => e.pointerType !== 'touch' && !e.buttons && light(true));
    el.addEventListener('pointerleave', (e) => e.pointerType !== 'touch' && light(false));
  }

  pressed(e) {
    e.stopPropagation(); // a key typed here is not a tool's
    const system = e.target.closest('.system')?.dataset.system;
    if (e.key === 'Escape' && this.drag) {
      e.preventDefault();
      this.drop(false);
    } else if (system && e.target.matches('.name') && (e.key === 'ArrowRight' || e.key === 'ArrowLeft')) {
      e.preventDefault();
      this.open(system, e.key === 'ArrowRight');
      [...this.frame.rows.children].find((r) => r.dataset.system === system)?.querySelector('.name').focus();
    }
  }

  /** A layer is dragged by its name: a mouse or a pen at once, a finger after it has held still. */
  dragged() {
    const { rows } = this.frame;
    rows.addEventListener('pointerdown', (e) => {
      const row = e.target.closest('.name')?.closest('[data-layer]');
      if (!row || e.button) return;
      const touch = e.pointerType === 'touch';
      this.drag = { row, id: row.dataset.layer, x: e.clientX, y: e.clientY, moves: false, ready: !touch, onto: undefined };
      if (touch) this.drag.due = setTimeout(() => this.drag && Object.assign(this.drag, { ready: true }) && row.classList.add('held'), HOLD);
    });
    addEventListener('pointermove', (e) => {
      const { drag } = this;
      if (!drag) return;
      if (!drag.moves && Math.hypot(e.clientX - drag.x, e.clientY - drag.y) < DRAGS) return;
      if (!drag.ready) return this.drop(false); // the finger scrolls
      drag.moves = true;
      drag.row.classList.add('held');
      this.over(document.elementFromPoint(e.clientX, e.clientY));
    });
    // A finger that holds a row does not scroll the others.
    rows.addEventListener('touchmove', (e) => this.drag?.ready && e.preventDefault(), { passive: false });
    addEventListener('pointerup', () => this.drag && this.drop(this.drag.moves));
    addEventListener('pointercancel', () => this.drag && this.drop(false));
    // The press that ends a drag is none on the name under it; the next one is a press of its own, however soon it comes.
    addEventListener('pointerdown', () => (this.landed = false), true);
    addEventListener('click', (e) => this.landed && ((this.landed = false), e.stopPropagation(), e.preventDefault()), true);
    addEventListener('keydown', (e) => e.key === 'Escape' && this.drag?.moves && (e.stopPropagation(), this.drop(false)), true);
  }

  /** Where it would land: a system, another layer to make one with, or null for none. */
  over(el) {
    const { drag } = this;
    const row = el?.closest?.('#layers .f-rows > .layer') ?? null;
    const list = this.all.list;
    const to = row?.dataset.system ?? list.find((l) => l.id === row?.dataset.layer)?.system ?? null;
    const own = list.find((l) => l.id === drag.id).system ?? null;
    const other = row?.dataset.layer !== drag.id && !to ? row?.dataset.layer : undefined;
    drag.onto = other !== undefined ? { layer: other } : to !== own ? { system: to } : undefined;
    for (const r of this.frame.rows.children) r.classList.toggle('lands', Boolean(drag.onto) && r === (row ?? this.frame.rows.lastElementChild));
  }

  drop(lands) {
    const { drag } = this;
    clearTimeout(drag.due);
    this.drag = null;
    for (const r of this.frame.rows.children) r.classList.remove('lands', 'held');
    if (!drag.moves) return;
    this.landed = true;
    setTimeout(() => (this.landed = false));
    if (!lands || !drag.onto) return this.fill(true);
    const { layer, system } = drag.onto;
    if (layer === undefined) {
      if (system) this.spread.add(system);
      this.send({ do: 'set_layer', layer: drag.id, system: system ?? '' });
    } else {
      const name = free('System', this.all.list.map((l) => l.system ?? ''));
      this.spread.add(name);
      this.soon = () => (this.naming = { system: name });
      this.send({ do: 'set_layer', layers: [layer, drag.id], system: name });
    }
    this.fill(true);
  }

  close() {
    return this.settings.close();
  }
}
