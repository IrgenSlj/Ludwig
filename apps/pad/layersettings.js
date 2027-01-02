// What is set of a layer or of a system, beside the window that lists them (layerlist.js): a layer's kind, line, colour and
// system, a system's name; and how they go. What lies on a layer goes with it, after a yes to what would be lost (V255).

import { h, esc } from './dom.js';
import { keyIcon } from './icons.js';
import { hundredths, listed, thickness } from './listed.js';
import { called, face, isMade, lineType, made } from './linetype.js';
import { Popup, actions, choose, keys, note } from './popup.js';
import { CHOICES } from './values.js';

const word = (kind) => kind.charAt(0).toUpperCase() + kind.slice(1);
/** What finds its layer by itself, by the layer's kind. */
const KEPT = { dimension: 'dimensioning', text: 'text', hatch: 'hatching' };
/** What a layer says that is in no system. */
const NONE = 'None';
const count = (n, one) => `${n} ${one}${n === 1 ? '' : 's'}`;

export class LayerSettings {
  /** `of` is the window that opened it; `systems` are names on offer. */
  constructor(send, of, systems) {
    Object.assign(this, { send, of, systems, asks: false });
    this.popup = new Popup('layer-settings', 'Layer settings');
    this.popup.el.addEventListener('keydown', (e) => e.stopPropagation());
    this.popup.closed = () => of.frame.hold(false);
  }

  get list() {
    return this.of.all?.list ?? [];
  }

  close() {
    return this.popup.close();
  }

  layer(anchor, id) {
    const l = () => this.list.find((x) => x.id === id);
    this.show(anchor, () => l()?.name ?? '', () => l() && (this.asks ? this.lost([l()], l().name) : this.look(l())));
  }

  system(anchor, name) {
    let now = name;
    const held = () => this.list.filter((l) => l.system === now);
    this.show(anchor, () => now, () => {
      const layers = held();
      if (!layers.length) return null;
      if (this.asks) return this.lost(layers, now);
      const used = this.list.map((l) => l.system);
      return [
        listed('Name', { value: now, texts: this.systems.filter((s) => !used.includes(s)) }, (to) => {
          const was = now;
          now = to;
          this.of.call(was, to);
        }),
        actions([
          { text: 'Take apart', title: 'Its layers stay, each on its own', run: () => this.send({ do: 'set_layer', layers: layers.map((l) => l.id), system: '' }) },
          this.remove(layers, 'The system and its layers: asks first'),
        ]),
      ];
    });
  }

  show(anchor, title, rows) {
    this.asks = false;
    this.of.frame.hold(true);
    this.popup.show(anchor, title, rows, [this.of.el]);
  }

  look(l) {
    const layers = this.of.all;
    // One of a sketch has no look: each mark on it has the pen it was drawn with.
    if (layers.sketch) return [note('What lies on it keeps its own colour and line.'), actions([this.remove([l], 'The layer and what lies on it: asks first')])];
    const { palette, own } = this.of.state;
    const set = (change) => this.send({ do: 'set_layer', layer: l.id, ...change });
    const kind = keys('Kind', [], () => {});
    kind.append(choose('Kind', [['none', 'None'], ...layers.kinds.map((k) => [k, word(k)])], l.kind ?? 'none', (k) => set({ kind: k })));
    const weight = listed('Weight', { value: thickness(l.weight), unit: 'mm', texts: layers.weights.map(thickness) }, (w) => hundredths(w) !== l.weight && set({ weight: hundredths(w) }));
    const now = called(l.dash, this.of.state.line_types);
    const types = [...CHOICES.dash, ...made(this.of.state.line_types, now)];
    const dash = keys('Line', types.map(([value, title]) => ({ value, title, pressed: now === value, cls: 'line' })), (d) => set({ dash: d }));
    dash.querySelectorAll('button').forEach((b, i) => (b.innerHTML = isMade(types[i][0]) ? face(types[i][0]) : keyIcon(types[i][0])));
    const says = 'Make a line type';
    dash.append(h('button', { class: 'line', title: says, 'aria-label': says, onclick: (e) => lineType().open(e.currentTarget, l.dash, this.of, (d) => set({ dash: d })) }, '+'));
    const swatch = (value, title, tone, cls = '') => ({ value, title, pressed: (l.colour ?? 'medium') === value, cls: `stock ${cls}`, style: `--c:${tone}` });
    const colours = [swatch('medium', 'The instrument’s own colour', own, 'own'), ...palette.map((p) => swatch(p.colour, p.name, p.colour))];
    if (l.colour && !palette.some((p) => p.colour === l.colour)) colours.push(swatch(l.colour, l.colour, l.colour));
    const colour = keys('Colour', colours, (c) => set({ colour: c }));
    colour.classList.add('wrap');
    const held = new Set([NONE, ...this.list.map((x) => x.system).filter(Boolean), ...this.systems]);
    const system = listed('System', { value: l.system ?? NONE, texts: [...held] }, (to) => to !== (l.system ?? NONE) && set({ system: to === NONE ? '' : to }));
    const hide = { text: 'Hide everywhere', title: 'Hidden in every drawing and in 3D; the eye hides it in one', pressed: l.hidden, run: () => set({ hidden: !l.hidden }) };
    return [kind, KEPT[l.kind] ? note(`New ${KEPT[l.kind]} goes here by itself.`) : null, weight, dash, colour, system, actions([hide, this.remove([l], 'The layer and what lies on it: asks first')])];
  }

  remove(layers, title) {
    const { items, solids } = this.much(layers);
    const run = () => (items + solids ? ((this.asks = true), this.popup.fill()) : this.go(layers));
    return { text: 'Remove', icon: 'remove', danger: true, title, run };
  }

  much(layers) {
    const all = this.of.held().filter((m) => layers.some((l) => l.id === m.id));
    const sum = (of) => all.reduce((n, m) => n + m[of], 0);
    return { items: sum('items'), solids: sum('solids'), sheets: Math.max(0, ...all.map((m) => m.sheets)) };
  }

  go(layers) {
    this.close();
    this.send({ do: 'delete_layer', layers: layers.map((l) => l.id) });
  }

  /** What goes with them, and a yes. */
  lost(layers, name) {
    const { items, solids, sheets } = this.much(layers);
    const what = [items && `${count(items, 'thing')}${sheets > 1 ? ` on ${sheets} drawings` : ''}`, solids && count(solids, 'solid')].filter(Boolean).join(' and ');
    const with_ = layers.length > 1 ? ` and its ${layers.length} layers` : '';
    return [
      h('p', { class: 'note', role: 'alert' }, esc(`Remove ${name}${with_}? What lies there goes too: ${what}. Undo brings all of it back.`)),
      actions([
        { text: 'Keep it', run: () => ((this.asks = false), this.popup.fill()) },
        { text: 'Yes, remove', cls: 'yes', run: () => this.go(layers) },
      ]),
    ];
  }
}
