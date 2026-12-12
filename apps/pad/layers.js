// The layers: the book's sheets of paper and trace, top of the stack first. A row picks the sheet to draw on (tap
// the active one to rename it), shows or hides it, locks it, moves it up or down the stack and removes it; a trace
// sheet also has its veil. The active sheet shows its paper: the stock, the size and how it lies, the edge and, on
// a page, the scale. Every change is a pad command, undone like a stroke, and a new sheet is cut like the last.

import { h, esc } from './dom.js';
import { icon } from './icons.js';
import { Panel } from './panel.js';

const EDGES = [
  ['cut', 'Cut'],
  ['torn', 'Torn'],
  ['taped', 'Taped'],
];

export class Layers extends Panel {
  /** `send(cmd)` runs a pad command and says whether the pad took it. */
  constructor(panel, send) {
    super(panel);
    this.send = send;
    this.state = null;
    this.list = h('div', { class: 'list', role: 'list' });
    const add = (kind, label) =>
      h('button', { onclick: () => this.add(kind) }, `${icon(kind === 'trace' ? 'trace' : 'paper', 18)}${label}`);
    const foot = h('div', { class: 'row' });
    foot.append(add('paper', 'New paper'), add('trace', 'New trace'));
    panel.append(this.list, foot);
  }

  render(s) {
    this.state = s;
    // A name being typed keeps the rows as they are until it is done.
    if (this.open && !this.panel.querySelector('input[type=text]')) this.fill();
  }

  fill() {
    const s = this.state;
    if (!s) return;
    const top = s.sheets.length - 1;
    this.list.replaceChildren(...s.sheets.map((sh, i) => this.row(sh, i, top)).reverse());
    this.place();
  }

  row(sh, i, top) {
    const s = this.state;
    const on = sh.id === s.sheet;
    const row = h('div', { class: `sheet${on ? ' on' : ''}${sh.hidden ? ' hidden' : ''}`, role: 'listitem' });
    const name = h(
      'button',
      {
        class: 'name',
        title: on ? 'Drawing here · tap to rename' : 'Draw on this sheet',
        'aria-current': on ? 'true' : null,
        onclick: () => (on ? this.rename(sh, name) : this.send({ do: 'select', sheet: sh.id })),
      },
      `${icon(sh.kind === 'trace' ? 'trace' : 'paper', 18)}<span>${esc(sh.name)}</span>`,
    );
    const ib = (id, title, attrs, cmd) =>
      h('button', { class: 'ib', title, 'aria-label': title, onclick: () => this.send(cmd), ...attrs }, icon(id, 18));
    const id = sh.id;
    row.append(
      name,
      ib('eye', sh.hidden ? 'Show' : 'Hide', { class: sh.hidden ? 'ib off' : 'ib' }, { do: 'sheet_state', sheet: id, hidden: !sh.hidden }),
      ib('lock', sh.locked ? 'Unlock' : 'Lock', { 'aria-pressed': String(sh.locked) }, { do: 'sheet_state', sheet: id, locked: !sh.locked }),
      ib('up', 'Up the stack', { disabled: i === top ? '' : null }, { do: 'move_sheet', sheet: id, by: 1 }),
      ib('down', 'Down the stack', { disabled: i === 0 ? '' : null }, { do: 'move_sheet', sheet: id, by: -1 }),
      ib('remove', 'Remove the sheet', { disabled: top === 0 ? '' : null }, { do: 'delete_sheet', sheet: id }),
    );
    if (sh.kind === 'trace') row.append(this.veil(sh));
    if (on) row.append(this.paper(sh));
    return row;
  }

  /** How much the trace sheet veils the sheets below it. */
  veil(sh) {
    const box = h('label', { class: 'veil' }, 'Veil');
    box.append(
      h('input', {
        type: 'range',
        min: '0',
        max: '0.9',
        step: '0.05',
        value: String(sh.veil),
        'aria-label': `Veil of ${sh.name}`,
        onchange: (e) => this.look(sh, { veil: Number(e.target.value) }),
      }),
    );
    return box;
  }

