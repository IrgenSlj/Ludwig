// The window that chooses by what things are (G7b, V234; design system, `ChooseBy`). Its key stands at the bottom right, under
// the one of Properties (V286). Each step keeps some of what there is and stands one line lower, further in, like a stair;
// under it the values that would still divide what is left, one list at a time. A value is kept or taken out; a tap on a step opens its
// own list again, where more values join it; a size has a least and a most; and one thing that is chosen gives all the steps at once (2.3). The pad says what there is
// (crates/sketchbook/src/pad/choose.rs); this file paints it.

import { h, esc } from './dom.js';
import { icon, keyIcon } from './icons.js';
import { key } from './keys.js';
import { PanelFrame } from './panelframe.js';
import { actions, note, oneOf, typed } from './popup.js';

const TITLE = 'Choose by what things are (QS, Ctrl 2)';
const DEEP = 5; // so many steps stand further in
/** The values that a step names, and whether it takes them out. */
const names = (is) => [is?.not ?? is ?? []].flat().filter((v) => typeof v === 'string');
const outs = (is) => is?.not !== undefined;
const sized = (is) => is?.from !== undefined || is?.to !== undefined;
const count = (n, what) => `${n} ${what}${n === 1 ? '' : 's'}`;

export class Sift {
  /** `side` holds the window; `send(cmd)` runs a pad command. */
  constructor(side, send) {
    this.send = send;
    this.by = null; // the list that is looked at, which may be a step's own
    this.out = false; // a value that is pressed is taken out, not kept
    this.key = key(false, { id: 'choose-key', title: TITLE, 'aria-label': TITLE, 'aria-controls': 'sift', onclick: () => this.toggle() }, keyIcon('choose'));
    const el = h('div', { id: 'sift', class: 'panel', role: 'dialog', 'aria-label': 'Choose by' });
    document.body.append(this.key, el);
    this.frame = new PanelFrame(side, el, {
      id: 'choose', name: 'Choose by', sign: keyIcon('choose'), key: this.key, toggle: () => this.toggle(),
      at: () => 5, // under the one of Properties (V402)
    });
    this.clear = h('button', { class: 'does', onclick: () => ((this.by = null), (this.out = false), this.go({})) }, 'Clear');
    this.chosen = h('span', { class: 'f-about', role: 'status' });
    this.frame.last.append(this.chosen, this.clear);
    el.addEventListener('keydown', (e) => {
      if (e.key !== 'Backspace' || !this.steps.length) return;
      e.stopPropagation();
      this.go(this.but(this.steps.length - 1), true);
    });
  }

  toggle() {
    if (!this.frame.bring()) this.send({ do: 'run', id: 'choose' });
  }

  get steps() {
    return this.state?.choose?.steps ?? [];
  }

  /** The steps but the one at `i`, with `more` after them. */
  but(i, more = {}) {
    return { ...Object.fromEntries(this.steps.filter((_, at) => at !== i).map((s) => [s.by, s.is])), ...more };
  }

  /** Where each step, the values under them and the bars stand now: what `moves` starts from. */
  places() {
    const all = new Map();
    for (const el of this.frame.rows.querySelectorAll('.step, .values')) all.set(el.dataset.is, el.getBoundingClientRect().top);
    for (const el of this.frame.rows.querySelectorAll('.value')) all.set(el.dataset.is, el.style.getPropertyValue('--much'));
    return all;
  }

  /** A new step comes in from the value that was pressed, the rows under it make room, and the bars change their length. */
  moves(was) {
    const slide = getComputedStyle(document.documentElement).getPropertyValue('--slide').trim();
    const [, time, easing] = /^([\d.]+)s\s+(.+)$/.exec(slide) ?? [];
    if (!Number(time)) return; // reduced motion
    const timing = { duration: time * 1000, easing };
    for (const el of this.frame.rows.querySelectorAll('.step, .values')) {
      const from = was.get(el.dataset.is) ?? (el.matches('.step') ? this.pressed : undefined);
      const by = from - el.getBoundingClientRect().top;
      if (by) el.animate({ transform: [`translateY(${by}px)`, 'none'] }, timing);
    }
    for (const el of this.frame.rows.querySelectorAll('.value')) {
      const much = was.get(el.dataset.is);
      if (much) el.animate({ width: [much, el.style.getPropertyValue('--much')] }, { ...timing, pseudoElement: '::before' });
    }
  }

