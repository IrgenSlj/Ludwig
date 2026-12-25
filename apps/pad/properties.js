// The properties window (G6b, V235) and its key, over the AI window's: what is chosen, on the sheet or in 3D, told as one
// thing. The book says the rows, what they say, and the calls that set them (crates/book/src/chosen.rs); this file paints them
// and knows none of them. A change goes to all that is chosen that has it, as one step.

import { h, esc } from './dom.js';
import { PanelFrame } from './panelframe.js';
import { icon, keyIcon } from './icons.js';
import { key } from './keys.js';
import { hundredths, listed, thickness } from './listed.js';
import { actions, choose, field, keys, note, typed } from './popup.js';
import { CHOICES } from './values.js';

const TITLE = 'Properties of what is chosen (PR)';
const SEVERAL = 'Several';
/** A press makes the grid's lines so much longer or shorter, mm on paper. */
const LONGER = 5;
const NUMBERS = ['storey', 'level', 'height', 'name_height', 'turned', 'stands', 'after'];

export class Properties {
  /** `side` holds the window; `why()` is what was last said of a value that was refused; `chosen(seen, alone)` is what the book tells: of the solids too where 3D is `seen()`, and of the picked place `alone`. */
  constructor(side, send, chosen, seen, why) {
    Object.assign(this, { send, chosen, seen, why, state: null, alone: false, shown: '', held: false, used: null, lastly: null, wrong: null, tied: true });
    this.el = h('div', { id: 'properties', class: 'popup', role: 'group', 'aria-label': 'Properties of what is chosen' });
    this.el.addEventListener('keydown', (e) => e.stopPropagation()); // a key typed in a field is not a tool's
    // A press on a key ends with its release: rows built anew in between, as a field is left, would lose it.
    this.el.addEventListener('pointerdown', (e) => (this.held = Boolean(e.target.closest('button'))));
    for (const end of ['pointerup', 'pointercancel']) window.addEventListener(end, () => this.held && setTimeout(() => ((this.held = false), this.fill())));
    // A field that is left sends what it says, and the rows are built anew before the next one has the focus: it gets it there.
    this.el.addEventListener('blur', (e) => (this.next = this.stops().indexOf(e.relatedTarget)), true);
    this.el.addEventListener('focusin', () => (this.next = -1));
    this.el.addEventListener('focusout', () => setTimeout(() => this.fill()));
    this.key = key(false, { id: 'props-key', hidden: '', title: TITLE, 'aria-label': TITLE, 'aria-controls': 'properties', onclick: () => this.toggle() }, keyIcon('properties'));
    document.body.append(this.key, this.el);
    this.frame = new PanelFrame(side, this.el, {
      id: 'properties', name: 'Properties', sign: keyIcon('properties'), key: this.key, toggle: () => this.toggle(),
      at: () => document.querySelectorAll('#line-key:not([hidden]), #ai-key:not([hidden])').length, // over the corner's other keys
    });
    this.tail = h('div', { class: 'tail', role: 'group', 'aria-label': 'All of it' });
    this.frame.body.append(this.tail);
  }

  /** What in it takes the focus, in order. */
  stops() {
    return [...this.el.querySelectorAll('input, select, button')];
  }

  /** Whether solids are chosen, and in sight. */
  get solids() {
    return this.seen() && Boolean(this.state.solids?.length);
  }

  toggle() {
    if (!this.frame.bring()) this.send({ do: 'run', id: 'properties' });
  }

  /** Once it is folded, its line holds the row used last. */
  folded() {
    if (this.frame.open || this.lastly === this.used) return;
    this.lastly = this.used;
    this.shown = '';
    this.fill();
  }

  /** The key is there while something is chosen; the window, once opened, comes with each choice until its key is pressed again. */
  render(s) {
    if (s.properties === undefined) return; // the pad alone has none
    this.state = s;
    const some = Boolean(s.status.selected || s.status.grid || this.solids);
    if (!some) this.alone = false;
    const open = some && s.properties;
    this.key.hidden = !some;
    this.key.style.setProperty('--under', String(this.frame.at()));
    if (!open) this.shown = this.who = '';
    const was = this.who;
    this.on = open;
    this.fill();
    this.frame.show(open, was !== this.who); // something else is chosen: one alone opens for it
  }