  /** The active sheet's paper: its stock, its size and how it lies, its edge and, on a page, its scale. */
  paper(sh) {
    const s = this.state;
    const box = h('div', { class: 'paper' });
    const stocks = h('div', { class: 'row', role: 'group', 'aria-label': 'Paper' });
    for (const st of s.stocks.filter((x) => x.trace === (sh.kind === 'trace'))) {
      stocks.append(
        h('button', {
          class: 'stock',
          title: st.name,
          'aria-label': st.name,
          'aria-pressed': String(st.id === sh.paper),
          style: `--c:${st.tone}`,
          onclick: () => this.look(sh, { paper: st.id }),
        }),
      );
    }
    const sizes = [['endless', 'Endless'], ...s.formats.map((f) => [f, f])];
    if (sh.format === 'custom') sizes.push(['custom', 'Own size']);
    const size = h('select', { 'aria-label': 'Paper size', onchange: (e) => this.look(sh, { format: e.target.value }) });
    for (const [v, t] of sizes) {
      size.append(h('option', { value: v, selected: v === sh.format ? '' : null, disabled: v === 'custom' ? '' : null }, esc(t)));
    }
    const sized = sh.format !== 'endless';
    const lies = h('div', { class: 'row', role: 'group', 'aria-label': 'Size and how it lies' });
    lies.append(size);
    for (const [land, label] of [[false, 'Stand'], [true, 'Landscape']]) {
      lies.append(
        h(
          'button',
          {
            'aria-pressed': String(sized && sh.landscape === land),
            disabled: sized && sh.format !== 'custom' ? null : '',
            onclick: () => this.look(sh, { landscape: land }),
          },
          label,
        ),
      );
    }
    const edges = h('div', { class: 'row', role: 'group', 'aria-label': 'Edge' });
    edges.append(h('span', { class: 'label' }, 'Edge'));
    for (const [edge, label] of EDGES) {
      edges.append(
        h(
          'button',
          { 'aria-pressed': String(sh.edge === edge), disabled: sized ? null : '', onclick: () => this.look(sh, { edge }) },
          label,
        ),
      );
    }
    box.append(stocks, lies, edges);
    if (sh.page) box.append(this.scale(sh));
    else if (sh.scale) box.append(h('p', { class: 'note' }, `Over the model at 1:${esc(round(sh.scale))}`));
    return box;
  }

  /** A page's scale: one of the standard scales, or not to scale. */
  scale(sh) {
    const row = h('label', { class: 'row' }, '<span class="label">Scale</span>');
    const pick = h('select', {
      'aria-label': 'Scale',
      onchange: (e) => this.send({ do: 'scale', sheet: sh.id, n: e.target.value ? Number(e.target.value) : null }),
    });
    pick.append(h('option', { value: '', selected: sh.scale ? null : '' }, 'Not to scale'));
    for (const n of this.state.stops) pick.append(h('option', { value: String(n), selected: sh.scale === n ? '' : null }, `1:${n}`));
    if (sh.scale && !this.state.stops.includes(sh.scale)) pick.append(h('option', { value: String(sh.scale), selected: '' }, `1:${round(sh.scale)}`));
    row.append(pick);
    return row;
  }

  look(sh, restyle) {
    this.send({ do: 'look', sheet: sh.id, ...restyle });
  }

  rename(sh, button) {
    const input = h('input', { type: 'text', value: sh.name, 'aria-label': 'Sheet name', maxlength: '60' });
    let done = false;
    const end = (keep) => {
      if (done) return;
      done = true;
      const name = input.value.trim();
      if (keep && name && name !== sh.name) this.send({ do: 'rename_sheet', sheet: sh.id, name });
      input.remove();
      this.fill();
    };
    input.addEventListener('keydown', (e) => {
      if (e.key === 'Enter' || e.key === 'Escape') {
        e.preventDefault();
        e.stopPropagation();
        end(e.key === 'Enter');
      }
    });
    input.addEventListener('blur', () => end(true));
    button.replaceWith(input);
    input.focus();
    input.select();
  }

  add(kind) {
    const n = this.state.sheets.filter((sh) => sh.kind === kind).length + 1;
    this.send({ do: 'new_sheet', kind, name: kind === 'trace' ? `Trace ${n}` : `Sheet ${n}` });
  }
}

function round(n) {
  return n >= 10 ? String(Math.round(n)) : String(Math.round(n * 10) / 10);
}