  /** Makes the steps; `first` puts the hand on the first value of what is left. */
  go(steps, first = false) {
    this.first = first;
    this.send({ do: 'sift', steps });
  }

  render(s) {
    this.state = s;
    const c = s.choose;
    this.frame.show(Boolean(c));
    const now = c && JSON.stringify([c, this.by, s.status.selected]);
    if (now && now !== this.shown) this.fill(c);
    this.shown = now;
  }

  fill(c) {
    const { steps, offers } = c;
    const chosen = c.solids ? (this.state.solids?.length ?? 0) : this.state.status.selected;
    this.chosen.innerHTML = `<b>${chosen}</b> chosen`;
    this.clear.disabled = !steps.length;
    this.frame.sub.textContent = steps.length ? `${steps.at(-1).left} of ${c.whole}` : count(c.whole, 'thing');
    const { rows } = this.frame;
    const { scrollTop } = rows;
    const was = this.places();
    if (!c.whole && !c.locked) rows.replaceChildren(note('There is nothing here yet.'), note('Draw something, then choose from it.'));
    else rows.replaceChildren(this.stair(c), this.values(c, offers));
    rows.scrollTop = scrollTop;
    this.moves(was);
    this.pressed = undefined;
    if (this.first) (rows.querySelector('.value') ?? rows.querySelector('.away'))?.focus();
    this.first = false;
  }

  /** A colour has its square and its name. */
  named(by, { is, said }) {
    if (by !== 'colour') return esc(said);
    const all = names(is).map((is, _, { length }) => {
      const name = this.state.palette.find((p) => p.colour.toLowerCase() === is.toLowerCase())?.name ?? (length > 1 || is === 'medium' ? is : said);
      return `<i class="ink" style="--c:${esc(is === 'medium' ? this.state.own : is)}"></i>${esc(name === 'medium' ? 'The pen’s own' : name)}`;
    });
    return (outs(is) ? 'Not ' : '') + all.join(' or ');
  }

  stair({ whole, steps, locked }) {
    const all = h('div', { class: 'stair' });
    const row = (i, name, n, ...more) => {
      const is = i ? `step ${steps[i - 1].by}` : 'all';
      const el = h('div', { class: `step${i === steps.length ? ' last' : ''}`, 'data-is': is, style: `--in:${Math.min(i, DEEP)}` }, `<span>${name}</span><b>${n}</b>`);
      el.append(...more);
      if (i) this.opens(el.firstChild, steps[i - 1]);
      return el;
    };
    // The line keeps its room: the window stands at the bottom, and a line that came with the pointer pushed the steps up under it.
    const without = h('p', { class: 'note', role: 'status' });
    without.hidden = !locked && !steps.length;
    const more = locked ? `${locked} more ${locked === 1 ? 'lies on a locked layer' : 'lie on locked layers'}.` : '\u00a0';
    const tell = (text) => (without.textContent = text || more);
    tell('');
    all.append(row(0, 'Everything', whole));
    steps.forEach((s, i) => {
      const name = this.named(s.by, s);
      const label = `Take away ${s.said}`;
      const away = h('button', { class: 'ib away', title: label, 'aria-label': label, onclick: () => this.go(this.but(i), true) }, icon('close', 14));
      const el = row(i + 1, name, s.left, away);
      const over = (is) => {
        el.classList.toggle('goes', is);
        tell(is && `Without ${el.firstChild.textContent}: ${s.without}`);
        this.look(is ? this.but(i) : null);
      };
      this.watch(away, over);
      all.append(el);
    });
    all.append(without);
    return all;
  }

  /** The name of a step is a key to its own list, where more values join it. */
  opens(name, step) {
    if (!step.offer) return;
    const open = () => {
      this.by = this.by === step.by ? null : step.by;
      this.fill(this.state.choose);
    };
    for (const [k, v] of Object.entries({ role: 'button', tabindex: '0', 'aria-expanded': String(this.by === step.by), title: 'More values, or others' })) name.setAttribute(k, v);
    name.addEventListener('click', open);
    name.addEventListener('keydown', (e) => (e.key === 'Enter' || e.key === ' ') && (e.preventDefault(), open()));
  }

