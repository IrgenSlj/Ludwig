// The project's layers, one of the lists of the window (lists.js; design system, `Layers`; R2b, V237): each in the system it is listed
// under, with its colour, how much lies on it, an eye of three steps and a lock. The one in hand is dark: what is drawn goes
// there. Over them a tab for each system (2.10): it lists the layers of that one alone, and all of them are faded, hidden, locked or
// chosen with its row. A layer that is dragged onto another makes a system of both, and on a tab it goes in that one. Every change is a pad command, undone like a stroke.
// An eye hides where one works, and the title says where (V555): in the model, which is 3D and all its views, or there alone: a drawing of
// one's own, a scene, a placed view that is selected. There, with Shift, it hides in the model.
// While a sketch is in hand they are the layers of its own (2.7): in no system, without a colour or a line, for each mark has its own.

import { h, esc, rename, word } from './dom.js';
import { Drag } from './drag.js';
import { icon } from './icons.js';
import { LayerSettings } from './layersettings.js';
import { listed } from './listed.js';
import { keys, note } from './popup.js';

/** The layer the lines of a grid lie on: its name opens the window of the grid. */
const GRID = 'Grid';
/** The system of the layer that holds the picture kept behind a sketch; it is called as its sketch, and listed as what it is. */
const BEHIND = 'Behind';
/** The sign of each step of the eye. */
const EYES = ['eye', 'eye_faded', 'eye_shut'];
const STEPS = [{ hidden: false, faded: false }, { hidden: false, faded: true }, { hidden: true, faded: false }];
/** On offer as the name of a system, beside those that are there (V256): a person takes one, or types another. */
const SYSTEMS = ['Circulation', 'Electrical', 'Mechanical', 'Landscape'];

/** The first of `Layer 1`, `Layer 2` that is not in use. */
const free = (word, used) => {
  let n = 1;
  while (used.some((name) => name.toLowerCase() === `${word} ${n}`.toLowerCase())) n++;
  return `${word} ${n}`;
};

export class LayerList {
  /** `lists` is the window; `send(cmd)` runs a pad command; `held()` tells how much lies on each layer; `grid()` opens the grid's window;
   * `space(change)` is the view of 3D last touched, if it was touched after the drawings: its `name`, whether it is of a `scene`, and the layers it is `without`, which a change sets. */
  constructor(lists, send, held, grid, space) {
    Object.assign(this, { lists, frame: lists.frame, el: lists.el, send, held, grid, space, state: null, spread: new Set(), tab: null, naming: null, soon: null, shown: '' });
    this.settings = new LayerSettings(send, this, () => this.offered());
    this.el.addEventListener('keydown', (e) => this.pressed(e));
    // A layer is dragged by its name.
    this.drag = new Drag(this.frame.rows, {
      take: (el) => (this.all.sketch ? null : el.closest('.name')?.closest('[data-layer]')), over: (...at) => this.over(...at), drop: (now) => this.drop(now), off: () => this.fill(true),
    });
  }

  /** Whether it is the list that shows. */
  get on() {
    return this.lists.on && this.lists.now === 'layers';
  }

  /** The layers it lists: the project's, or in Sketch those of the sketch in hand. Those a view of 3D is without are out while it was
   * touched last. */
  listing({ layers, in_sketch }) {
    const all = in_sketch ?? layers;
    if (!all?.sketch) {
      const space = all && this.on ? this.space() : null;
      if (!space) return all;
      if (!space.scene) return { ...all, list: all.list.map((l) => ({ ...l, out: false })), view: null, titled: undefined, here: '3D', apart: false, model: true };
      const list = all.list.map((l) => ({ ...l, out: space.without.includes(l.id) }));
      return { ...all, list, view: null, titled: undefined, here: `3D: ${space.name}`, space: true };
    }
    return { ...all, list: all.list.map((l) => (l.system === BEHIND ? { ...l, name: 'Background', system: undefined, behind: true } : l)) };
  }

  /** How much lies on a layer; `null` is what lies on none. */
  lies(id) {
    return this.much.find((m) => m.id === id) ?? { items: 0, sheets: 0, solids: 0 };
  }

