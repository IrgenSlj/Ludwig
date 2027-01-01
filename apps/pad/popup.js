// The pop-up window, one template for all of them (L18): a head with the title and a close key, then rows made by
// the row makers below, so every pop-up reads the same and stays small. It opens beside what opened it, out of the
// way of the panel that holds it, and closes on its close key, on Escape and on a press outside it and the
// elements it belongs to. Its rows are built again from the state each time the pad answers, as panels are.

import { h, esc, joined, onPressOutside, word } from './dom.js';
import { icon } from './icons.js';

/** How long a phone may take from the finger's leave to the click, ms: a third of a second where the page is enlarged. */
const LATE = 700;

/** A press on a key ends with its click: rows built anew before it would lose it. So `held` of a window says that a key is down,
 * and the window fills itself again after the click, unless the next press has begun by then. A mouse clicks with its release,
 * a finger later (V494), and one that slid off the key not at all. */
export function holds(win) {
  win.held = false;
  const ends = (press, ms) => press && setTimeout(() => win.held === press && ((win.held = false), win.fill()), ms);
  win.el.addEventListener('pointerdown', (e) => (win.held = e.target.closest('button') && e));
  win.el.addEventListener('click', () => ends(win.held, 0), true);
  window.addEventListener('pointerup', (e) => ends(win.held, e.pointerType === 'touch' ? LATE : 0));
  window.addEventListener('pointercancel', () => ends(win.held, 0));
}

export class Popup {
  constructor(id, label) {
    this.el = h('div', { id, class: 'panel popup', role: 'dialog', 'aria-label': label });
    this.name = h('span', { class: 'title' });
    const head = h('div', { class: 'head' });
    const close = h('button', { class: 'ib', title: 'Close', 'aria-label': 'Close', onclick: () => this.close() }, icon('close', 16));
    head.append(this.name, close);
    this.body = h('div', { class: 'body' });
    this.el.append(head, this.body);
    this.el.addEventListener('keydown', (e) => {
      if (e.key !== 'Escape') return;
      e.stopPropagation();
      if (!e.defaultPrevented) this.close(); // a field puts back what it was first
    });
    holds(this);
    this.el.addEventListener('lists', () => this.at && this.place());
    document.body.append(this.el);
    this.at = null;
    this.unlisten = null;
  }

  get open() {
    return this.at !== null;
  }

  /**
   * Opens beside `anchor`. `title()` and `rows()` are asked again on every `fill`; `rows()` answering null closes
   * the pop-up (what it shows is gone). A press inside `inside` keeps it open.
   */
  show(anchor, title, rows, inside = []) {
    this.close();
    const a = anchor.getBoundingClientRect();
    const holder = anchor.closest('.panel')?.getBoundingClientRect() ?? a;
    this.at = { left: holder.right + 10, right: holder.left - 10, top: a.top - 12 };
    this.title = title;
    this.rows = rows;
    this.el.classList.add('on');
    this.held = false; // the press that closed it is over
    this.fill();
    this.unlisten = onPressOutside([this.el, anchor, ...inside], () => this.close());
  }

  /** Builds the rows again from the state as it is now. */
  fill() {
    if (!this.at || this.held) return;
    const rows = this.rows();
    if (!rows) return void this.close();
    this.name.textContent = this.title();
    this.body.replaceChildren(...rows.filter(Boolean));
    this.place();
  }

  /** Beside its key, and inside the window. */
  place() {
    const p = this.el.getBoundingClientRect();
    const left = this.at.left + p.width + 8 <= innerWidth ? this.at.left : Math.max(8, this.at.right - p.width);
    this.el.style.left = `${left}px`;
    this.el.style.top = `${Math.max(8, Math.min(this.at.top, innerHeight - p.height - 8))}px`;
  }

  close() {
    if (!this.at) return false;
    this.at = null;
    this.el.classList.remove('on');
    this.unlisten?.();
    this.unlisten = null;
    this.closed?.(); // who opened it may wait for that
    return true;
  }
}