  fill() {
    if (!this.on || this.held) return;
    const all = this.chosen(this.seen(), this.alone);
    if (!all) return void this.frame.show(false);
    const now = JSON.stringify(all);
    if (now === this.shown) return;
    // What is typed is not taken away under the person's hand, unless they chose something else.
    const who = JSON.stringify([all.title, all.rows.map((r) => r.to)]);
    if (who === this.who && this.el.contains(document.activeElement) && document.activeElement.matches('input')) return;
    if (who !== this.who) this.wrong = this.asks = null;
    Object.assign(this, { shown: now, who });
    const s = this.state;
    this.frame.sub.textContent = all.title;
    const of = all.places && keys('', [
      { text: 'All places', value: false, pressed: !this.alone, title: 'What is said is of all its places' },
      { text: 'This one', value: true, pressed: this.alone, title: 'What is said is of the picked place alone' },
    ], (alone) => ((this.alone = alone), this.fill()));
    // A new one in one line: its name, a colon and what it says.
    const add = all.solids && field('Add', { value: '', hint: 'Fire rating: 30 min' }, (text) => {
      const [, name, said] = /^([^:]+):(.+)$/.exec(text) ?? [];
      if (name) this.run('describe', all.solids.map((to) => ({ ...to, about: [{ name: name.trim(), to: said.trim() }] })));
    });
    const like = s.status.selected && !this.solids && actions([{
      text: 'Match', icon: 'match', disabled: s.status.selected > 1,
      title: s.status.selected > 1 ? 'Choose one thing to take the look from' : 'Take this look, then click each thing to give it to',
      run: () => this.send({ do: 'run', id: 'match' }),
    }]);
    // The line at the foot holds the row used last, at first the first one that acts.
    const rows = [['Match', like], ['Places', of], ...all.rows.flatMap((r) => [[r.run && r.held === undefined && !r.floor ? r.label : null, this.row(r)], [null, r.lengths && this.lengths(r, all.rows)]]), ['Add', add]].filter(([, row]) => row);
    const [, line] = rows.find(([label]) => label && label === this.lastly) ?? rows.find(([label]) => label) ?? [];
    this.frame.last.replaceChildren(...(line ? [line] : []));
    this.frame.rows.replaceChildren(...rows.map(([, row]) => row).filter((row) => row !== line), ...(all.stays ? [note(all.stays)] : []));
    this.tail.replaceChildren(...(all.grid ? this.foot(all.grid, all.title) : []));
    if (this.next >= 0) this.stops()[this.next]?.focus();
  }

  row(r) {
    const said = r.several ? null : r.said;
    if (!r.run) return h('div', { class: 'field' }, `<span>${esc(r.label)}</span><output>${esc(said ?? SEVERAL)}</output>`);
    const set = (value) => value !== said && this.run(r.run, r.to.map((to) => ({ ...to, ...given(r, value) })), r.label, value);
    if (r.held !== undefined || r.floor) return this.line(r, said, set);
    if (r.field === 'colour') return this.colours(r, said, set);
    if (r.field === 'dash') {
      const dash = keys(r.label, CHOICES.dash.map(([value, title]) => ({ value, title, pressed: value === said, cls: 'line' })), set);
      dash.querySelectorAll('button').forEach((b, i) => (b.innerHTML = keyIcon(CHOICES.dash[i][0])));
      return dash;
    }
    // Several are left as they are until something is typed.
    const wrong = this.wrong?.label === r.label ? this.wrong.value : null;
    if (r.field === 'weight') {
      const value = wrong ?? (r.several ? '' : thickness(r.said));
      const texts = r.choices.map(([v]) => thickness(v));
      return this.typed(r, listed(r.label, { value, hint: r.several ? SEVERAL : '', unit: 'mm', texts }, (v) => String(hundredths(v)) !== said && set(v)));
    }
    if (!r.choices) {
      return this.typed(r, field(r.label, { value: wrong ?? r.said, hint: r.several ? SEVERAL : r.usual || (r.said && 'empty takes it away') }, (v) => (v || said) && set(v)));
    }
    const row = h('label', { class: r.several ? 'field several' : 'field' }, `<span>${esc(r.label)}</span>`);
    const options = r.choices.map(([v, t]) => [v, t]);
    row.append(choose(r.label, r.several ? [[SEVERAL, SEVERAL, true], ...options] : options, said ?? SEVERAL, set));
    return row;
  }

