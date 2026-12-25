// The talks in the AI window (agent.js, talks.js): a tab for each of the last ones, the open one with what is older folded, and
// the list of all with its search. What a talk is made of and what the file keeps of it is in talks.js; this shows it.

import { esc, h } from './dom.js';
import { icon } from './icons.js';
import { actions } from './popup.js';
import { when } from './talks.js';

/** How many of the last lines stand open; those before them are folded. */
const FRESH = 6;
/** How a step ended, before what it was. */
const ENDED = {
  saved: () => 'Done.',
  declined: ({ words }) => (words ? `No: ${words}` : 'No.'),
  gone: () => 'The drawing changed first.',
};

/** One line of a talk. */
function lineOf(line) {
  if (line.who === 'step') return h('p', { class: 'step' }, `<b>${esc(ENDED[line.stand]?.(line) ?? '')}</b> ${esc(line.text)}`);
  return h('p', { class: line.who === 'person' ? 'typed' : 'said' }, esc(line.text));
}

export class TalkView {
  /** `changed()` hears that another talk is open, or that the list came or went. */
  constructor(talks, changed) {
    Object.assign(this, { talks, changed, listing: false, asks: null });
    this.tabs = h('div', { class: 'tabs', role: 'tablist', 'aria-label': 'Talks', onkeydown: (e) => this.arrow(e) });
    this.earlier = h('details', { hidden: '', ontoggle: () => this.unfolds() });
    this.sum = h('summary');
    this.old = h('div', { class: 'log' });
    this.earlier.append(this.sum, this.old);
    this.log = h('div', { class: 'log', role: 'log', 'aria-label': 'Said and answered' });
    this.key = h('button', { type: 'button', class: 'talks-key', title: 'All talks', 'aria-label': 'All talks', 'aria-pressed': 'false', onclick: () => this.lists(!this.listing) }, icon('list', 18));
    this.search = h('input', { type: 'text', 'aria-label': 'Search all talks', placeholder: 'Search all talks', oninput: () => this.found(), onkeydown: (e) => this.typed(e) });
    const field = h('label', { class: 'search' }, icon('search', 18));
    field.append(this.search);
    this.rows = h('div', { class: 'found' });
    this.list = h('div', { class: 'list', hidden: '' });
    this.list.append(field, this.rows);
    this.show();
  }

  /** Shows the open talk anew, and the tabs. */
  show() {
    const { lines } = this.talks.on;
    this.from = Math.max(0, lines.length - FRESH);
    this.log.replaceChildren(...lines.slice(this.from).map(lineOf));
    this.earlier.open = false;
    this.old.replaceChildren();
    this.folds();
    this.head();
    this.changed();
  }

  /** One line came to `talk`: the oldest that stands open goes to those before, so that a reader hears the new one alone. */
  add(talk, line) {
    const one = this.talks.add(talk, line);
    this.head();
    if (talk !== this.talks.on) return;
    this.log.append(lineOf(one));
    if (this.log.childElementCount > FRESH) {
      const oldest = this.log.firstElementChild;
      if (this.earlier.open) this.old.append(oldest);
      else oldest.remove();
      this.from++;
      this.folds();
    }
    this.changed();
  }

  folds() {
    this.earlier.hidden = !this.from;
    const steps = this.talks.on.lines.slice(0, this.from).every((l) => l.who === 'step');
    this.sum.textContent = `Earlier · ${this.from} ${steps ? 'step' : 'line'}${this.from === 1 ? '' : 's'}`;
  }

  /** The lines before are made when they are first asked for: a long talk has many. */
  unfolds() {
    if (this.earlier.open && !this.old.childElementCount) this.old.append(...this.talks.on.lines.slice(0, this.from).map(lineOf));
  }

  /** The tabs, a new talk among them until it has its first line, and the key for one more. */
  head() {
    const { on, tabs } = this.talks;
    const all = tabs.includes(on) ? tabs : [...tabs, on];
    const tab = (talk) => {
      const open = talk === on;
      const name = talk.name || 'New talk';
      return h('button', {
        type: 'button', role: 'tab', class: 'tab', title: open && talk.name ? `${name} · press twice to rename` : name, 'aria-selected': String(open), tabindex: open ? '0' : '-1',
        onclick: () => (open ? this.listing && this.lists(false) : this.goes(talk)), ondblclick: () => talk.name && this.names(talk),
      }, `<span>${esc(name)}</span>`);
    };
    const plus = h('button', { type: 'button', class: 'plus', title: 'New talk', 'aria-label': 'New talk', disabled: on.lines.length ? null : '', onclick: () => this.goes(null) }, icon('plus', 14));
    this.tabs.replaceChildren(...all.map(tab), plus);
  }

