// The project's layers in Ludwig's list (R2b), in the order they were made. A tap on a row draws on that layer and lays
// what is selected on it; a tap on the picked one renames it. The row shows a line in the layer's look, shows or hides
// it and locks it; while one placed view is selected, the eyes show and hide the layers in that view alone. EDIT opens its kind, weight, line and colour. Every change is a pad command, undone like a stroke.

import { h, esc, rename } from './dom.js';
import { icon, keyIcon } from './icons.js';
import { hundredths, listed, thickness } from './listed.js';
import { Popup, keys, choose, actions, note } from './popup.js';
import { CHOICES } from './values.js';

/** A line of the layer's weight on screen, CSS px, thick enough to see and to tell apart. */
const px = (weight) => Math.max(1, (weight / 100) * 5);
/** What a dash is called, without lengths of its own. */
const dashOf = (dash) => dash.split(' ')[0];
const DASH = { solid: '', dashed: '7 4', dotted: '1.5 3.5', dash_dot: '8 3 1.5 3' };
const word = (kind) => kind.charAt(0).toUpperCase() + kind.slice(1);

export class Strata {
  /** `send(cmd)` runs a pad command; `panel` is the window the rows are in. */
  constructor(send, panel) {
    this.send = send;
    this.panel = panel;
    this.state = null;
    this.list = h('div', { class: 'list strata', role: 'list', 'aria-label': 'Layers' });
    this.popup = new Popup('layer-settings', 'Layer settings');
    this.head = h('div', { class: 'section', role: 'status' }, 'Layers');
    this.key = h('button', { onclick: () => this.add() }, `${icon('layers', 18)}New layer`);
    this.all = h('button', { onclick: () => this.send({ do: 'run', id: 'show_layers' }), title: 'Shows and unlocks every layer' }, 'Show all');
    this.id = null;
  }

  render(s) {
    this.state = s;
    this.popup.fill();
  }

  fill() {
    const all = this.state?.layers;
    if (!all) return this.list.replaceChildren();
    const head = all.view === null ? 'Layers' : `Layers in the view of ${all.view}`;
    if (this.head.textContent !== head) this.head.textContent = head;
    const none = { id: null, name: 'No layer', holds: false };
    const rows = [none, ...all.list].map((l) => this.row(l, l.id === (all.picked ?? null)));
    this.list.replaceChildren(...(all.titled === undefined ? [] : [this.title(all)]), ...rows);
  }

  /** Of the selected view: whether its name and scale are written under it. */
  title({ titled, placed }) {
    const run = () => this.send({ do: 'row', id: 'place_view', sheet: this.state.sheet, args: { view: placed, titled: !titled } });
    return keys('', [{ text: 'Title', title: 'Its name and scale, written under the view', pressed: titled }], run);
  }

  row(l, on) {
    const inView = this.state.layers.view !== null;
    const hidden = inView ? l.out : l.hidden;
    const row = h('div', { class: `sheet layer${on ? ' on' : ''}${hidden ? ' hidden' : ''}${l.faint ? ' faint' : ''}`, role: 'listitem' });
    const name = h(
      'button',
      {
        class: 'name',
        title: !on ? 'Draw on this layer, and lay what is selected on it' : l.id ? 'Drawing on it · tap to rename' : 'Drawing on no layer',
        'aria-current': on ? 'true' : null,
        onclick: () => (!on ? this.send({ do: 'pick_layer', layer: l.id }) : l.id && this.rename(l, name)),
      },
      `<span>${esc(l.name)}</span>${l.holds ? '<i class="holds" title="Something selected lies on it"></i>' : ''}`,
    );
    row.append(name);
    if (!l.id) return row;
    const own = Object.keys(on ? this.state.layers.own : {});
    const look = h('span', { class: 'look', title: own.length ? `The pen has its own ${own.join(' and ')}` : null });
    look.innerHTML = line(l, this.state) + (own.length ? '<b>*</b>' : '');
    const ib = (id, title, attrs, cmd) => {
      const run = () => this.send({ layer: l.id, ...cmd });
      return h('button', { class: 'ib', title, 'aria-label': `${title} ${l.name}`, onclick: run, ...attrs }, icon(id, 18));
    };
    const see = inView ? { do: 'leave_out', out: !l.out } : { do: 'set_layer', hidden: !l.hidden };
    const edit = h('button', { class: 'edit', title: 'Kind and look', 'aria-haspopup': 'dialog' }, 'Edit');
    edit.addEventListener('click', () => this.open(edit, l.id));
    row.append(
      look,
      ib('eye', (hidden ? 'Show' : 'Hide') + (inView ? ' in this view' : ''), { class: hidden ? 'ib off' : 'ib' }, see),
      ib('lock', l.locked ? 'Unlock' : 'Lock', { 'aria-pressed': String(l.locked) }, { do: 'set_layer', locked: !l.locked }),
      edit,
    );
    return row;
  }