  render(s) {
    this.state = s;
    this.all = this.listing(s);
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
    if (!this.on || this.drag.moves) return;
    this.much = this.held();
    const { all } = this;
    const now = JSON.stringify([all, this.much, this.naming, all.sketch && this.state.sheets]);
    if (now === this.shown && !anew) return;
    // What is typed is not taken away under the person's hand.
    if (!anew && this.el.contains(document.activeElement) && document.activeElement.matches('input')) return;
    this.shown = now;
    if (!all.systems?.includes(this.tab)) this.tab = null;
    const { tab } = this;
    const rows = this.rowsOf(tab === null ? all.list : all.list.filter((l) => l.system === tab));
    const inHand = all.list.find((l) => l.id === (all.picked ?? null)) ?? null;
    const sketch = all.sketch ? this.state.sheets.find((sh) => sh.id === this.state.sheet) : null;
    this.frame.sub.textContent = sketch ? `of ${sketch.name}` : all.view !== null ? `in the view of ${all.view}` : all.here ? `in ${all.here}` : '';
    const box = this.frame.rows;
    const { scrollTop } = box;
    const stops = [...this.el.querySelectorAll('button')];
    const at = stops.indexOf(document.activeElement);
    const none = this.much.every((m) => m.items + m.solids === 0);
    box.replaceChildren(...[
      all.titled === undefined ? null : this.title(all),
      all.systems ? this.tabs(all.systems) : null,
      sketch || tab !== null || all.list.some((l) => l.name === GRID) ? null : this.gridless(),
      tab === null ? this.layer({ id: null, name: 'No layer' }, !inHand) : null,
      ...rows.flatMap((r) => (r.system ? this.system(r, inHand) : [this.layer(r.layers[0], r.layers[0] === inHand)])),
      ...(tab !== null && !rows.length ? [note(`No layer is in ${esc(tab)} yet.`), note('Add makes one, or drag one onto the tab.')] : []),
      ...(none && tab === null ? [note('Nothing is drawn yet.'), note('What you draw goes on the dark layer.')] : []),
    ].filter(Boolean));
    box.scrollTop = scrollTop;
    this.frame.last.replaceChildren(...this.foot(inHand));
    if (at >= 0) this.el.querySelectorAll('button')[at]?.focus({ preventScroll: true });
    this.name();
  }

  /** Of the selected view: whether its name and scale are written under it. */
  title({ titled, placed }) {
    const run = () => this.send({ do: 'row', id: 'place_view', sheet: this.state.sheet, args: { view: placed, titled: !titled } });
    return keys('', [{ text: 'Title', title: 'Its name and scale, written under the view', pressed: titled }], run);
  }

  /** The names of systems to choose from. */
  offered() {
    return [...new Set([...(this.all.systems ?? []), ...SYSTEMS])];
  }

  /** A tab for each system, and one for all of it. */
  tabs(systems) {
    const tab = (name, text) => h('button', { class: 'tab', role: 'tab', 'data-tab': name, 'aria-selected': String(this.tab === name), title: name === null ? 'Every layer' : `The layers of ${name}`, onclick: () => ((this.tab = name), this.fill(true)) }, word(text));
    const el = h('div', { class: 'tabs', role: 'tablist', 'aria-label': 'Systems' });
    el.append(tab(null, 'All'), ...systems.map((name) => tab(name, name)));
    return el;
  }

