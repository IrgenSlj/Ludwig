// The properties window (G6b, V235) and its key, over the AI window's: what is chosen, on the sheet or in 3D, told as one
// thing. The book says the rows, what they say, and the calls that set them (crates/book/src/chosen.rs); this file paints them
// and knows none of them. A change goes to all that is chosen that has it, as one step.

import { h, esc } from './dom.js';
import { PanelFrame } from './panelframe.js';
import { icon, keyIcon } from './icons.js';
import { key } from './keys.js';
import { hundredths, listed, thickness } from './listed.js';
import { actions, field, holds, keys, note, reason, typed } from './popup.js';

const TITLE = 'Properties of what is chosen (PR, Ctrl 1)';
const SEVERAL = 'Several';
const OWN = 'Instrument’s own';
/** What can be said of the points of one thing. */
const POINTS = [['view', 'As the view'], ['always', 'Always'], ['never', 'Never']];
/** What a row says where no colour is given: a line has its instrument's, a solid its part's or the view's. */
const plain = (r) => (r.run !== 'describe' ? OWN : r.usual ? 'As its part' : 'As the view');

export class Properties {
  /** `side` holds the window; `why()` is what was last said of a value that was refused; `chosen(seen, alone)` is what the book tells: of the solids too where 3D is `seen()`, and of the picked place `alone`. */
  constructor(side, send, chosen, seen, why) {
    Object.assign(this, { send, chosen, seen, why, state: null, alone: false, shown: '', used: null, wrong: null, tied: true });
    this.el = h('div', { id: 'properties', class: 'popup', role: 'group', 'aria-label': 'Properties of what is chosen' });
    this.el.addEventListener('keydown', (e) => {
      e.stopPropagation(); // a key typed in a field is not a tool's
      if (e.key === 'Escape' && this.state.status.likens) this.send({ do: 'like', on: false });
    });
    holds(this);
    // A field that is left sends what it says, and the rows are built anew before the next one has the focus: it gets it there.
    this.el.addEventListener('blur', (e) => (this.next = this.stops().indexOf(e.relatedTarget)), true);
    this.el.addEventListener('focusin', () => (this.next = -1));
    this.el.addEventListener('focusout', () => setTimeout(() => this.fill()));
    this.key = key(false, { id: 'props-key', title: TITLE, 'aria-label': TITLE, 'aria-controls': 'properties', onclick: () => this.toggle() }, keyIcon('properties'));
    document.body.append(this.key, this.el);
    this.frame = new PanelFrame(side, this.el, {
      id: 'properties', name: 'Properties', sign: keyIcon('properties'), key: this.key, toggle: () => this.toggle(),
      at: () => 6, // over the corner's other keys
    });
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

  /** The key is grey while nothing is chosen; the window, once opened, comes with each choice until its key is pressed again. */
  render(s) {
    const before = this.state?.properties;
    this.state = s;
    const some = Boolean(s.status.selected || s.status.grid || this.solids);
    if (!some) this.alone = false;
    // One that was put somewhere by hand stays there, and says that it is empty.
    const open = s.properties && (some || Boolean(this.frame.moved && !this.frame.side.phone));
    this.key.disabled = !some && !open;
    if (open && !some) return this.empty();
    if (!open) this.shown = this.who = '';
    const was = this.who;
    this.on = open;
    this.fill();
    // Something else is chosen: one alone opens for it. Without its key it comes and goes along with the choice.
    this.frame.show(open, was !== this.who, before === s.properties);
  }

  empty() {
    this.on = false;
    this.shown = this.who = '';
    this.frame.sub.textContent = '';
    this.frame.last.replaceChildren(actions([{ text: 'Match', icon: 'match', disabled: true }]));
    this.frame.rows.replaceChildren(note('Nothing is selected.'), note('Pick a part to see it here.'));
    this.frame.show(true);
  }

  fill() {
    if (!this.on || this.held) return;
    const all = this.chosen(this.seen(), this.alone);
    if (!all) return void this.frame.show(false);
    this.sheet = all.on ?? this.state.sheet;
    const { likens, selected } = this.state.status;
    const now = JSON.stringify([all, likens, selected, this.state.points]);
    if (now === this.shown) return;
    // What is typed is not taken away under the person's hand, unless they chose something else.
    const who = JSON.stringify([all.title, all.rows.map((r) => r.to)]);
    if (who === this.who && this.el.contains(document.activeElement) && document.activeElement.matches('input')) return;
    if (who !== this.who) this.wrong = null;
    Object.assign(this, { shown: now, who });
    this.frame.sub.textContent = all.title;
    // Of several kinds one is shown and changed alone, and only those stay lit.
    const count = all.kinds?.reduce((sum, k) => sum + k.count, 0);
    const kinds = all.kinds && keys('', [
      { text: 'All', count, pressed: !all.only },
      ...all.kinds.map((k) => ({ text: k.called, count: k.count, value: k.name, pressed: k.name === all.only })),
    ], (kind) => this.send({ do: 'kind', kind }));
    if (kinds) {
      kinds.classList.add('kinds');
      kinds.setAttribute('aria-label', 'Kinds');
    }
    const of = all.places && keys('', [
      { text: 'All places', value: false, pressed: !this.alone, title: 'What is said is of all its places' },
      { text: 'This one', value: true, pressed: this.alone, title: 'What is said is of the picked place alone' },
    ], (alone) => ((this.alone = alone), this.fill()));
    // A new one in one line: its name, a colon and what it says.
    const add = all.solids && field('Add', { value: '', hint: 'Fire rating: 30 min' }, (text) => {
      const [, name, said] = /^([^:]+):(.+)$/.exec(text) ?? [];
      if (name) this.run('describe', all.solids.map((to) => ({ ...to, about: [{ name: name.trim(), to: said.trim() }] })));
    });
    // Match stands in the line at the foot, with the value set last while the window is folded: the look comes from the next thing clicked.
    const like = selected > 0 && !this.solids && actions([
      { text: 'Match', icon: 'match', title: 'Match properties: take the look of the next thing clicked', pressed: likens, run: () => this.send({ do: 'like', on: !likens }) },
      ...(likens ? [{ text: 'Cancel', run: () => this.send({ do: 'like', on: false }) }] : []),
    ]);
    const last = all.rows.find((r) => r.label === this.used) ?? all.rows.find((r) => r.run);
    this.frame.last.replaceChildren(...[like, last && !likens && h('span', { class: 'used' }, `${esc(last.label)} <b>${esc(this.reads(last))}</b>`)].filter(Boolean));
    if (likens) {
      const to = all.kinds?.find((k) => k.name === all.only)?.count ?? selected;
      const look = all.rows.some((r) => r.field === 'layer') ? 'Layer, colour, line and thickness go' : 'Colour, line and thickness go';
      return void this.frame.rows.replaceChildren(note('Pick the thing to copy from.'), note(`${look} to ${to === 1 ? 'it' : `all ${to}`}.`));
    }
    // In two halves, which stand beside each other where the window is wide.
    const points = this.points();
    const rows = [...all.rows.map((r) => [this.row(r), r.lengths && this.lengths(r, all.rows)].filter(Boolean)), add ? [add] : [], points ? [points] : []];
    const halves = [rows.slice(0, Math.ceil(rows.length / 2)), rows.slice(Math.ceil(rows.length / 2))].map((some) => {
      const half = h('div', { class: 'half' });
      half.append(...some.flat());
      return half;
    });
    this.frame.rows.replaceChildren(...[kinds, of, ...halves, all.stays && note(all.stays)].filter(Boolean));
    if (this.next >= 0) this.stops()[this.next]?.focus();
  }

  /** Whether the one thing that is picked shows its points: nothing of the book, so no row of its. */
  points() {
    const { picked } = this.state.points;
    if (!picked) return null;
    const called = (value) => POINTS.find(([v]) => v === value)[1];
    return listed('Points', { value: called(picked), hint: '', texts: POINTS.map(([, text]) => text), names: true }, (text) => {
      const one = POINTS.find(([, t]) => t.toLowerCase() === text.toLowerCase());
      if (one) this.send({ do: 'points', picked: one[0] });
    });
  }

  /** What a row says, as a person reads it. */
  reads(r) {
    if (r.several) return SEVERAL;
    if (r.field === 'weight') return `${thickness(r.said)} mm`;
    if (r.field === 'colour') return this.state.palette.find((p) => p.colour === r.said)?.name ?? (r.said === 'medium' ? plain(r) : r.said);
    return r.choices?.find(([value]) => value === r.said)?.[1] || r.said || 'none';
  }

  row(r) {
    const said = r.several ? null : r.said;
    if (!r.run) {
      // What follows from the rest is told, to be read and copied.
      const [, value, unit] = /^(.*?)(?: (mm|m²))?$/.exec(said ?? SEVERAL);
      return h('div', { class: 'field', title: 'It follows from the rest, so it is not set here' }, `<span>${esc(r.label)}</span><output>${esc(value)}</output>${unit ? `<small>${unit}</small>` : ''}${icon('lock', 14)}`);
    }
    const set = (value) => value !== said && this.run(r.run, r.to.map((to) => ({ ...to, ...given(r, value) })), r.label, value);
    // Several are left as they are until something is typed.
    const wrong = this.wrong?.label === r.label ? this.wrong.value : null;
    if (r.field === 'colour') return this.colours(r, wrong, set);
    if (r.field === 'weight') {
      const value = wrong ?? (r.several ? '' : thickness(r.said));
      const texts = r.choices.map(([v]) => thickness(v));
      return this.typed(r, listed(r.label, { value, hint: r.several ? SEVERAL : '', unit: 'mm', texts }, (v) => String(hundredths(v)) !== said && set(v)));
    }
    if (!r.choices) {
      return this.typed(r, field(r.label, { value: wrong ?? r.said, hint: r.several ? SEVERAL : r.usual || (r.said && 'empty takes it away') }, (v) => (v || said) && set(v)));
    }
    return this.named(r, r.choices.map(([v, text]) => [v, text]), wrong, set);
  }

  /** A row whose values have names: one is taken from the list, or typed. What is no name goes to the book as it was typed. */
  named(r, choices, wrong, set, sign) {
    const called = ([v, text]) => text || v;
    const said = r.several ? '' : called(choices.find(([v]) => v === r.said) ?? [r.said]);
    return this.typed(r, listed(r.label, { value: wrong ?? said, hint: r.several ? SEVERAL : '', texts: choices.map(called), names: true, sign }, (text) => {
      const one = choices.find((c) => called(c).toLowerCase() === text.toLowerCase());
      if (text !== said) set(one ? one[0] : text);
    }));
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

  /** Each colour with its name; another one is typed, such as #A84A2C. */
  colours(r, wrong, set) {
    const { palette, own } = this.state;
    const tone = (text) => (text === OWN ? own : palette.find((p) => p.name === text)?.colour ?? text);
    const sign = (text) => (/^#[\da-f]{6}$/i.test(tone(text)) ? `<b class="tone" style="--c:${tone(text)}"></b>` : '');
    return this.named(r, [['medium', plain(r)], ...palette.map((p) => [p.colour, p.name])], wrong, set, sign);
  }

  /** One step, however many calls. A field holds what was typed, so it is painted again whatever the book then says. */
  run(id, args, label, value) {
    this.shown = '';
    this.used = label ?? this.used;
    this.wrong = null;
    const took = this.send({ do: 'row', id, sheet: this.sheet, args });
    // A value that was refused stays in its field, with the reason under it.
    if (!took && label) this.wrong = { label, value, why: reason(this.why()) };
    this.fill();
  }
}

/** The part of a call that says `value`: none for an empty one, a number where the field holds one. */
function given({ field, label, number }, value) {
  if (field === 'about') return { about: [{ name: label, to: value || null }] };
  if (field === 'loose') return { loose: value ? value === 'true' : null };
  if (field === 'weight') return { weight: hundredths(value) };
  return { [field]: number && value !== '' && Number.isFinite(Number(value)) ? Number(value) : value || null };
}