  rename(l, button) {
    rename(button, l.name, 'Layer name', (name) => this.send({ do: 'set_layer', layer: l.id, name }), () => this.fill());
  }

  /** A new layer under the first free number. */
  add() {
    const names = this.state.layers.list.map((l) => l.name.toLowerCase());
    let n = 1;
    while (names.includes(`layer ${n}`)) n++;
    this.send({ do: 'new_layer', name: `Layer ${n}` });
  }

  open(anchor, id) {
    this.id = id;
    const layer = () => this.state.layers?.list.find((l) => l.id === this.id);
    this.popup.show(anchor, () => layer()?.name ?? '', () => layer() && this.rows(layer()), [this.panel]);
  }

  rows(l) {
    const { kinds, weights } = this.state.layers;
    const set = (change) => this.send({ do: 'set_layer', layer: l.id, ...change });
    const kind = keys('Kind', [], () => {});
    kind.append(choose('Kind', [['none', 'None'], ...kinds.map((k) => [k, word(k)])], l.kind ?? 'none', (k) => set({ kind: k })));
    const weight = listed('Weight', { value: thickness(l.weight), unit: 'mm', texts: weights.map(thickness) }, (w) => hundredths(w) !== l.weight && set({ weight: hundredths(w) }));
    const dash = keys('Line', CHOICES.dash.map(([value, title]) => ({ value, title, pressed: dashOf(l.dash) === value, cls: 'line' })), (d) => set({ dash: d }));
    dash.querySelectorAll('button').forEach((b, i) => (b.innerHTML = keyIcon(CHOICES.dash[i][0])));
    const swatch = (value, title, tone, cls = '') => ({ value, title, pressed: (l.colour ?? 'medium') === value, cls: `stock ${cls}`, style: `--c:${tone}` });
    const colours = [swatch('medium', 'The instrument’s own colour', this.state.own, 'own'), ...this.state.palette.map((p) => swatch(p.colour, p.name, p.colour))];
    if (l.colour && !this.state.palette.some((p) => p.colour === l.colour)) colours.push(swatch(l.colour, l.colour, l.colour));
    const colour = keys('Colour', colours, (c) => set({ colour: c }));
    colour.classList.add('wrap');
    return [
      kind,
      KEPT[l.kind] ? note(`New ${KEPT[l.kind]} goes here by itself.`) : null,
      weight,
      dash,
      colour,
      actions([
        { text: 'Alone', title: 'Hides every other layer; once more brings them back as they were', run: () => this.send({ do: 'layer_alone', layer: l.id }) },
        { text: 'Remove', icon: 'remove', danger: true, title: 'What lies on it stays as it looks', run: () => this.send({ do: 'delete_layer', layer: l.id }) },
      ]),
    ];
  }
}

/** What finds its layer by itself, by the layer's kind. */
const KEPT = { dimension: 'dimensioning', text: 'text', hatch: 'hatching' };

/** A sample of the layer's line. */
function line(l, s) {
  const tone = l.colour ?? s.own;
  const w = px(l.weight);
  const dash = DASH[dashOf(l.dash)] ? ` stroke-dasharray="${DASH[dashOf(l.dash)]}"` : '';
  return `<svg width="44" height="10" aria-hidden="true"><path d="M2 5h40" stroke="${esc(tone)}" stroke-width="${w}"${dash}/></svg>`;
}
