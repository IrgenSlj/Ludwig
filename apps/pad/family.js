// A block's named values (R5): the table of its values and types in the settings of its sheet, and the fields beside a copy that is
// picked. Every change is the row a program calls, with the same fields, and what breaks is said in the pad's own words.

import { h, esc } from './dom.js';
import { choose, actions, note } from './popup.js';

/** A length as typed: a number, null for an empty field, or undefined for what is no number. */
const typed = (text) => (text === '' ? null : Number.isFinite(Number(text)) ? Number(text) : undefined);
export const shown = (n) => (n == null ? '' : String(Math.round(n * 1000) / 1000));

/** Calls `set` with the length that a text is; false where it is no number. */
export function number(text, set) {
  const n = typed(text);
  return n === undefined ? false : set(n);
}

/** A row of a table: its head, then its cells. */
export function tableRow(head, cells) {
  const tr = h('tr', {});
  for (const c of [head, ...cells]) {
    const td = h('td', {});
    td.append(c);
    tr.append(td);
  }
  return tr;
}

/** A field that calls `set` with its text when it is left with another one. Enter leaves it, Escape puts back what it was. */
export function cell(label, value, hint, set) {
  let was = value;
  const input = h('input', {
    type: 'text', value, placeholder: hint, 'aria-label': label, title: label, autocomplete: 'off', maxlength: '64',
    onfocus: (e) => (was = e.target.value),
    onblur: (e) => {
      const text = e.target.value.trim();
      if (document.activeElement === e.target || text === was) return;
      if (set(text) === false) e.target.value = was;
    },
    onkeydown: (e) => {
      e.stopPropagation();
      if (e.key === 'Escape') e.target.value = was;
      if (e.key === 'Enter' || e.key === 'Escape') e.target.blur();
    },
  });
  return input;
}

/** The rows of a block's settings: its values across, what each is drawn at and its range, then a row for each type. */
export function familyRows(sh, send) {
  if (!sh.block) return [];
  const call = (id, args) => send({ do: 'row', id, sheet: sh.id, args }) !== false;
  const measure = () => send({ do: 'run', id: 'named_value' });
  const { values = [], types = [] } = sh.family ?? {};
  if (!values.length) {
    return [note('No named values yet: with one, such as a width, a copy can have another size than the block.'), actions([{ text: 'Name a value', title: 'Then pick the edge that stays and the one that goes', run: measure }])];
  }
  const gone = (label, run) => h('button', { title: label, 'aria-label': label, onclick: run }, '×');
  const table = h('table', { class: 'family', 'aria-label': 'Named values and types' });
  table.append(tableRow('', [...values.map((v) => cell(`Name of the value ${v.name}`, v.name, '', (rename) => !!rename && call('named_value', { name: v.name, rename }))), '']));
  table.append(tableRow('As drawn', [...values.map((v) => (v.drawn == null ? 'gone' : shown(v.drawn))), '']));
  for (const [end, text] of [['least', 'Least'], ['most', 'Most']]) {
    table.append(tableRow(text, [...values.map((v) => cell(`${text} ${v.name}`, shown(v[end]), 'any', (t) => number(t, (n) => call('named_value', { name: v.name, [end]: n })))), '']));
  }
  for (const t of types) {
    const name = cell(`Name of the type ${t.name}`, t.name, '', (rename) => !!rename && call('block_type', { type: t.name, rename }));
    const cells = values.map((v) => cell(`${v.name} of ${t.name}`, shown(t.values[v.name]), shown(v.drawn), (text) => number(text, (n) => call('block_type', { type: t.name, values: [{ name: v.name, to: n }] }))));
    table.append(tableRow(name, [...cells, gone(`Remove the type ${t.name}`, () => call('block_type', { type: t.name, remove: true }))]));
  }
  table.append(tableRow('', [...values.map((v) => gone(`Remove the value ${v.name}`, () => call('named_value', { name: v.name, remove: true }))), '']));
  let n = types.length + 1;
  while (types.some((t) => t.name === `Type ${n}`)) n++;
  const drawn = values.filter((v) => v.drawn != null).map((v) => ({ name: v.name, to: Number(shown(v.drawn)) }));
  return [table, actions([
    { text: 'New type', title: 'A type as the block is drawn; then give it other values', run: () => call('block_type', { type: `Type ${n}`, values: drawn }) },
    { text: 'Name a value', title: 'Then pick the edge that stays and the one that goes', run: measure },
  ])];
}

/** The type and the values of the copies picked, in the strip beside the tool. */
export class CopyFields {
  constructor(el, send) {
    this.el = el;
    this.send = send;
    this.key = '';
  }

  /** Whether it shows. Built anew only when something differs, and never under a field being typed in. */
  render(s) {
    const { copies } = s;
    const block = copies && s.sheets.find((sh) => sh.id === copies.of);
    this.el.hidden = !block;
    if (!block) {
      this.key = '';
      return false;
    }
    const key = JSON.stringify([copies, block.family, s.sheet]);
    if (key === this.key || (this.el.contains(document.activeElement) && document.activeElement.matches('input'))) return true;
    this.key = key;
    const { values, types } = block.family;
    const call = (args) => this.send({ do: 'row', id: 'copy_type', sheet: s.sheet, args: { items: copies.items, ...args } }) !== false;
    const type = types.find((t) => t.name === copies.type);
    const fields = values.map((v) => {
      const of = type?.values[v.name] ?? v.drawn;
      const box = h('label', {}, `<span>${esc(v.name)}</span>`);
      box.append(cell(v.name, shown(copies.values[v.name]), shown(of), (text) => number(text, (n) => call({ values: [{ name: v.name, to: n }] }))));
      return box;
    });
    const kinds = [['', 'As drawn'], ...types.map((t) => [t.name, t.name])];
    this.el.replaceChildren(h('b', {}, esc(block.name)), choose('Type', kinds, copies.type ?? '', (t) => call({ type: t || null })), ...fields);
    return true;
  }
}
