// What holds for the project (N3.8g): up to 20 short lines the person wrote for whoever draws in it, as "Posts stand on the grid".
// They are a part of the project's file, beside the book; every agent is told them with its first look (`agent::rules`).

import { h, esc } from './dom.js';
import { icon } from './icons.js';

/** The part of the file. */
export const PART = 'rules.json';
const KIND = 'ludwig.rules';
const LINES = 20;
const LONG = 200;

export class Rules {
  /** `keep(text)` is given what the file should have, after each change. */
  constructor(keep) {
    this.keep = keep;
    this.sum = h('summary');
    this.rows = h('div', { class: 'rules' });
    this.el = h('details', { class: 'holds', ontoggle: () => this.el.open || ((this.adds = false), this.show()) });
    this.el.append(this.sum, this.rows);
    this.read(null);
  }

  /** Takes up the lines in the text of a file's part, or none. Those of a newer Ludwig stay in the file, untouched. */
  read(text) {
    Object.assign(this, { lines: [], keeps: true, adds: false });
    try {
      const { kind, version, lines } = text === null ? { kind: KIND, version: 1, lines: [] } : JSON.parse(text);
      this.keeps = kind === KIND && version === 1;
      if (this.keeps) this.lines = lines.filter((l) => typeof l === 'string' && l.trim()).slice(0, LINES);
    } catch {
      this.keeps = false;
    }
    this.show();
  }

  is(lines) {
    this.lines = lines;
    this.keep(lines.length ? JSON.stringify({ kind: KIND, version: 1, lines }) : null);
    this.show();
  }

  show() {
    const { lines, keeps } = this;
    this.sum.textContent = `Holds for this project${lines.length ? ` · ${lines.length}` : ''}`;
    const row = (line, i) => {
      const el = h('div', { class: 'rule' }, `<span>${esc(line)}</span>`);
      const says = `Forget “${line}”`;
      el.append(h('button', { type: 'button', title: says, 'aria-label': says, onclick: () => (this.is(lines.filter((_, k) => k !== i)), this.sum.focus()) }, icon('close', 14)));
      return el;
    };
    const last = !keeps ? h('p', { class: 'note' }, 'This Ludwig cannot read the rules in this file. They stay in it.')
      : this.adds ? this.field()
      : lines.length < LINES ? h('button', { type: 'button', class: 'does', onclick: () => this.asks() }, 'Add a rule')
      : h('p', { class: 'note' }, `These are ${LINES}, as many as there can be.`);
    const why = keeps && !lines.length && h('p', { class: 'note' }, 'Short lines that each agent is told first, as “Posts stand on the grid”.');
    this.rows.replaceChildren(...[why, ...lines.map(row), last].filter(Boolean));
  }

  asks() {
    this.adds = true;
    this.show();
    this.rows.querySelector('input').focus();
  }

  /** Enter keeps the line and asks for the next; another place keeps it too, Escape does not. */
  field() {
    const input = h('input', { type: 'text', 'aria-label': 'A rule for this project', placeholder: 'What should always hold?', maxlength: String(LONG) });
    let over = false;
    const done = (keeps, more) => {
      if (over) return;
      over = true;
      this.adds = false;
      const line = input.value.trim().replace(/\s+/g, ' ');
      if (keeps && line && !this.lines.includes(line)) this.is([...this.lines, line]);
      else this.show();
      if (more && line && this.lines.length < LINES) this.asks();
      else if (more) this.sum.focus();
    };
    input.addEventListener('blur', () => done(true, false));
    input.addEventListener('keydown', (e) => {
      e.stopPropagation();
      if (e.key === 'Escape') e.preventDefault();
      if (e.key === 'Escape' || (e.key === 'Enter' && !e.isComposing)) done(e.key === 'Enter', true);
    });
    return input;
  }
}