  /** How long the lines and gaps of a broken line are (V240), in mm where all are as thick, else in line widths; tied, one takes the other along. */
  lengths(r, rows) {
    const weight = rows.find((w) => w.field === 'weight' && !w.several)?.said;
    const wide = weight ? weight / 100 : 1;
    const unit = weight ? 'mm' : 'times the thickness';
    const said = r.lengths.map((l) => String(+(l * wide).toFixed(2)));
    const row = h('div', { class: 'field lengths', role: 'group', 'aria-label': 'Lengths' }, '<span>Lengths</span>');
    ['line', 'gap'].forEach((name, i) => r.lengths[i] && row.append(typed({ value: said[i], label: `Length of a ${name}, ${unit}` }, (v) => {
      if (!v || v === said[i]) return;
      const to = Number(v.replace(',', '.')) / wide;
      const by = this.tied ? to / r.lengths[i] : 1;
      const all = r.lengths.map((l, j) => (j === i ? to : l * by)).filter((l) => l !== 0);
      const dash = `${r.said} ${all.map((l) => +l.toFixed(2)).join(' ')}`;
      this.run(r.run, r.to.map((at) => ({ ...at, dash })), 'Lengths', v);
    })));
    const tie = h('input', { type: 'checkbox', onchange: () => (this.tied = tie.checked) });
    tie.checked = this.tied;
    const box = h('label', { class: 'tie', title: 'One takes the other along' });
    box.append(tie, 'Tied');
    if (r.lengths[0]) row.append(box);
    return this.typed({ label: 'Lengths' }, row);
  }

  /** The field of a row, as it stands: of several that differ, or with why what was typed into it was refused. */
  typed(r, box) {
    const wrong = this.wrong?.label === r.label ? this.wrong : null;
    box.classList.toggle('several', Boolean(r.several && !wrong));
    if (!wrong) return box;
    box.classList.add('wrong');
    box.querySelector('input').setAttribute('aria-invalid', 'true');
    const both = h('div', { class: 'why' });
    both.append(box, h('p', { class: 'note', role: 'alert' }, esc(wrong.why)));
    return both;
  }

  /** A line of the grid, or a floor: its name, how far it stands, whether a line is held, and a key that takes it out. */
  line(r, said, set) {
    const run = (more) => this.run(r.run, r.to.map((to) => ({ ...to, ...more })));
    const what = r.floor ? 'floor' : 'line';
    const far = { after: 'mm after the line before it', stands: 'mm from the corner', storey: 'mm up to the next floor', level: 'mm over zero' }[r.field];
    const row = h('div', { class: 'field grid-line', role: 'group', 'aria-label': `${r.floor ? 'Floor' : 'Line'} ${r.label}` });
    row.append(...[
      typed({ value: r.label, label: `Name of ${what} ${r.label}` }, (v) => v && v !== r.label && run({ rename: v })),
      typed({ value: said, label: `${r.floor ? 'Floor' : 'Line'} ${r.label}, ${far}` }, (v) => v && set(v)),
      !r.floor && h('button', { class: 'ib', 'aria-pressed': String(r.held), title: r.held ? 'Held where it is: let it go' : 'Hold it where it is', onclick: () => run({ held: !r.held }) }, icon('lock', 16)),
      h('button', { class: 'ib', title: `Take ${what} ${r.label} out`, onclick: () => run({ remove: true }) }, icon('close', 16)),
    ].filter(Boolean));
    return row;
  }