  values({ whole, steps, one, like }, offers) {
    const box = h('div', { class: 'values', 'data-is': 'values' });
    if (one) {
      const row = actions([{ text: `All that is like this ${like}`, run: () => this.go({ as: one }, true) }]);
      this.watch(row.firstChild, (is) => this.look(is ? { as: one } : null));
      box.append(row);
    }
    const left = steps.length ? steps.at(-1).left : whole;
    const step = steps.find((s) => s.by === this.by);
    const list = step?.offer ?? offers.find((o) => o.by === this.by) ?? offers[0];
    if (!list) {
      box.append(note(left === 1 ? 'This one is left.' : `These ${left} are alike.`));
      return box;
    }
    const lists = step ? [...offers, list] : offers;
    const tabs = oneOf('', lists.map((o) => ({ value: o.by, text: o.label, pressed: o === list })), (by) => {
      this.by = by;
      this.fill(this.state.choose);
    });
    tabs.setAttribute('aria-label', 'By what');
    const out = step && !sized(step.is) ? outs(step.is) : this.out;
    const way = oneOf('', [{ value: false, text: 'Keep only', pressed: !out }, { value: true, text: 'Take out', pressed: out }], (value) => {
      this.out = value;
      const held = names(step?.is);
      if (held.length) this.go(this.with(list.by, held, value));
      else this.fill(this.state.choose);
    });
    way.setAttribute('aria-label', 'What a press on a value does');
    const held = names(step?.is);
    const is = (o) => held.some((v) => [o.is, o.said].some((own) => own.toLowerCase() === v.toLowerCase()));
    const most = Math.max(...list.choices.map((o) => o.of));
    box.append(tabs, way, ...(list.least < list.most ? [this.sizes(list, step)] : []), ...list.choices.map((o) => {
      const on = is(o);
      const now = on ? held.filter((v) => ![o.is, o.said].some((own) => own.toLowerCase() === v.toLowerCase())) : [...held, o.is];
      const steps = this.with(list.by, now, out);
      const el = h('button', {
        class: 'value', style: `--much:${Math.max(3, (80 * o.of) / most)}%`, 'data-is': `${list.by} ${o.is}`, 'aria-pressed': step ? String(on) : null,
        onclick: () => {
          if (!step) (this.pressed = el.getBoundingClientRect().top), (this.by = null), (this.out = false);
          this.go(steps, !step);
        },
      }, `<span>${this.named(list.by, o)}</span><b>${o.of}</b>`);
      this.watch(el, (is) => this.look(is ? steps : null));
      return el;
    }));
    return box;
  }

  /** The steps with the one of `by` for these values, in its place, or last; without values it goes. */
  with(by, values, out) {
    const is = values.length > 1 ? values : values[0];
    const all = this.steps.map((s) => [s.by, s.by === by ? (out ? { not: is } : is) : s.is]);
    if (!all.some(([own]) => own === by)) all.push([by, out ? { not: is } : is]);
    return Object.fromEntries(all.filter(([own]) => own !== by || values.length));
  }

  /** From how long to how long, or how thick: either may stay empty. */
  sizes(list, step) {
    const row = h('div', { class: 'row sizes', role: 'group', 'aria-label': `${list.label}, mm` });
    const now = sized(step?.is) ? step.is : {};
    const tenth = (n) => Math.round(n * 10) / 10;
    const end = (key, name, hint) => typed({ value: now[key] ?? '', hint: String(tenth(hint)), name: `choose-${key}`, label: name }, (text) => {
      if (text === String(now[key] ?? '')) return;
      const both = { ...now, [key]: text || undefined };
      const is = both.from === undefined && both.to === undefined ? undefined : both;
      const steps = Object.fromEntries(this.steps.map((s) => [s.by, s.by === list.by ? is : s.is]));
      this.by = list.by;
      this.go({ ...steps, [list.by]: is });
    });
    row.append(h('span', {}, 'from'), end('from', 'From, mm', list.least), h('span', {}, 'to'), end('to', 'To, mm', list.most), h('span', {}, 'mm'));
    return row;
  }

  /** `over(is)` hears of the pointer and of the focus. */
  watch(el, over) {
    el.addEventListener('pointerenter', (e) => e.pointerType !== 'touch' && over(true));
    el.addEventListener('pointerleave', () => over(false));
    el.addEventListener('focus', () => el.matches(':focus-visible') && over(true));
    el.addEventListener('blur', () => over(false));
  }

  /** What the step would choose lights up on the drawing. */
  look(steps) {
    this.send(steps ? { do: 'preview', steps } : { do: 'preview' });
  }
}
