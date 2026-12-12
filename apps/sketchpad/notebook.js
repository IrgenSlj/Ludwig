// The notebook: the book's sheets, top of the stack first. A row picks the sheet to draw on (tap the active one to
// rename it), shows or hides it, locks it, moves it up or down the stack and removes it; a trace sheet also has
// its veil. Every change is a pad command, undone like a stroke.

import { h, esc, onPressOutside, beside } from './dom.js';
import { icon } from './icons.js';

export class Notebook {
  /** `send(cmd)` runs a pad command and says whether the pad took it. */
  constructor(panel, send) {
    this.panel = panel;
    this.send = send;
    this.anchor = null;
    this.unlisten = null;
    this.state = null;
    this.list = h('div', { class: 'list', role: 'list' });
    const add = (kind, label) =>
      h('button', { onclick: () => this.add(kind) }, `${icon(kind === 'trace' ? 'trace' : 'paper', 18)}${label}`);
    const foot = h('div', { class: 'row' });
    foot.append(add('paper', 'Paper sheet'), add('trace', 'Trace sheet'));
    panel.append(this.list, foot);
    panel.addEventListener('keydown', (e) => {
      if (e.key === 'Escape' && !e.target.matches('input[type=text]')) {
        e.stopPropagation();
        this.close();
      }
    });
  }

  toggle(anchor) {
    if (this.anchor) return this.close();
    this.anchor = anchor;
    anchor.setAttribute('aria-expanded', 'true');
    this.panel.classList.add('on');
    this.fill();
    this.unlisten = onPressOutside([this.panel, anchor], () => this.close());
  }

  close() {
    if (!this.anchor) return false;
    this.panel.classList.remove('on');
    this.anchor.setAttribute('aria-expanded', 'false');
    this.anchor = null;
    this.unlisten?.();
    this.unlisten = null;
    return true;
  }

  render(s) {
    this.state = s;
    if (this.anchor && !this.panel.querySelector('input[type=text]')) this.fill();
  }

  fill() {
    const s = this.state;
    const top = s.sheets.length - 1;
    this.list.replaceChildren(...s.sheets.map((sh, i) => this.row(sh, i, top)).reverse());
    beside(this.panel, this.anchor);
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
        onchange: (e) => this.send({ do: 'veil', sheet: sh.id, veil: Number(e.target.value) }),
      }),
    );
    return box;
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