  /** What is done with the grid as a whole, under the rows and in sight while they scroll. It goes only after a yes: much stands on it. */
  foot({ grid, hidden, in_order: ordered, past }, name) {
    const again = (asks) => ((this.asks = asks), (this.shown = ''), this.fill());
    const run = (more) => this.run('grid', [grid ? { grid, ...more } : more]);
    if (this.asks) {
      const apart = this.asks === 'explode';
      const what = apart ? `Explode ${grid ?? 'the grid'}? Every plan keeps its lines and names as plain ones, a group on each.` : `Delete ${grid ?? 'the grid'}?`;
      const gone = () => (apart ? this.run('take_apart', [{ grid: name }]) : run({ remove: true }));
      return [
        h('p', { class: 'note', role: 'alert' }, `${what} What stands on it stays where it is, but no longer goes along with its lines. Undo brings it back.`),
        actions([
          { text: 'Keep it', run: () => again(false) },
          { text: apart ? 'Yes, explode' : 'Yes, delete', cls: 'yes', run: () => ((this.asks = false), gone()) },
        ]),
      ];
    }
    const step = (by) => run({ run_past: Math.min(Math.max(past + by, 0), 500) });
    return [
      !ordered && actions([{ text: 'Name in order', title: 'Name the lines anew as they stand: 1, 2, 3 across and A, B, C up', run: () => run({ in_order: true }) }]),
      actions([
        { text: 'Shorter', title: `The lines run ${past} mm on paper past the last one they cross`, disabled: past <= 0, run: () => step(-LONGER) },
        { text: 'Longer', title: `The lines run ${past} mm on paper past the last one they cross`, run: () => step(LONGER) },
      ]),
      actions([
        { text: hidden ? 'Show' : 'Hide', title: hidden ? `Show the grid${grid ? 's' : ''} again` : `Hide ${grid ? 'all grids: they stay' : 'the grid: it stays'}, and so does what stands there`, run: () => this.run('layer', [{ layer: 'Grid', hidden: !hidden }]) },
        { text: 'Explode', title: `Turn ${grid ?? 'the grid'} into plain lines: asks first`, run: () => again('explode') },
        { text: 'Delete', title: `Delete ${grid ?? 'the grid'}: asks first`, run: () => again('delete') },
      ]),
    ].filter(Boolean);
  }

  colours(r, said, set) {
    const { palette, own } = this.state;
    const swatch = (value, title, tone, cls = '') => ({ value, title, pressed: value === said, cls: `stock ${cls}`, style: `--c:${tone}` });
    const all = [swatch('medium', 'The instrument’s own colour', own, 'own'), ...palette.map((p) => swatch(p.colour, p.name, p.colour))];
    if (said && said !== 'medium' && !palette.some((p) => p.colour === said)) all.push(swatch(said, said, said));
    return keys(r.label, all, set);
  }

  /** One step, however many calls. A field holds what was typed, so it is painted again whatever the book then says. */
  run(id, args, label, value) {
    this.shown = '';
    this.used = label ?? this.used;
    this.wrong = null;
    const took = this.send({ do: 'row', id, sheet: this.state.sheet, args });
    // A value that was refused stays in its field, with the reason under it.
    if (!took && label) this.wrong = { label, value, why: this.why().replace(/^the call makes nothing: /, '') };
    this.fill();
  }
}

/** The part of a call that says `value`: none for an empty one, a number where the field holds one. */
function given({ field, label }, value) {
  if (field === 'about') return { about: [{ name: label, to: value || null }] };
  if (field === 'loose') return { loose: value ? value === 'true' : null };
  if (field === 'weight') return { weight: hundredths(value) };
  if (field === 'corner') return { corner: value.split(/[\s,;]+/).map(Number) };
  const number = NUMBERS.includes(field) && value !== '' && Number.isFinite(Number(value));
  return { [field]: number ? Number(value) : value || null };
}