  goes(talk) {
    this.talks.open(talk);
    this.listing = false;
    this.listed();
    this.show();
    this.tabs.querySelector('[aria-selected=true]').scrollIntoView({ block: 'nearest', inline: 'nearest' });
  }

  arrow(e) {
    const step = { ArrowRight: 1, ArrowLeft: -1 }[e.key];
    const at = this.talks.tabs.indexOf(this.talks.on);
    const next = step && this.talks.tabs[at < 0 ? this.talks.tabs.length + step : at + step];
    if (e.target.matches('input') || !step) return;
    e.preventDefault();
    e.stopPropagation();
    if (!next) return;
    this.goes(next);
    this.tabs.querySelector('[aria-selected=true]').focus();
  }

  /** The name of a talk becomes a field; Enter or another place keeps what is typed, Escape does not. */
  names(talk) {
    const input = h('input', { type: 'text', 'aria-label': 'Name of the talk', value: talk.name, maxlength: '80' });
    let over = false;
    const done = (keeps) => {
      if (over) return;
      over = true;
      if (keeps) this.talks.rename(talk, input.value);
      this.head();
    };
    input.addEventListener('blur', () => done(true));
    input.addEventListener('keydown', (e) => {
      e.stopPropagation();
      if (e.key === 'Escape') e.preventDefault();
      if (e.key === 'Enter' || e.key === 'Escape') done(e.key === 'Enter');
    });
    this.tabs.querySelector('[aria-selected=true]').replaceWith(input);
    input.focus();
    input.select();
  }

  // ---- all talks

  /** The list of all in place of the talk, or the talk again. */
  lists(listing) {
    this.listing = listing;
    this.search.value = '';
    this.listed();
    if (listing) this.search.focus();
    this.changed();
  }

  listed() {
    this.asks = null;
    this.key.setAttribute('aria-pressed', String(this.listing));
    this.list.hidden = !this.listing;
    if (this.listing) this.found();
  }

  typed(e) {
    e.stopPropagation();
    if (e.key !== 'Escape') return;
    e.preventDefault(); // it is not the window's yet
    if (this.search.value) {
      this.search.value = '';
      this.found();
    } else {
      this.lists(false);
      this.key.focus();
    }
  }

  found() {
    const words = this.search.value.trim();
    const all = this.talks.list(words);
    const row = ({ talk, found }) => {
      if (talk === this.asks) return this.asking(talk);
      const about = found ? `“${found.map(([text, marked]) => (marked ? `<mark>${esc(text)}</mark>` : esc(text))).join('')}”`
        : `${this.talks.tabs.includes(talk) ? 'Open · ' : ''}${when(talk.at)}`;
      const el = h('div', { class: 'talk-row' });
      el.append(
        h('button', { type: 'button', class: 'goes', onclick: () => this.goes(talk) }, `<b>${esc(talk.name)}</b><span>${about}</span>`),
        h('button', { type: 'button', class: 'forgets', title: 'Delete this talk', 'aria-label': `Delete the talk ${talk.name}`, onclick: () => ((this.asks = talk), this.found()) }, icon('close', 14)),
      );
      return el;
    };
    const none = words ? 'No talk has these words.' : 'No talk yet.';
    this.rows.replaceChildren(...(all.length ? all.map(row) : [h('p', { class: 'note' }, none)]));
  }

  /** It cannot be brought back, so it is asked first. */
  asking(talk) {
    const el = h('div', { class: 'talk-row asks-first' }, `<p>Delete “${esc(talk.name)}”? It cannot be brought back. The drawing stays.</p>`);
    const over = (does) => {
      this.asks = null;
      if (does) this.talks.forget(talk);
      this.show();
      this.found();
    };
    el.append(actions([{ text: 'Keep it', run: () => over(false) }, { text: 'Yes, delete', danger: true, run: () => over(true) }]));
    return el;
  }
}