  /** The row of a system, and under it those of its layers where it is spread; on its tab it always is, and a press chooses all of it. */
  system({ system, layers }, inHand) {
    const tabbed = this.tab === system;
    const open = tabbed || this.spread.has(system);
    const all = layers.map((l) => l.id);
    const eyes = layers.map((l) => this.eye(l));
    const alike = eyes.every((e) => e === eyes[0]);
    const seen = eyes.filter((e) => e === 0).length;
    const el = this.row(system, { ids: all, at: alike ? eyes[0] : 0, alike, locked: layers.every((l) => l.locked), much: alike ? layers.length : `${seen} of ${layers.length}` });
    el.classList.add('system');
    el.dataset.system = system;
    const name = h('button', {
      class: 'name', 'aria-expanded': tabbed ? null : String(open), title: tabbed ? 'Choose all of it' : 'Press to unfold, twice to choose all of it',
      onclick: () => (tabbed ? this.send({ do: 'choose_on', layers: all }) : this.open(system, !open)),
      ondblclick: tabbed ? null : () => this.send({ do: 'choose_on', layers: all }),
    }, `${tabbed ? '' : `<i>${open ? '▾' : '▸'}</i>`}<span>${tabbed ? 'All of ' : ''}${esc(system)}</span>`);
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
      title: !on ? 'Draw on this layer, and lay what is selected on it' : l.id && !l.behind ? 'Drawing on it · press to rename' : l.id ? 'In hand' : 'Drawing on no layer',
      onclick: () => (!on ? this.pick(l) : l.id && !l.behind && ((this.naming = { layer: l.id }), this.fill(true))),
    }, `<span>${esc(l.name)}</span>${l.holds ? '<b class="holds" title="Something selected lies on it"></b>' : ''}`);
    if (l.id !== null) this.watch(name, [l.id]);
    const lines = this.all.sketch ? (l.id === null ? [] : [this.more(l)]) : l.name === GRID ? [h('button', { class: 'ib more', title: 'The grid: its lines, the floors and the look', 'aria-label': 'Set up the grid', onclick: this.grid }, icon('grid', 16))] : [];
    el.prepend(this.square(l), name, ...lines);
    return el;
  }

  /** Takes a layer in hand: what is drawn on is seen, in 3D too. */
  pick(l) {
    this.send({ do: 'pick_layer', layer: l.id });
    if (this.all.space && l.out) this.step([l.id], 2);
  }

  /** While no grid is drawn, its row opens the window that makes one. */
  gridless() {
    const el = this.row(GRID, { much: '–' });
    el.classList.add('smart');
    el.prepend(h('span', { class: 'sort' }, icon('grid', 16)), h('button', { class: 'name', title: 'Draw a grid: its lines and the floors', onclick: this.grid }, `<span>${GRID}</span>`));
    return el;
  }

  /** What more there is to do with a layer of a sketch. */
  more(l) {
    const el = h('button', { class: 'ib more', title: `Remove ${l.name}`, 'aria-label': `More of ${l.name}`, 'aria-haspopup': 'dialog', onclick: () => this.settings.layer(el, l.id) }, '···');
    return el;
  }

  square(l) {
    if (this.all.sketch && l.id !== null) return h('span', { class: 'sort' }, icon(l.behind ? 'figure' : 'trace', 16));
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
    const { view, here, space } = this.all;
    const own = view !== null ? 'in this view' : space ? 'in this scene' : this.all.apart ? `in ${here}` : '';
    const model = own || here ? 'in the model and its views' : '';
    const where = own || model;
    const these = this.all.list.filter((l) => ids.includes(l.id));
    // A view of the model in an older file may have a list of its own.
    const hid = !this.all.apart && these.some((l) => l.hidden) ? model : own || !these.some((l) => l.out) ? where : `in ${here}`;
    const says = ['Shown', where ? 'Faded in every drawing' : 'Faded', `Hidden ${hid}`][at].trim();
    const next = !alike ? 'show all' : at === 2 ? 'show' : view === null && at === 0 ? 'fade' : `hide ${where}`.trim();
    const shift = own && !(alike && at === 2);
    const eye = `${name}: ${says}. Press to ${next}${shift ? `, with Shift to hide ${model}` : ''}`;
    const press = (e) => (shift && e.shiftKey ? this.send({ do: 'set_layer', layers: ids, ...STEPS[2] }) : this.step(ids, alike ? at : 2));
    const lock = `${locked ? 'Unlock' : 'Lock'} ${name}`;
    return [
      h('button', { class: 'ib eye', title: eye, 'aria-label': eye, onclick: press }, icon(EYES[at], 18)),
      h('button', { class: 'ib lock', title: lock, 'aria-label': lock, 'aria-pressed': String(locked), onclick: () => this.send({ do: 'set_layer', layers: ids, locked: !locked }) }, icon('lock', 14)),
    ];
  }

  /** Takes the eye of these layers from the step it is `at` to the next: shown, faded in every drawing, hidden where one works. */
  step(ids, at) {
    const { all } = this;
    if (at === 0 && all.view === null) return this.send({ do: 'set_layer', layers: ids, ...STEPS[1] });
    const out = at < 2;
    if (all.model || (all.view === null && !all.here)) return this.send({ do: 'set_layer', layers: ids, ...STEPS[out ? 2 : 0] });
    if (!all.space) return this.send({ do: 'leave_out', layers: ids, out });
    const was = all.list.filter((l) => l.out).map((l) => l.id);
    this.without(out ? [...new Set([...was, ...ids])] : was.filter((id) => !ids.includes(id)), ids);
  }

  /** Has the view of 3D leave out just these; `seen` are hidden and faded nowhere else then, as the session does it for a drawing. */
  without(out, seen) {
    this.space({ without: out });
    const shut = this.all.list.filter((l) => seen.includes(l.id) && (l.hidden || l.faded)).map((l) => l.id);
    if (shut.length) this.send({ do: 'set_layer', layers: shut, ...STEPS[0] });
  }

  /** Shows one layer alone, in the model or in the drawing of one's own that is in hand, or all as they were before. */
  alone(l) {
    const shut = this.all.space && l.out && !this.all.alone;
    this.send({ do: 'layer_alone', layer: l.id });
    if (shut) this.step([l.id], 2);
  }

  /** Shows and unlocks every layer. */
  showAll() {
    const { all } = this;
    if (!all.space) return this.send({ do: 'run', id: 'show_layers' });
    this.space({ without: [] });
    const shut = all.list.filter((l) => l.hidden || l.faded || l.locked).map((l) => l.id);
    if (shut.length) this.send({ do: 'set_layer', layers: shut, ...STEPS[0], locked: false });
  }

  /** The step a layer's eye is at: shown, faded or hidden; in a placed view, shown or left out. */
  eye(l) {
    if (this.all.view !== null) return l.out ? 2 : 0;
    return (l.hidden && !this.all.apart) || l.out ? 2 : l.faded ? 1 : 0;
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
      run('Only this', `Hide all other layers ${this.all.apart ? `in ${this.all.here}` : 'in the model and its views'}; once more brings them back as they were`, () => this.alone(l), { 'aria-pressed': String(Boolean(this.all.alone)), ...(l && this.all.list.length > 1 ? {} : { disabled: '' }) }),
      run('Add', this.all.sketch ? 'A new layer of this sketch' : this.tab !== null ? `A new layer in ${this.tab}` : 'A new layer, in the system of the dark one', () => this.add(), { 'aria-label': 'Add layer' }),
      ...(this.all.list.some((x) => this.eye(x) || x.hidden || x.faded) && !this.all.alone ? [h('button', { class: 'ib', title: 'Show and unlock every layer', 'aria-label': 'Show all', onclick: () => this.showAll() }, icon('eye', 18))] : []),
    );
    return [folded, does];
  }

  add() {
    this.send({ do: 'new_layer', name: free('Layer', this.all.list.map((l) => l.name)), system: this.tab ?? undefined });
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
    const field = listed('System', { value: system, texts: this.offered().filter((s) => !used.includes(s)) }, (to) => {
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
    if (this.tab === system) this.tab = name;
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
    if (e.key === 'Escape' && this.drag.now) {
      e.preventDefault();
      this.drag.end(false);
    } else if (system && e.target.matches('.name') && (e.key === 'ArrowRight' || e.key === 'ArrowLeft')) {
      e.preventDefault();
      this.open(system, e.key === 'ArrowRight');
      [...this.frame.rows.children].find((r) => r.dataset.system === system)?.querySelector('.name').focus();
    }
  }

  /** Where the layer `now` that is dragged would land: a system, another layer to make one with, or null for none. */
  over(now, el) {
    const { drag } = this;
    const { layer: id } = now.row.dataset;
    const row = el?.closest?.('#layers .f-rows > .layer') ?? null;
    const list = this.all.list;
    const tab = el?.closest?.('#layers [data-tab]');
    if (tab) {
      now.onto = tab.dataset.tab === list.find((l) => l.id === id).system ? undefined : { system: tab.dataset.tab };
      return drag.lands(tab);
    }
    const to = row?.dataset.system ?? list.find((l) => l.id === row?.dataset.layer)?.system ?? null;
    const own = list.find((l) => l.id === id).system ?? null;
    const other = row?.dataset.layer !== id && !to ? row?.dataset.layer : undefined;
    now.onto = other !== undefined ? { layer: other } : to !== own ? { system: to } : undefined;
    drag.lands(row ?? this.frame.rows.lastElementChild);
  }

  drop({ row, onto: { layer, system } }) {
    const { layer: id } = row.dataset;
    if (layer === undefined) {
      if (system) this.spread.add(system);
      this.send({ do: 'set_layer', layer: id, system: system ?? '' });
    } else {
      const name = free('System', this.all.list.map((l) => l.system ?? ''));
      this.spread.add(name);
      this.soon = () => (this.naming = { system: name });
      this.send({ do: 'set_layer', layers: [layer, id], system: name });
    }
    this.fill(true);
  }

  close() {
    return this.settings.close();
  }
}
