// The layers: the book's sheets of paper and trace, top of the stack first. Ludwig lists them in two sections, what lies
// in the modelling space and the pages it is shown on (PLAN M1), and between them the project's layers (R2b), whose rows
// are in `strata.js`; the pad has paper and traces alone. A row picks the sheet to draw on (tap
// the active one to rename it), sets how opaque it shows, shows or hides it, locks it, moves it up or down the stack,
// and opens its settings (EDIT): the paper, the veil, the scale, edit paper by hand, remove. One line a sheet, so
// many show at once. Every change is a pad command, undone like a stroke, and a new sheet is cut like the last.

import { h, esc, rename } from './dom.js';
import { icon } from './icons.js';
import { Panel } from './panel.js';
import { SheetSettings } from './sheet.js';
import { Strata } from './strata.js';

export class Layers extends Panel {
  /** `send(cmd)` runs a pad command and says whether the pad took it; `ludwig` lists the sheets in two sections. */
  constructor(panel, send, screen, ludwig) {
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
    const row = (...held) => {
      const made = h('div', { class: 'row' });
      made.append(...held);
      return made;
    };
    const paper = add('paper', ludwig ? 'New sheet' : 'New paper');
    const trace = add('trace', 'New trace');
    const share = keys.map(([button]) => button);
    if (ludwig) {
      paper.title = 'A page to show the model on, at 1:N';
      this.pages = h('div', { class: 'list', role: 'list', 'aria-label': 'Sheets' });
      this.list.setAttribute('aria-label', 'Model');
      this.strata = new Strata(send, panel);
      const head = (text) => h('div', { class: 'section', 'aria-hidden': 'true' }, text);
      this.blocksHead = head('Blocks');
      this.blocks = h('div', { class: 'list', role: 'list', 'aria-label': 'Blocks' });
      panel.append(head('Model'), this.list, row(this.newFigure), this.blocksHead, this.blocks, this.strata.head, this.strata.list, row(this.strata.key));
      panel.append(head('Sheets'), this.pages, row(paper));
      panel.append(h('hr', {}), screenRow, row(trace, ...share), status);
    } else {
      panel.append(this.list, screenRow, row(paper, trace, this.newFigure, ...share), status);
    }
  }

  inside() {
    return [this.settings.el, ...(this.strata ? [this.strata.popup.el] : [])];
  }

  close() {
    this.settings.close();
    this.strata?.popup.close();
    return super.close();
  }

  render(s) {
    this.state = s;
    this.settings.render(s);
    this.strata?.render(s);
    this.newFigure.hidden = !s.groups.some((g) => g.entries.some((e) => e.id === 'place_view'));
    // A name being typed keeps the rows as they are until it is done.
    if (this.open && !this.panel.querySelector('input[type=text]')) this.fill();
  }

  fill() {
    const s = this.state;
    if (!s) return;
    const all = s.sheets.map((sh, at) => ({ sh, at }));
    const show = (list, held) => list.replaceChildren(...held.map((_, i) => this.row(held, i)).reverse());
    this.strata?.fill();
    if (this.pages) show(this.pages, all.filter(({ sh }) => sh.page));
    if (this.blocks) {
      const blocks = all.filter(({ sh }) => sh.block);
      show(this.blocks, blocks);
      this.blocksHead.hidden = this.blocks.hidden = !blocks.length;
    }
    show(this.list, this.pages ? all.filter(({ sh }) => !sh.page && !sh.block) : all);
    this.place();
  }

  /** The row of one of the sheets a section holds, each with its place in the whole stack. */
  row(held, i) {
    const s = this.state;
    const { sh, at } = held[i];
    // Past the next one of its section, over any of the other between them.
    const step = (to) => ({ do: 'move_sheet', sheet: sh.id, by: (held[to]?.at ?? at) - at });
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
      ib('up', 'Up the stack', { disabled: i === held.length - 1 ? '' : null }, step(i + 1)),
      ib('down', 'Down the stack', { disabled: i === 0 ? '' : null }, step(i - 1)),
      edit,
    );
    return row;
  }

  rename(sh, button) {
    rename(button, sh.name, 'Sheet name', (name) => this.send({ do: 'rename_sheet', sheet: sh.id, name }), () => this.fill());
  }

  add(kind) {
    const is = (sh) => (sh.kind === 'trace' ? 'trace' : sh.figure ? 'figure' : 'paper');
    const n = this.state.sheets.filter((sh) => is(sh) === kind).length + 1;
    if (kind === 'figure') this.send({ do: 'new_figure', name: `Figure ${n}` });
    else this.send({ do: 'new_sheet', kind, name: kind === 'trace' ? `Trace ${n}` : `Sheet ${n}` });
  }
}