/** A row of keys, one pressed: `options` are `{ value, text, title, pressed, disabled, cls, style }`. */
export function keys(label, options, pick) {
  const row = h('div', { class: 'row', role: 'group', 'aria-label': label });
  if (label) row.append(h('span', { class: 'label' }, esc(label)));
  for (const o of options) {
    const attrs = {
      class: o.cls,
      title: o.title,
      'aria-label': o.title,
      'aria-pressed': o.pressed === undefined ? null : String(o.pressed),
      disabled: o.disabled ? '' : null,
      style: o.style,
      onclick: () => pick(o.value),
    };
    const count = o.count ? `<small>${word(o.count)}</small>` : '';
    row.append(h('button', attrs, o.text ? word(o.text) + count : ''));
  }
  return row;
}

/** Such a row as one switch, for a few of which one is always chosen: signs where none has a word. */
export function oneOf(label, options, pick) {
  const row = keys(label, options, pick);
  row.append(joined(row.querySelectorAll('button'), options.every((o) => !o.text)));
  return row;
}

/** A drop-down: `options` are `[value, text, disabled]`. */
export function choose(label, options, value, set) {
  const pick = h('select', { 'aria-label': label, onchange: (e) => set(e.target.value) });
  for (const [v, t, off] of options) pick.append(h('option', { value: v, selected: v === value ? '' : null, disabled: off ? '' : null }, esc(t)));
  return pick;
}

/**
 * A field for a line of text: `set` gets it each time the field is left, by Enter too; Escape puts back what it was.
 * `hint` shows while it is empty. The next field has the focus only after `set`, so rows are built anew later than that.
 */
export function field(label, { value, hint, name }, set) {
  const box = h('label', { class: 'field' }, `<span>${esc(label)}</span>`);
  box.append(typed({ value, hint, name }, set));
  return box;
}

/** The input of such a field; `label` names one that stands without. */
export function typed({ value, hint, name, label }, set) {
  return h('input', {
    type: 'text', value, placeholder: hint, name, 'aria-label': label, title: label, maxlength: '80', autocomplete: 'off',
    // At once, so that the press on a key that ends it finds the text; a window that is left keeps its field.
    onblur: (e) => document.activeElement !== e.target && set(e.target.value.trim()),
    onfocus: (e) => (value = e.target.value),
    onkeydown: (e) => {
      if (e.key === 'Escape' && e.target.value !== value) (e.target.value = value), e.preventDefault(); // the next one is the window's
      if (e.key === 'Enter') e.target.blur();
    },
  });
}

/** A slider that sends once, where it is let go: one change, one undo step. */
export function slider(label, { min, max, step, value }, set) {
  const box = h('label', { class: 'slider' }, `<span>${esc(label)}</span>`);
  const input = h('input', { type: 'range', min, max, step, value: String(value), onchange: (e) => set(Number(e.target.value)) });
  box.append(input);
  return box;
}

/** A line of actions: `{ text, icon, title, run, disabled, danger }`. */
export function actions(list) {
  const row = h('div', { class: 'row actions' });
  for (const a of list) {
    const attrs = { class: a.cls ?? (a.danger ? 'danger' : null), title: a.title, disabled: a.disabled ? '' : null, 'aria-pressed': a.pressed ? 'true' : null, onclick: a.run };
    row.append(h('button', attrs, `${a.icon ? icon(a.icon, 16) : ''}${esc(a.text)}`));
  }
  return row;
}

/** Why a value was refused, without what only the one who wrote the program reads: the call's own name of it. */
export const reason = (why) => why.replace(/^the call makes nothing: /, '').replace(/^\w+: expected a number, found a string$/, 'Not a number. Try 10 or 2.5.').replace(/^colour: a colour is .*$/, 'Not a colour. Try a name of the list, or #A84A2C.');

/** A line of quiet text. */
export function note(text) {
  return h('p', { class: 'note' }, esc(text));
}
