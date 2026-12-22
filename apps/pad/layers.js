// The layers: the book's sheets of paper and trace, top of the stack first. A row picks the sheet to draw on (tap
// the active one to rename it), sets how opaque it shows, shows or hides it, locks it, moves it up or down the stack,
// and opens its settings (EDIT): the paper, the veil, the scale, edit paper by hand, remove. One line a sheet, so
// many show at once. Every change is a pad command, undone like a stroke, and a new sheet is cut like the last.

import { h, esc } from './dom.js';
import { icon } from './icons.js';
import { Panel } from './panel.js';
import { SheetSettings } from './sheet.js';

export class Layers extends Panel {
  /** `send(cmd)` runs a pad command and says whether the pad took it. */
  constructor(panel, send, screen) {
    super(panel);
    this.send = send;
    this.state = null;
    this.settings = new SheetSettings(send, () => this.close());
    this.list = h('div', { class: 'list', role: 'list' });
    const screenRow = h('div', { class: 'screen-layer' });
    const keys = screen.sources.map((source) => [h('button', { type: 'button', class: 'screen-share' }), source]);
    const name = h('span', {});
    const visibility = h('button', { type: 'button' });
    const stop = h('button', { type: 'button', id: 'screen-stop', hidden: '' }, 'Stop sharing');
    const status = h('small', { class: 'screen-status', role: 'status' });
    screenRow.append(name, visibility);
    document.body.append(stop);
    screen.mount({ keys, status, row: screenRow, name, visibility, stop });
    const add = (kind, label) => h('button', { onclick: () => this.add(kind) }, `${icon(kind, 18)}${label}`);
    this.newFigure = add('figure', 'New figure');
    this.newFigure.title = 'A sheet drawn in model mm, shown on pages at 1:N by Place view';
    const foot = h('div', { class: 'row' });
    foot.append(add('paper', 'New paper'), add('trace', 'New trace'), this.newFigure, ...keys.map(([button]) => button));
    panel.append(this.list, screenRow, foot, status);
  }

  inside() {
    return [this.settings.el];
  }

  close() {
    this.settings.close();
    return super.close();
  }

  render(s) {
    this.state = s;
    this.settings.render(s);
    this.newFigure.hidden = !s.groups.some((g) => g.entries.some((e) => e.id === 'place_view'));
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
      `${icon(sh.kind === 'trace' ? 'trace' : sh.figure ? 'figure' : 'paper', 18)}<span>${esc(sh.name)}</span>`,
    );
    const ib = (id, title, attrs, cmd) =>
      h('button', { class: 'ib', title, 'aria-label': title, onclick: () => this.send(cmd), ...attrs }, icon(id, 18));
    const id = sh.id;
    const opacity = h('input', {
      class: 'fade',
      type: 'range',
      min: '0',
      max: '1',
      step: '0.05',
      value: String(sh.opacity),
      title: `Paper opacity ${Math.round(sh.opacity * 100)}%`,
      'aria-label': `Paper opacity of ${sh.name}`,
      onchange: (e) => this.send({ do: 'sheet_state', sheet: id, opacity: Number(e.target.value) }),
    });
    const edit = h('button', { class: 'edit', title: 'Paper, scale and the sheet', 'aria-haspopup': 'dialog' }, 'Edit');
    edit.addEventListener('click', () => this.settings.open(edit, id, [this.panel]));
    row.append(
      name,
      opacity,
      ib('eye', sh.hidden ? 'Show' : 'Hide', { class: sh.hidden ? 'ib off' : 'ib' }, { do: 'sheet_state', sheet: id, hidden: !sh.hidden }),
      ib('lock', sh.locked ? 'Unlock' : 'Lock', { 'aria-pressed': String(sh.locked) }, { do: 'sheet_state', sheet: id, locked: !sh.locked }),
      ib('up', 'Up the stack', { disabled: i === top ? '' : null }, { do: 'move_sheet', sheet: id, by: 1 }),
      ib('down', 'Down the stack', { disabled: i === 0 ? '' : null }, { do: 'move_sheet', sheet: id, by: -1 }),
      edit,
    );
    return row;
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
    const is = (sh) => (sh.kind === 'trace' ? 'trace' : sh.figure ? 'figure' : 'paper');
    const n = this.state.sheets.filter((sh) => is(sh) === kind).length + 1;
    if (kind === 'figure') this.send({ do: 'new_figure', name: `Figure ${n}` });
    else this.send({ do: 'new_sheet', kind, name: kind === 'trace' ? `Trace ${n}` : `Sheet ${n}` });
  }
}
